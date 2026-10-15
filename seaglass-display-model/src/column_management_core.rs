//! Pure column-management validation core.
//!
//! This module owns deterministic validation over explicit column facts. Adapter
//! crates build those facts from backend tables or pipeline state before calling
//! this core.

use std::collections::{HashMap, HashSet};

use thiserror::Error;

/// Errors that can occur during column management operations.
#[derive(Error, Debug)]
pub enum ColumnManagementError {
    #[error("Column not found: {0}")]
    ColumnNotFound(String),

    #[error("Duplicate column name: {0}")]
    DuplicateColumn(String),

    #[error("Cannot remove all columns")]
    NoColumnsRemaining,

    #[error("Invalid column name: {0}")]
    InvalidColumnName(String),

    #[error("Column is required by transformation: {column} used by {transformation}")]
    ColumnInUse {
        column: String,
        transformation: String,
    },

    #[error("Type conversion failed: {0}")]
    TypeConversionError(String),

    #[error("Column schema adapter failed: {0}")]
    SchemaAdapterError(String),

    #[error("Column dependency adapter failed: {0}")]
    DependencyAdapterError(String),

    #[error("Column parser adapter failed: {0}")]
    ParserAdapterError(String),

    #[error("Validation failed: {0}")]
    ValidationError(String),
}

/// Immutable schema facts used by pure column-operation validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnSchemaFacts {
    column_names: Vec<String>,
}

impl ColumnSchemaFacts {
    pub fn new(column_names: Vec<String>) -> Self {
        Self { column_names }
    }

    pub fn column_names(&self) -> &[String] {
        &self.column_names
    }

    fn column_count(&self) -> usize {
        self.column_names.len()
    }
}

/// Immutable dependency facts keyed by column name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnDependencyFacts {
    dependencies_by_column: HashMap<String, Vec<String>>,
}

impl ColumnDependencyFacts {
    pub fn new(dependencies_by_column: HashMap<String, Vec<String>>) -> Self {
        Self {
            dependencies_by_column,
        }
    }

    pub fn dependencies_by_column(&self) -> &HashMap<String, Vec<String>> {
        &self.dependencies_by_column
    }

    pub fn into_dependencies_by_column(self) -> HashMap<String, Vec<String>> {
        self.dependencies_by_column
    }

    fn dependencies_for(&self, column: &str) -> Option<&[String]> {
        self.dependencies_by_column.get(column).map(Vec::as_slice)
    }
}

/// Validate column removal over explicit schema and dependency facts.
pub fn validate_column_removal_facts(
    columns_to_remove: &[String],
    schema_facts: &ColumnSchemaFacts,
    dependency_facts: &ColumnDependencyFacts,
) -> Result<(), ColumnManagementError> {
    let existing_columns = column_name_set(schema_facts.column_names());

    validate_requested_columns_exist(columns_to_remove, &existing_columns)?;
    validate_columns_remain(columns_to_remove, schema_facts)?;
    validate_removed_columns_unused(columns_to_remove, dependency_facts)?;

    Ok(())
}

fn column_name_set(column_names: &[String]) -> HashSet<&str> {
    column_names.iter().map(String::as_str).collect()
}

fn validate_requested_columns_exist(
    columns_to_remove: &[String],
    existing_columns: &HashSet<&str>,
) -> Result<(), ColumnManagementError> {
    for col in columns_to_remove {
        if !existing_columns.contains(col.as_str()) {
            return Err(ColumnManagementError::ColumnNotFound(col.clone()));
        }
    }

    Ok(())
}

fn validate_columns_remain(
    columns_to_remove: &[String],
    schema_facts: &ColumnSchemaFacts,
) -> Result<(), ColumnManagementError> {
    if columns_to_remove.len() >= schema_facts.column_count() {
        return Err(ColumnManagementError::NoColumnsRemaining);
    }

    Ok(())
}

fn validate_removed_columns_unused(
    columns_to_remove: &[String],
    dependency_facts: &ColumnDependencyFacts,
) -> Result<(), ColumnManagementError> {
    for col in columns_to_remove {
        if let Some(transformations) = dependency_facts.dependencies_for(col) {
            if let Some(first_transformation) = transformations.first() {
                return Err(ColumnManagementError::ColumnInUse {
                    column: col.clone(),
                    transformation: first_transformation.clone(),
                });
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLUMN_A: &str = "a";
    const COLUMN_B: &str = "b";
    const MISSING_COLUMN: &str = "missing";
    const DEPENDENCY_DESCRIPTION: &str = "Filter WHERE clause (Node: Filter Node)";
    const TESTS_START_MARKER: &str = "#[cfg(test)]";
    const FORBIDDEN_OWNER_CORE_TERMS: &[&str] = &[
        "DataFrame",
        "Pipeline",
        "polars::",
        "seaglass_types",
        "seaglass_config_nickel",
        "seaglass_sample_data_provider",
        "std::fs",
        "fs::",
        "web_sys",
        "wasm_bindgen",
        "seaglass_services",
        "crate::column_management",
    ];

    fn column_list(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    fn schema_facts(names: &[&str]) -> ColumnSchemaFacts {
        ColumnSchemaFacts::new(column_list(names))
    }

    fn empty_dependency_facts() -> ColumnDependencyFacts {
        ColumnDependencyFacts::new(HashMap::new())
    }

    fn dependency_facts(column: &str, dependencies: &[&str]) -> ColumnDependencyFacts {
        let mut map = HashMap::new();
        map.insert(column.to_string(), column_list(dependencies));
        ColumnDependencyFacts::new(map)
    }

    fn owner_core_source_without_tests(source: &str) -> &str {
        match source.split_once(TESTS_START_MARKER) {
            Some((core_source, _tests)) => core_source,
            None => source,
        }
    }

    #[test]
    fn removal_facts_core_accepts_existing_unused_column() {
        let schema = schema_facts(&[COLUMN_A, COLUMN_B]);
        let dependencies = empty_dependency_facts();
        let result =
            validate_column_removal_facts(&column_list(&[COLUMN_A]), &schema, &dependencies);

        assert!(result.is_ok());
    }

    #[test]
    fn removal_facts_core_rejects_missing_schema_column() {
        let schema = schema_facts(&[COLUMN_A, COLUMN_B]);
        let dependencies = empty_dependency_facts();
        let result =
            validate_column_removal_facts(&column_list(&[MISSING_COLUMN]), &schema, &dependencies);

        assert!(matches!(
            result,
            Err(ColumnManagementError::ColumnNotFound(_))
        ));
    }

    #[test]
    fn removal_facts_core_rejects_remove_all_columns() {
        let schema = schema_facts(&[COLUMN_A, COLUMN_B]);
        let dependencies = empty_dependency_facts();
        let result = validate_column_removal_facts(
            &column_list(&[COLUMN_A, COLUMN_B]),
            &schema,
            &dependencies,
        );

        assert!(matches!(
            result,
            Err(ColumnManagementError::NoColumnsRemaining)
        ));
    }

    #[test]
    fn removal_facts_core_rejects_dependency_conflict() {
        let schema = schema_facts(&[COLUMN_A, COLUMN_B]);
        let dependencies = dependency_facts(COLUMN_A, &[DEPENDENCY_DESCRIPTION]);
        let result =
            validate_column_removal_facts(&column_list(&[COLUMN_A]), &schema, &dependencies);

        match result {
            Err(ColumnManagementError::ColumnInUse {
                column,
                transformation,
            }) => {
                assert_eq!(column, COLUMN_A);
                assert_eq!(transformation, DEPENDENCY_DESCRIPTION);
            }
            unexpected => {
                assert!(false, "unexpected dependency result: {unexpected:?}");
            }
        }
    }

    #[test]
    fn owner_core_source_avoids_adapter_and_service_dependencies() {
        let source = include_str!("column_management_core.rs");
        let core_source = owner_core_source_without_tests(source);

        for forbidden in FORBIDDEN_OWNER_CORE_TERMS {
            assert!(
                !core_source.contains(forbidden),
                "owner column core must not contain {forbidden}"
            );
        }
    }
}
