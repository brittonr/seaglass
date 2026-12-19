#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnTableFacts {
    column_names: Vec<String>,
}

impl ColumnTableFacts {
    pub fn new(column_names: Vec<String>) -> Self {
        Self { column_names }
    }

    pub fn column_names(&self) -> &[String] {
        &self.column_names
    }
}

pub struct PolarsColumnTableAdapter;

impl PolarsColumnTableAdapter {
    pub fn table_facts(df: &polars::prelude::DataFrame) -> ColumnTableFacts {
        ColumnTableFacts::new(
            df.get_column_names()
                .into_iter()
                .map(|name| name.as_str().to_string())
                .collect(),
        )
    }
}

impl ColumnValidationService {
    /// Validate that columns can be safely removed from the dataset.
    /// Returns errors if any transformations or validations depend on the columns.
    pub fn validate_column_removal_detailed(
        columns: &[String],
        pipeline: &seaglass_types::pipeline::Pipeline,
        _df: &polars::prelude::DataFrame,
    ) -> ValidationResult {
        debug_assert!(!columns.is_empty(), "Columns list cannot be empty");
        debug_assert!(
            columns.len() <= 1000,
            "Too many columns to remove: {}",
            columns.len()
        );

        let mut result = ValidationResult::success();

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
                    result.issues.push(ValidationIssue {
                        severity: seaglass_ui_model::Severity::Error,
                        message: dep.description,
                        column: Some(column.clone()),
                        node_id: Some(dep.node_id),
                        affected_columns: vec![column.clone()],
                        affected_transformations: vec![format!("{:?}", dep.reference_type)],
                    });
                }
            }
        }

        let max_error_count = columns
            .len()
            .saturating_mul(MAX_REMOVE_COLUMN_ERRORS_PER_COLUMN_COUNT);
        debug_assert!(
            result.errors.len() <= max_error_count,
            "Too many errors for column count"
        );
        result
    }

    /// Validate that columns can be safely reordered.
    /// Column reordering generally doesn't affect transformations since they reference
    /// columns by name, not position. This validation mainly checks for edge cases.
    pub fn validate_column_reorder_detailed(
        columns: &[String],
        pipeline: &seaglass_types::pipeline::Pipeline,
        df: &polars::prelude::DataFrame,
    ) -> ValidationResult {
        debug_assert!(!columns.is_empty(), "Columns list cannot be empty");
        debug_assert!(df.width() > 0, "DataFrame must have columns");

        let table = PolarsColumnTableAdapter::table_facts(df);
        Self::validate_column_reorder_with_table(columns, pipeline, &table)
    }

    pub fn validate_column_reorder_with_table(
        columns: &[String],
        pipeline: &seaglass_types::pipeline::Pipeline,
        table: &ColumnTableFacts,
    ) -> ValidationResult {
        debug_assert!(!columns.is_empty(), "Columns list cannot be empty");

        const SELECT_COLUMNS_TRANSFORMATION: &str = "SelectColumns";
        const REORDER_COLUMNS_TRANSFORMATION: &str = "ReorderColumns";

        let mut result = ValidationResult::success();

        let table_columns: std::collections::HashSet<&str> = table
            .column_names()
            .iter()
            .map(std::string::String::as_str)
            .collect();

        for column in columns {
            if !table_columns.contains(column.as_str()) {
                result.add_error(format!("Column '{column}' not found in dataframe"));
            }
        }

        let unique_columns: std::collections::HashSet<&String> = columns.iter().collect();
        if unique_columns.len() != columns.len() {
            result.add_warning("Reorder list contains duplicate column names".to_string());
        }

        for node in &pipeline.pipeline {
            for transform in &node.transformations {
                if transform.type_name.as_str() == SELECT_COLUMNS_TRANSFORMATION
                    || transform.type_name.as_str() == REORDER_COLUMNS_TRANSFORMATION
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
}

#[cfg(test)]
mod removal_tests {
    use super::*;
    use seaglass_types::pipeline::{Node, Pipeline, Transformation};

    const NODE_ID: &str = "node-1";
    const NODE_NAME: &str = "Transform node";
    const COLUMN_A: &str = "alpha";
    const COLUMN_B: &str = "beta";
    const MISSING_COLUMN: &str = "missing";

    fn empty_pipeline() -> Pipeline {
        Pipeline::new()
    }

    fn pipeline_with_order_sensitive_transform() -> Pipeline {
        let mut node = Node::new((NODE_ID).try_into().expect("valid fixture ID"), NODE_NAME);
        node.add_transformation(Transformation::new(
            "SelectColumns",
            COLUMN_A,
            "Select positional columns",
        ));
        Pipeline::with_nodes(vec![node])
    }

    fn column_list(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    #[test]
    fn reorder_core_accepts_existing_fake_table_columns() {
        let requested = column_list(&[COLUMN_B, COLUMN_A]);
        let table = ColumnTableFacts::new(column_list(&[COLUMN_A, COLUMN_B]));

        let result = ColumnValidationService::validate_column_reorder_with_table(
            &requested,
            &empty_pipeline(),
            &table,
        );

        assert!(result.is_valid());
        assert!(result.errors.is_empty());
    }

    #[test]
    fn reorder_core_rejects_missing_fake_table_column() {
        let requested = column_list(&[MISSING_COLUMN]);
        let table = ColumnTableFacts::new(column_list(&[COLUMN_A]));

        let result = ColumnValidationService::validate_column_reorder_with_table(
            &requested,
            &empty_pipeline(),
            &table,
        );

        assert!(!result.is_valid());
        assert!(result.errors[0].contains(MISSING_COLUMN));
    }

    #[test]
    fn reorder_core_warns_for_duplicate_requested_columns() {
        let requested = column_list(&[COLUMN_A, COLUMN_A]);
        let table = ColumnTableFacts::new(column_list(&[COLUMN_A]));

        let result = ColumnValidationService::validate_column_reorder_with_table(
            &requested,
            &empty_pipeline(),
            &table,
        );

        assert!(result.is_valid());
        assert!(!result.warnings.is_empty());
    }

    #[test]
    fn reorder_core_warns_for_order_sensitive_transformations() {
        let requested = column_list(&[COLUMN_A]);
        let table = ColumnTableFacts::new(column_list(&[COLUMN_A]));

        let result = ColumnValidationService::validate_column_reorder_with_table(
            &requested,
            &pipeline_with_order_sensitive_transform(),
            &table,
        );

        assert!(result.is_valid());
        assert!(result.warnings[0].contains("SelectColumns"));
    }

    #[test]
    fn reorder_polars_adapter_matches_fake_table_core_for_valid_columns() {
        let df =
            polars::df!(COLUMN_A => &[1], COLUMN_B => &[2]).expect("test dataframe should build");
        let requested = column_list(&[COLUMN_A, COLUMN_B]);
        let table = ColumnTableFacts::new(column_list(&[COLUMN_A, COLUMN_B]));
        let expected = ColumnValidationService::validate_column_reorder_with_table(
            &requested,
            &empty_pipeline(),
            &table,
        );

        let result = ColumnValidationService::validate_column_reorder_detailed(
            &requested,
            &empty_pipeline(),
            &df,
        );

        assert_eq!(result, expected);
    }

    #[test]
    fn reorder_polars_adapter_rejects_missing_column() {
        let df = polars::df!(COLUMN_A => &[1]).expect("test dataframe should build");
        let requested = column_list(&[MISSING_COLUMN]);

        let result = ColumnValidationService::validate_column_reorder_detailed(
            &requested,
            &empty_pipeline(),
            &df,
        );

        assert!(!result.is_valid());
        assert!(result.errors[0].contains(MISSING_COLUMN));
    }
}
