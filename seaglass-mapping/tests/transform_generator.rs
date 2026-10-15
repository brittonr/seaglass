#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_mapping::transform_generator::{TransformGenerator, TransformGeneratorError};
use seaglass_transformations::registry::{
    ArcTransformation, GlobalTransformationRegistryProvider, RegistryError, TransformationCategory,
    TransformationMetadata, TransformationRegistryProvider,
};
use seaglass_types::mapping_schema::{FieldMapping, FieldReference, MappingJsonMap};
use seaglass_types::pipeline::OutputMode;
use std::sync::Once;

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn expect_custom_column<'a>(output_mode: &'a OutputMode, context: &str) -> &'a str {
    match output_mode {
        OutputMode::CustomColumn(name) => name,
        other => {
            assert!(false, "{context}: expected CustomColumn, got {other:?}");
            std::process::abort();
        }
    }
}

struct MappingDef<'a> {
    source: &'a str,
    target: &'a str,
    transform: &'a str,
}

struct MappingWithParamsDef<'a> {
    mapping: MappingDef<'a>,
    params: MappingJsonMap,
}

fn simple_mapping(def: MappingDef<'_>) -> FieldMapping {
    mapping_with_optional_params(def, None)
}

fn mapping_with_params(def: MappingWithParamsDef<'_>) -> FieldMapping {
    mapping_with_optional_params(def.mapping, Some(def.params))
}

fn mapping_with_optional_params(
    def: MappingDef<'_>,
    params: Option<MappingJsonMap>,
) -> FieldMapping {
    FieldMapping {
        source_field: FieldReference::Single(def.source.to_string()),
        target_field: def.target.to_string(),
        transformation_type: def.transform.to_string(),
        params,
        where_clause: None,
        output_mode: None,
    }
}

#[derive(Debug, Clone, Copy)]
struct FailingCatalog;

impl TransformationRegistryProvider for FailingCatalog {
    fn get_transformation(&self, _name: &str) -> Result<Option<ArcTransformation>, RegistryError> {
        Err(RegistryError::LockPoisoned)
    }

    fn list_transformations(&self) -> Result<Vec<TransformationMetadata>, RegistryError> {
        Err(RegistryError::LockPoisoned)
    }

    fn list_transformations_by_category(
        &self,
        _category: &TransformationCategory,
    ) -> Result<Vec<TransformationMetadata>, RegistryError> {
        Err(RegistryError::LockPoisoned)
    }
}

static INIT: Once = Once::new();

fn init() {
    INIT.call_once(|| {
        seaglass_transformations::init::try_init_builtin_transformations()
            .expect("built-in transformations should initialize");
    });
}

#[test]
fn generate_uppercase_transformation() {
    init();
    let mapping = simple_mapping(MappingDef {
        source: "name",
        target: "name_upper",
        transform: "UpperCase",
    });
    let transformation = must_ok(
        TransformGenerator::generate_transformation(&mapping),
        "generate uppercase transformation",
    );
    assert_eq!(transformation.type_name.as_str(), "UpperCase");
    assert_eq!(transformation.column, "name");
}

#[test]
fn generate_transformation_not_in_registry_fails() {
    init();
    let mapping = simple_mapping(MappingDef {
        source: "col",
        target: "col2",
        transform: "NonExistentTransformation999",
    });
    let result = TransformGenerator::generate_transformation(&mapping);
    assert!(matches!(
        result,
        Err(TransformGeneratorError::TransformationNotFound(_))
    ));
}

#[test]
fn generate_transformation_with_catalog_uses_provider() {
    init();
    let catalog = GlobalTransformationRegistryProvider;
    let mapping = simple_mapping(MappingDef {
        source: "name",
        target: "name_upper",
        transform: "UpperCase",
    });

    let transformation = must_ok(
        TransformGenerator::generate_transformation_with_catalog(&mapping, &catalog),
        "generate uppercase transformation through explicit catalog",
    );

    assert_eq!(transformation.type_name.as_str(), "UpperCase");
    assert_eq!(transformation.column, "name");
}

#[test]
fn generate_transformation_with_catalog_propagates_catalog_failure() {
    let catalog = FailingCatalog;
    let mapping = simple_mapping(MappingDef {
        source: "name",
        target: "name_upper",
        transform: "UpperCase",
    });

    let result = TransformGenerator::generate_transformation_with_catalog(&mapping, &catalog);

    assert!(matches!(
        result,
        Err(TransformGeneratorError::CatalogError(_))
    ));
}

#[test]
fn generate_transformation_output_mode_custom_column() {
    init();
    let mapping = simple_mapping(MappingDef {
        source: "name",
        target: "name_upper",
        transform: "UpperCase",
    });
    let transformation = must_ok(
        TransformGenerator::generate_transformation(&mapping),
        "generate custom-column transformation",
    );
    let name = expect_custom_column(
        &transformation.output_mode,
        "inspect generated custom-column output mode",
    );
    assert_eq!(name, "name_upper");
}

#[test]
fn generate_transformation_output_mode_replace() {
    init();
    let mut params = MappingJsonMap::new();
    params.insert(
        "pattern".to_string(),
        serde_json::Value::String("\\d+".to_string()),
    );
    params.insert(
        "replacement".to_string(),
        serde_json::Value::String("NUM".to_string()),
    );
    debug_assert!(
        params.contains_key("pattern"),
        "replace fixture should include regex pattern"
    );
    let mapping = mapping_with_params(MappingWithParamsDef {
        mapping: MappingDef {
            source: "col",
            target: "col",
            transform: "RegexReplace",
        },
        params,
    });
    let transformation = must_ok(
        TransformGenerator::generate_transformation(&mapping),
        "generate replace-mode transformation",
    );
    assert!(matches!(transformation.output_mode, OutputMode::Replace));
}

#[test]
fn generate_transformation_with_where_clause() {
    init();
    let mapping = FieldMapping {
        source_field: FieldReference::Single("col".to_string()),
        target_field: "col".to_string(),
        transformation_type: "UpperCase".to_string(),
        params: None,
        where_clause: Some("col IS NOT NULL".to_string()),
        output_mode: None,
    };
    let transformation = must_ok(
        TransformGenerator::generate_transformation(&mapping),
        "generate transformation with where clause",
    );
    assert_eq!(
        transformation.where_clause,
        Some("col IS NOT NULL".to_string())
    );
}

#[test]
fn generate_multiple_source_fields_unsupported_for_non_concat() {
    init();
    let mapping = FieldMapping {
        source_field: FieldReference::Multiple(vec!["a".to_string(), "b".to_string()]),
        target_field: "result".to_string(),
        transformation_type: "UpperCase".to_string(),
        params: None,
        where_clause: None,
        output_mode: None,
    };
    let result = TransformGenerator::generate_transformation(&mapping);
    assert!(matches!(
        result,
        Err(TransformGeneratorError::MultipleSourcesNotSupported(_))
    ));
}

#[test]
fn generate_polars_expr_uppercase() {
    init();
    let mapping = simple_mapping(MappingDef {
        source: "name",
        target: "name_upper",
        transform: "UpperCase",
    });
    let result = TransformGenerator::generate_polars_expr(&mapping);
    assert!(
        result.is_ok(),
        "should produce a polars expr: {:?}",
        result.err()
    );
}
