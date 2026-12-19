//! Modular transformation factory system
//!
//! Functional core: pure transformation creation from configuration parameters.

use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::{OutputMode, Transformation};
use thiserror::Error;

// Sub-modules for focused transformation factories
pub mod data_factory;
pub mod datetime_factory;
pub mod numeric_factory;
pub mod regex_factory;
pub mod text_factory;
pub mod utility_factory;
pub mod validation_helpers;

// Re-export sub-module types for convenience
pub use data_factory::DataTransformationFactory;
pub use datetime_factory::DateTimeTransformationFactory;
pub use numeric_factory::NumericTransformationFactory;
pub use regex_factory::RegexTransformationFactory;
pub use text_factory::TextTransformationFactory;
pub use utility_factory::UtilityTransformationFactory;

/// Errors that can occur during transformation creation
#[derive(Error, Debug)]
pub enum TransformationFactoryError {
    #[error("Unknown transformation type: {0}")]
    UnknownType(String),

    #[error("Invalid parameters: {0}")]
    InvalidParameters(String),

    #[error("Missing required parameter: {0}")]
    MissingParameter(String),

    #[error("Column name cannot be empty")]
    EmptyColumnName,

    #[error("JSON parsing error: {0}")]
    JsonParsingError(#[from] serde_json::Error),
}

/// Factory category used for routing creation to the appropriate sub-factory.
enum FactoryCategory {
    Text,
    Numeric,
    DateTime,
    Regex,
    Data,
}

fn parse_transformation_type(transformation_type: &str) -> TransformationType {
    let parsed = match transformation_type.parse::<TransformationType>() {
        Ok(parsed) => parsed,
        Err(never) => match never {},
    };
    assert!(!parsed.as_str().is_empty());
    parsed
}

/// Determine which sub-factory handles a given transformation type.
/// Returns None for types the factory system doesn't support (executor-managed, external).
fn factory_category(t: &TransformationType) -> Option<FactoryCategory> {
    match t {
        // Text
        TransformationType::Capitalize
        | TransformationType::UpperCase
        | TransformationType::LowerCase
        | TransformationType::Trim
        | TransformationType::Length
        | TransformationType::Replace
        | TransformationType::Concatenate
        | TransformationType::Substring => Some(FactoryCategory::Text),

        // Numeric
        TransformationType::Round
        | TransformationType::Abs
        | TransformationType::Floor
        | TransformationType::Ceil
        | TransformationType::Add
        | TransformationType::Subtract
        | TransformationType::Multiply
        | TransformationType::Divide => Some(FactoryCategory::Numeric),

        // DateTime
        TransformationType::ParseDate
        | TransformationType::FormatDate
        | TransformationType::ExtractYear
        | TransformationType::ExtractMonth
        | TransformationType::ExtractDay => Some(FactoryCategory::DateTime),

        // Regex
        TransformationType::RegexExtract
        | TransformationType::RegexValidate
        | TransformationType::RegexReplace => Some(FactoryCategory::Regex),

        // Built-ins outside the specialized legacy constructors are built from
        // their registered parameter contract below.
        TransformationType::Filter
        | TransformationType::Sort
        | TransformationType::Deduplicate
        | TransformationType::Sum
        | TransformationType::Count
        | TransformationType::Average
        | TransformationType::Min
        | TransformationType::Max
        | TransformationType::GroupBy
        | TransformationType::Aggregate => Some(FactoryCategory::Data),

        _ => None,
    }
}
/// Look up the runtime definition so creation and execution share a contract.
#[cfg(not(target_arch = "wasm32"))]
fn registered_definition(
    name: &str,
) -> Result<Option<seaglass_types::registry::ArcTransformation>, TransformationFactoryError> {
    crate::init::try_init_builtin_transformations()
        .map_err(|error| TransformationFactoryError::InvalidParameters(error.to_string()))?;
    crate::registry::get_transformation(name)
        .map_err(|error| TransformationFactoryError::InvalidParameters(error.to_string()))
}

#[cfg(target_arch = "wasm32")]
fn registered_definition(
    name: &str,
) -> Result<Option<seaglass_types::registry::ArcTransformation>, TransformationFactoryError> {
    use crate::registry::TransformationRegistryProvider;
    crate::wasm_registry::TransformationService::shared()
        .get_transformation(name)
        .map_err(|error| TransformationFactoryError::InvalidParameters(error.to_string()))
}

fn create_registered(
    kind: &TransformationType,
    column: &str,
    params: &str,
) -> Result<Transformation, TransformationFactoryError> {
    use std::collections::HashMap;
    if kind.is_executor_managed() || kind.is_external() || matches!(kind, TransformationType::Custom(_)) {
        return Err(TransformationFactoryError::UnknownType(kind.to_string()));
    }
    if kind.requires_source_column() && column.trim().is_empty() {
        return Err(TransformationFactoryError::EmptyColumnName);
    }
    let definition = registered_definition(kind.as_str())?
        .ok_or_else(|| TransformationFactoryError::UnknownType(kind.to_string()))?;
    let metadata = definition.metadata();
    let mut values: HashMap<String, String> = if params.trim().is_empty() {
        HashMap::new()
    } else if params.trim_start().starts_with('{') {
        serde_json::from_str(params)?
    } else {
        seaglass_transform_polars::data_param_contracts::parse_key_value_params(params)
            .map_err(|error| TransformationFactoryError::InvalidParameters(error.to_string()))?
    };
    for parameter in &metadata.parameters {
        if let Some(value) = values.get_mut(&parameter.name) {
            if kind.as_str() == "Join"
                && matches!(parameter.name.as_str(), "left_on" | "right_on")
                && !value.trim_start().starts_with('[')
            {
                let columns: Vec<&str> = value.split(',').map(str::trim)
                    .filter(|part| !part.is_empty()).collect();
                *value = serde_json::to_string(&columns)?;
            }
        } else if let Some(default) = &parameter.default_value {
            values.insert(parameter.name.clone(), default.clone());
        }
        if parameter.required && !values.contains_key(&parameter.name) {
            return Err(TransformationFactoryError::MissingParameter(parameter.name.clone()));
        }
    }
    if matches!(kind, TransformationType::Filter)
        && values.get("where_clause").is_none_or(|condition| condition.trim().is_empty())
    {
        return Err(TransformationFactoryError::MissingParameter("where_clause".to_string()));
    }
    if matches!(kind, TransformationType::Filter) {
        let condition = values.get("where_clause").expect("required filter condition");
        let _ = seaglass_sql::WhereClauseAdapter::new()
            .parse_where_clause(condition)
            .map_err(|error| TransformationFactoryError::InvalidParameters(
                format!("where_clause: {error}")
            ))?;
    }
    definition.validate_params(&values)
        .map_err(|error| TransformationFactoryError::InvalidParameters(error.to_string()))?;
    let mut transformation = Transformation::new(kind.as_str(), column, &metadata.description).with_params(values);
    if matches!(kind, TransformationType::Filter) {
        let condition = transformation.params.as_ref()
            .and_then(|params| params.get("where_clause"))
            .expect("required filter condition was validated");
        transformation.where_clause = Some(condition.clone());
    }
    if matches!(kind, TransformationType::ComputedColumn) {
        let output = transformation.params.as_ref()
            .and_then(|params| params.get("output_column"))
            .expect("required output_column was validated");
        transformation.output_mode = OutputMode::CustomColumn(output.clone());
    }
    Ok(transformation)
}

/// Main transformation factory orchestrating specialized factories
pub struct TransformationFactory;

impl TransformationFactory {
    /// Create a transformation by routing to the appropriate specialized factory.
    ///
    /// Accepts a string type name. Returns `UnknownType` for types that
    /// the factory system doesn't handle (executor-managed, external, or truly unknown).
    pub fn create_transformation(
        transformation_type: &str,
        column: &str,
        params: &str,
        separator: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        assert!(!transformation_type.trim().is_empty());
        assert!(!separator.contains('\n'));

        let t_type = parse_transformation_type(transformation_type);
        if matches!(t_type, TransformationType::Custom(_)) {
            let available = Self::get_available_transformations();
            return Err(TransformationFactoryError::UnknownType(format!(
                "Unknown transformation type '{transformation_type}'\nAvailable transformations: {}",
                available.join(", ")
            )));
        }

        let transformation = Self::create_transformation_typed(t_type, column, params, separator)?;
        assert_eq!(transformation.type_name.as_str(), transformation_type);
        assert!(!transformation.type_name.as_str().is_empty());
        Ok(transformation)
    }

    /// Create a transformation using the canonical `TransformationType` enum.
    pub fn create_transformation_typed(
        transformation_type: TransformationType,
        column: &str,
        params: &str,
        separator: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        assert!(!column.contains('\n'));
        assert!(!separator.contains('\n'));
        if transformation_type.is_executor_managed() {
            return Err(TransformationFactoryError::UnknownType(
                transformation_type.to_string(),
            ));
        }

        if params.trim_start().starts_with('{') || factory_category(&transformation_type).is_none() {
            return create_registered(&transformation_type, column, params);
        }
        if transformation_type.requires_source_column() && column.trim().is_empty() {
            return Err(TransformationFactoryError::EmptyColumnName);
        }

        let type_str = transformation_type.to_string();
        let category = factory_category(&transformation_type)
            .expect("checked factory category before dispatch");

        let transformation = match category {
            FactoryCategory::Text => crate::catalog_owner::create_text_transformation(
                crate::catalog_owner::TextTransformationCatalogRequest {
                    transformation_type: &type_str,
                    column,
                    params,
                    separator,
                },
            ),
            FactoryCategory::Numeric => {
                NumericTransformationFactory::create_transformation(&type_str, column, params)
            }
            FactoryCategory::DateTime => {
                DateTimeTransformationFactory::create_transformation(&type_str, column, params)
            }
            FactoryCategory::Regex => {
                RegexTransformationFactory::create_transformation(&type_str, column, params)
            }
            FactoryCategory::Data => DataTransformationFactory::create_transformation(
                &type_str, column, params, separator,
            ),
        }?;

        assert_eq!(transformation.type_name.as_str(), type_str);
        if !transformation.is_data_operation() && !transformation.type_name.is_executor_managed() {
            assert!(!transformation.column.is_empty());
        }
        Ok(transformation)
    }

    /// Apply output mode to a transformation
    pub fn apply_output_mode(
        transformation: Transformation,
        output_mode: &str,
        custom_column: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        let transformed = UtilityTransformationFactory::apply_output_mode_from_string(
            transformation,
            output_mode,
            custom_column,
        )?;

        if output_mode == "newcolumn" {
            assert!(matches!(
                transformed.output_mode,
                OutputMode::CustomColumn(ref name) if name == custom_column
            ));
            assert!(!custom_column.is_empty());
        } else {
            assert_eq!(transformed.output_mode, OutputMode::Replace);
            assert_ne!(output_mode, "newcolumn");
        }

        Ok(transformed)
    }

    /// List actual shared built-ins. Executor-managed and external names have
    /// separate interfaces and are deliberately not picker entries.
    pub fn get_available_transformations() -> Vec<String> {
        let mut names: Vec<String> = crate::wasm_init::builtin_transformation_names()
            .map(str::to_string).collect();
        names.sort_unstable();
        names
    }

    /// Suggest a column name for a transformation
    pub fn suggest_column_name(transformation_type: &str, base_column: &str) -> String {
        let suggested =
            UtilityTransformationFactory::suggest_column_name(transformation_type, base_column);
        assert!(!suggested.is_empty());
        assert!(!suggested.contains('\n'));
        suggested
    }
}

#[cfg(test)]
mod registered_catalog_tests {
    use super::*;
    use seaglass_types::parsed::TransformationType;

    fn create(kind: &str, column: &str, params: serde_json::Value) -> Result<Transformation, TransformationFactoryError> {
        TransformationFactory::create_transformation(kind, column, &params.to_string(), ",")
    }

    #[test]
    fn dynamic_forms_build_executable_registry_contracts() {
        let filter = create("Filter", "", serde_json::json!({"where_clause":"age > 18"})).unwrap();
        assert_eq!(filter.where_clause.as_deref(), Some("age > 18"));
        let _expr = crate::execution::execute_transformation_expr(&filter).unwrap();
        assert!(matches!(
            create("Filter", "", serde_json::json!({"where_clause":""})),
            Err(TransformationFactoryError::MissingParameter(_))
        ));
        assert!(matches!(
            create("Filter", "", serde_json::json!({"where_clause":"age >"})),
            Err(TransformationFactoryError::InvalidParameters(_))
        ));
        let sql = create("SqlQuery", "", serde_json::json!({"query":"SELECT id, name FROM input"})).unwrap();
        assert_eq!(sql.params.as_ref().unwrap()["query"], "SELECT id, name FROM input");
        let _expr = crate::execution::execute_transformation_expr(&sql).unwrap();

        let fill = create("FillNull", "name", serde_json::json!({"value":"A, B = C"})).unwrap();
        assert_eq!(fill.params.as_ref().unwrap()["value"], "A, B = C");
        let _expr = crate::execution::execute_transformation_expr(&fill).unwrap();
        let datetime = create("ToDateTime", "timestamp", serde_json::json!({
            "format":"%Y-%m-%d %H:%M:%S"
        })).unwrap();
        let _expr = crate::execution::execute_transformation_expr(&datetime).unwrap();

        let computed = create("ComputedColumn", "", serde_json::json!({
            "expression":"price * quantity", "output_column":"total"
        })).unwrap();
        assert_eq!(computed.output_mode, OutputMode::CustomColumn("total".to_string()));
        let _expr = crate::execution::execute_transformation_expr(&computed).unwrap();
        let sum = create("Sum", "age", serde_json::json!({"group_by":"city, dept"})).unwrap();
        assert_eq!(sum.params.as_ref().unwrap()["group_by"], "city, dept");
        assert_eq!(sum.column, "age");
        assert!(matches!(
            create("Sum", "", serde_json::json!({})),
            Err(TransformationFactoryError::EmptyColumnName)
        ));

        let joined = create("Join", "", serde_json::json!({
            "join_type":"inner", "left_on":"id", "right_on":"other_id"
        })).unwrap();
        assert_eq!(joined.params.as_ref().unwrap()["left_on"], r#"["id"]"#);
        assert_eq!(joined.params.as_ref().unwrap()["right_on"], r#"["other_id"]"#);
        let _expr = crate::execution::execute_transformation_expr(&joined).unwrap();

        let conditional = create("ConditionalReplace", "age", serde_json::json!({
            "condition":"age >= 18", "if_true":"adult", "if_false":"minor"
        })).unwrap();
        let _expr = crate::execution::execute_transformation_expr(&conditional).unwrap();

        let pad = create("PadRight", "category", serde_json::json!({
            "length":"8", "fill_char":" "
        })).unwrap();
        assert_eq!(pad.params.as_ref().unwrap()["fill_char"], " ");
        let _expr = crate::execution::execute_transformation_expr(&pad).unwrap();
    }

    #[test]
    fn picker_inventory_creates_or_reports_named_missing_fields() {
        for name in TransformationFactory::get_available_transformations() {
            let kind: TransformationType = name.parse().unwrap();
            let column = if kind.requires_source_column() { "sample" } else { "" };
            let metadata = registered_definition(&name).unwrap().unwrap().metadata();
            let result = create(&name, column, serde_json::json!({}));
            match result {
                Ok(_) => assert!(
                    metadata.parameters.iter().all(|field| !field.required || field.default_value.is_some()),
                    "{name} accepted missing mandatory parameters"
                ),
                Err(TransformationFactoryError::MissingParameter(field)) =>
                    assert!(metadata.parameters.iter().any(|param| param.name == field && param.required),
                        "{name} reports an undocumented mandatory parameter: {field}"),
                Err(error) => panic!("{name} cannot be created from its registered contract: {error}"),
            }
        }
    }
    #[test]
    fn executor_managed_operations_cannot_be_created_through_legacy_factory() {
        for (name, column, params) in [
            ("Export", "", "output_path=data/export.csv,format=csv"),
            ("RenameColumn", "status", "new_name=renamed"),
            ("RemoveColumn", "", r#"columns=["legacy","unused"]"#),
            ("ReorderColumns", "", r#"column_order=["name","status"]"#),
        ] {
            assert!(
                matches!(
                    TransformationFactory::create_transformation(name, column, params, ","),
                    Err(TransformationFactoryError::UnknownType(_))
                ),
                "{name} must be authored as an executor-managed pipeline record"
            );
        }

        assert!(matches!(
            TransformationFactory::create_transformation_typed(
                TransformationType::RenameColumn,
                "status",
                r#"{"new_name":"renamed"}"#,
                ",",
            ),
            Err(TransformationFactoryError::UnknownType(_))
        ));
    }

    #[test]
    fn dynamic_form_configs_materialize_fill_and_conditional_results() {
        use seaglass_dataframe_model::polars_engine::InMemoryCollect;
        use polars::prelude::IntoLazy;

        let frame = polars::df!(
            "age" => [18i64, 12],
            "name" => [Some("Ada"), None::<&str>],
        ).unwrap();
        let fill = create("FillNull", "name", serde_json::json!({"value":"N/A"})).unwrap();
        let conditional = create("ConditionalReplace", "age", serde_json::json!({
            "condition":"age >= 18", "if_true":"Adult", "if_false":"Minor"
        })).unwrap();
        let result = frame.lazy().select([
            crate::execution::execute_transformation_expr(&fill).unwrap().alias("filled"),
            crate::execution::execute_transformation_expr(&conditional).unwrap().alias("status"),
        ]).collect_in_memory().unwrap();
        let filled = result.column("filled").unwrap().str().unwrap();
        let status = result.column("status").unwrap().str().unwrap();
        assert_eq!(filled.get(0), Some("Ada"));
        assert_eq!(filled.get(1), Some("N/A"));
        assert_eq!(status.get(0), Some("Adult"));
        assert_eq!(status.get(1), Some("Minor"));
    }

}
