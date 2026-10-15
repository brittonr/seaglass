//! Rename and cascade checks.

impl super::ColumnValidationService {
    /// Validate that renaming a column won't break any transformations or validations.
    pub fn validate_column_rename(
        request: super::ColumnRenameRequest<'_>,
        pipeline: &super::PipelineColumnFacts,
    ) -> super::ValidationResult {
        let old_name = request.old_name;
        let new_name = request.new_name;
        debug_assert!(!old_name.is_empty(), "Old column name cannot be empty");
        debug_assert!(!new_name.is_empty(), "New column name cannot be empty");
        debug_assert!(
            old_name != new_name,
            "Old and new names cannot be identical"
        );

        let mut result = super::ValidationResult::success();

        // Check if new name conflicts with existing columns
        for node in &pipeline.nodes {
            if node.output_columns.iter().any(|column| column == new_name) {
                result.add_error(format!(
                    "Column '{}' already exists in node '{}'",
                    new_name, node.name
                ));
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
                result.issues.push(super::ValidationIssue {
                    severity: seaglass_kernel::validation::Severity::Error,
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

    /// Check if a column is used anywhere in the pipeline
    pub fn is_column_used(column: &str, pipeline: &super::PipelineColumnFacts) -> bool {
        debug_assert!(!column.is_empty(), "Column name cannot be empty");
        debug_assert!(!pipeline.nodes.is_empty(), "Pipeline facts cannot be empty");

        !Self::find_column_dependencies(column, pipeline).is_empty()
    }

    /// Get all columns that would be affected by removing a set of columns
    pub fn get_cascade_affected_columns(
        columns: &[String],
        pipeline: &super::PipelineColumnFacts,
    ) -> std::collections::HashSet<String> {
        debug_assert!(!columns.is_empty(), "Columns list cannot be empty");
        debug_assert!(columns.len() <= 1000, "Too many columns: {}", columns.len());

        let mut affected = std::collections::HashSet::new();

        for column in columns {
            let deps = Self::find_column_dependencies(column, pipeline);
            for dep in deps {
                // If a transformation creates a new column, that column is also affected
                if let super::ColumnReferenceType::TransformationColumn = dep.reference_type {
                    // The output column of transformations that target this column
                    // would also be affected
                    affected.insert(column.clone());
                }
            }
        }

        affected
    }
}
