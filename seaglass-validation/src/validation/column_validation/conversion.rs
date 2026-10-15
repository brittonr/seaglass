impl ColumnValidationService {
    /// Validate that a type conversion is safe for a column.
    /// Checks if any transformations depend on the current type of the column.
    pub fn validate_type_conversion_detailed(
        column: &str,
        from_type: &str,
        to_type: &str,
        pipeline: &seaglass_types::pipeline::Pipeline,
        _df: &polars::prelude::DataFrame,
    ) -> ValidationResult {
        debug_assert!(!column.is_empty(), "Column name cannot be empty");
        debug_assert!(!from_type.is_empty(), "From type cannot be empty");
        debug_assert!(!to_type.is_empty(), "To type cannot be empty");

        let mut result = ValidationResult::success();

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

    /// Validate that renaming a column won't break any transformations or validations.
    pub fn validate_column_rename(
        old_name: &str,
        new_name: &str,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> ValidationResult {
        debug_assert!(!old_name.is_empty(), "Old column name cannot be empty");
        debug_assert!(!new_name.is_empty(), "New column name cannot be empty");
        debug_assert!(
            old_name != new_name,
            "Old and new names cannot be identical"
        );

        let mut result = ValidationResult::success();

        // Check if new name conflicts with existing columns
        for node in &pipeline.pipeline {
            if let Some(ref df) = node.output_df {
                let existing_columns: std::collections::HashSet<String> = df
                    .get_column_names()
                    .into_iter()
                    .map(|s| s.as_str().to_string())
                    .collect();
                if existing_columns.contains(new_name) {
                    result.add_error(format!(
                        "Column '{}' already exists in node '{}'",
                        new_name, node.name
                    ));
                }
            }
        }

        // Find all dependencies on the old column name
        let dependencies = Self::find_column_dependencies(old_name, pipeline);

        if !dependencies.is_empty() {
            // Group by node for clearer error messages
            let mut affected_nodes: Vec<String> = Vec::with_capacity(dependencies.len());

            for dep in &dependencies {
                if !affected_nodes.contains(&dep.node_id) {
                    affected_nodes.push(dep.node_id.clone());
                }
            }

            result.add_error_with_context(
                format!(
                    "Renaming '{}' to '{}' will break {} reference(s). Update transformations/validations first.",
                    old_name, new_name, dependencies.len()
                ),
                vec![old_name.to_string()],
                affected_nodes,
            );

            // Add detailed issues
            for dep in dependencies {
                result.issues.push(ValidationIssue {
                    severity: seaglass_ui_model::Severity::Error,
                    message: format!(
                        "{} - will reference non-existent column after rename",
                        dep.description
                    ),
                    column: Some(old_name.to_string()),
                    node_id: Some(dep.node_id),
                    affected_columns: vec![old_name.to_string()],
                    affected_transformations: vec![format!("{:?}", dep.reference_type)],
                });
            }
        }

        result
    }
}
