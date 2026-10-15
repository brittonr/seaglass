impl ColumnValidationService {
    /// Check if a column is used anywhere in the pipeline
    pub fn is_column_used(column: &str, pipeline: &seaglass_types::pipeline::Pipeline) -> bool {
        debug_assert!(!column.is_empty(), "Column name cannot be empty");
        debug_assert!(
            !pipeline.pipeline.is_empty(),
            "seaglass_types::pipeline::Pipeline cannot be empty"
        );

        !Self::find_column_dependencies(column, pipeline).is_empty()
    }

    /// Get all columns that would be affected by removing a set of columns
    pub fn get_cascade_affected_columns(
        columns: &[String],
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> std::collections::HashSet<String> {
        debug_assert!(!columns.is_empty(), "Columns list cannot be empty");
        debug_assert!(columns.len() <= 1000, "Too many columns: {}", columns.len());

        let mut affected = std::collections::HashSet::new();

        for column in columns {
            let deps = Self::find_column_dependencies(column, pipeline);
            for dep in deps {
                // If a transformation creates a new column, that column is also affected
                if let ColumnReferenceType::TransformationColumn = dep.reference_type {
                    // The output column of transformations that target this column
                    // would also be affected
                    affected.insert(column.clone());
                }
            }
        }

        affected
    }
}
