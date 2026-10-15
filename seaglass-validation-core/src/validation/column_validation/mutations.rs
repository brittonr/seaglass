//! Column mutation checks.

const MAX_COLUMN_REMOVAL_ERRORS_PER_COLUMN: usize = 10;
impl super::ColumnValidationService {
    /// Validate that columns can be safely removed from the dataset.
    /// Returns errors if any transformations or validations depend on the columns.
    pub fn validate_column_removal_detailed(
        columns: &[String],
        pipeline: &super::PipelineColumnFacts,
    ) -> super::ValidationResult {
        debug_assert!(!columns.is_empty(), "Columns list cannot be empty");
        debug_assert!(
            columns.len() <= 1000,
            "Too many columns to remove: {}",
            columns.len()
        );

        let mut result = super::ValidationResult::success();

        for column in columns {
            let dependencies = Self::find_column_dependencies(column, pipeline);

            if !dependencies.is_empty() {
                // Group by node for clearer error messages
                let mut affected_nodes: Vec<String> = Vec::with_capacity(dependencies.len());
                let mut affected_transformations: Vec<String> =
                    Vec::with_capacity(dependencies.len());

                for dep in &dependencies {
                    if !affected_nodes.contains(&dep.node_id) {
                        affected_nodes.push(dep.node_id.clone());
                    }
                    affected_transformations.push(dep.description.clone());
                }

                result.add_error_with_context(
                    format!(
                        "Cannot remove column '{}': used by {} transformation(s)/validation(s)",
                        column,
                        dependencies.len()
                    ),
                    vec![column.clone()],
                    affected_nodes,
                );

                // Add detailed issues for each dependency
                for dep in dependencies {
                    result.issues.push(super::ValidationIssue {
                        severity: seaglass_kernel::validation::Severity::Error,
                        message: dep.description,
                        column: Some(column.clone()),
                        node_id: Some(dep.node_id),
                        affected_columns: vec![column.clone()],
                        affected_transformations: vec![format!("{:?}", dep.reference_type)],
                    });
                }
            }
        }

        let max_column_removal_errors = columns
            .len()
            .saturating_mul(MAX_COLUMN_REMOVAL_ERRORS_PER_COLUMN);
        debug_assert!(
            result.errors.len() <= max_column_removal_errors,
            "Too many errors for column count"
        );
        result
    }

    /// Validate that columns can be safely reordered.
    /// Column reordering generally doesn't affect transformations since they reference
    /// columns by name, not position. This validation mainly checks for edge cases.
    pub fn validate_column_reorder_detailed(
        columns: &[String],
        pipeline: &super::PipelineColumnFacts,
        available_columns: &[String],
    ) -> super::ValidationResult {
        debug_assert!(!columns.is_empty(), "Columns list cannot be empty");
        debug_assert!(
            !available_columns.is_empty(),
            "Available columns cannot be empty"
        );

        let mut result = super::ValidationResult::success();

        // Verify all columns exist in the dataframe
        let available_column_set: std::collections::HashSet<&str> =
            available_columns.iter().map(String::as_str).collect();

        for column in columns {
            if !available_column_set.contains(column.as_str()) {
                result.add_error(format!("Column '{column}' not found in dataframe"));
            }
        }

        // Check for duplicate columns in the reorder list
        let unique_columns: std::collections::HashSet<&String> = columns.iter().collect();
        if unique_columns.len() != columns.len() {
            result.add_warning("Reorder list contains duplicate column names".to_string());
        }

        // Note: Column reordering by name doesn't typically break transformations
        // since they reference columns by name. However, we warn if the reorder
        // might affect positional operations.
        for node in &pipeline.nodes {
            for transform in &node.transformations {
                // Check for transformations that might be order-sensitive
                if transform.type_name.as_str() == "SelectColumns"
                    || transform.type_name.as_str() == "ReorderColumns"
                {
                    result.add_warning(format!(
                        "Node '{}' has a {} transformation that may be affected by column reordering",
                        node.name, transform.type_name
                    ));
                }
            }
        }

        result
    }

    /// Validate that a type conversion is safe for a column.
    /// Checks if any transformations depend on the current type of the column.
    pub fn validate_type_conversion_detailed(
        request: super::TypeConversionRequest<'_>,
        pipeline: &super::PipelineColumnFacts,
    ) -> super::ValidationResult {
        let column = request.column;
        let from_type = request.from_type;
        let to_type = request.to_type;
        debug_assert!(!column.is_empty(), "Column name cannot be empty");
        debug_assert!(!from_type.is_empty(), "From type cannot be empty");
        debug_assert!(!to_type.is_empty(), "To type cannot be empty");

        let mut result = super::ValidationResult::success();

        // Type-specific transformations that might be affected
        let numeric_transforms = [
            "Add",
            "Subtract",
            "Multiply",
            "Divide",
            "Round",
            "Abs",
            "Floor",
            "Ceil",
            "Percentage",
            "Normalize",
            "Scale",
            "Clamp",
        ];
        let string_transforms = [
            "Replace",
            "Trim",
            "Uppercase",
            "Lowercase",
            "Substring",
            "PadLeft",
            "PadRight",
            "Split",
            "Concatenate",
            "RegexReplace",
            "RegexExtract",
        ];
        let date_transforms = [
            "ParseDate",
            "FormatDate",
            "ExtractYear",
            "ExtractMonth",
            "ExtractDay",
            "DateAdd",
            "DateDiff",
            "DateTrunc",
        ];

        let dependencies = Self::find_column_dependencies(column, pipeline);
        let dep_count = dependencies.len();

        for dep in &dependencies {
            // Check if transformation type is compatible with the target type
            let transform_type = dep.description.split('\'').nth(1).unwrap_or("");

            let is_incompatible = match to_type.to_lowercase().as_str() {
                "string" | "str" | "utf8" => {
                    // Converting to string - numeric/date ops won't work
                    numeric_transforms.contains(&transform_type)
                        || date_transforms.contains(&transform_type)
                }
                "int" | "i32" | "i64" | "float" | "f32" | "f64" => {
                    // Converting to numeric - string ops won't work
                    string_transforms.contains(&transform_type)
                }
                "date" | "datetime" => {
                    // Converting to date - string/numeric ops won't work
                    string_transforms.contains(&transform_type)
                        || numeric_transforms.contains(&transform_type)
                }
                "bool" | "boolean" => {
                    // Converting to boolean - most ops won't work
                    string_transforms.contains(&transform_type)
                        || numeric_transforms.contains(&transform_type)
                        || date_transforms.contains(&transform_type)
                }
                _ => false, // Unknown type, allow it
            };

            if is_incompatible {
                result.add_error_with_context(
                    format!(
                        "Type conversion of '{}' from {} to {} may break: {}",
                        column, from_type, to_type, dep.description
                    ),
                    vec![column.to_string()],
                    vec![dep.node_id.clone()],
                );
            }
        }

        // Add informational warning if there are dependencies
        if dep_count > 0 && result.is_valid {
            result.add_warning(format!(
                "Column '{column}' is used by {dep_count} transformation(s)/validation(s). Verify they handle {to_type} values correctly."
            ));
        }

        result
    }
}
