use super::*;
use polars::prelude::{col, lit};
use seaglass_types::registry::TransformationDefinition;
type HashMap<K, V> = std::collections::HashMap<K, V>;

const TEST_COLUMN: &str = "name";
const TEST_TRANSFORMATION: &str = "uppercase";
const MISSING_TRANSFORMATION: &str = "missing";

#[derive(Debug)]
struct DummyTransformation;

impl TransformationDefinition for DummyTransformation {
    fn metadata(&self) -> seaglass_registry_model::TransformationMetadata {
        metadata(
            TEST_TRANSFORMATION,
            seaglass_registry_model::TransformationCategory::String,
        )
    }

    fn execute(
        &self,
        args: &seaglass_registry_model::TransformationArgs,
    ) -> Result<Expr, SchemaError> {
        Ok(col(args.column.as_str()).str().to_uppercase())
    }
}

fn metadata(
    name: &str,
    category: seaglass_registry_model::TransformationCategory,
) -> seaglass_registry_model::TransformationMetadata {
    seaglass_registry_model::TransformationMetadata {
        name: name.to_string(),
        category,
        description: format!("{name} description"),
        parameters: Vec::new(),
        output_modes: Vec::new(),
        examples: Vec::new(),
        validation_rules: Vec::new(),
        performance_hints: seaglass_registry_model::PerformanceHints::default(),
        memory_hints: seaglass_registry_model::MemoryHints::default(),
    }
}

fn transformation(type_name: &str) -> seaglass_types::pipeline::Transformation {
    seaglass_types::pipeline::Transformation::new(type_name, TEST_COLUMN, "test transformation")
        .with_params(HashMap::new())
}

fn resolve(name: &str) -> Result<Option<ArcTransformation>, String> {
    if name == TEST_TRANSFORMATION {
        return Ok(Some(std::sync::Arc::new(DummyTransformation)));
    }
    Ok(None)
}

fn available_names() -> Result<Vec<String>, String> {
    Ok(vec![TEST_TRANSFORMATION.to_string()])
}

#[test]
fn executes_transformation_with_resolver() {
    let pipeline_transform = transformation(TEST_TRANSFORMATION);

    let result =
        execute_transformation_expr_with_resolver(&pipeline_transform, resolve, available_names);

    assert!(result.is_ok());
}

#[test]
fn missing_transformation_reports_available_names() {
    let pipeline_transform = transformation(MISSING_TRANSFORMATION);

    let result =
        execute_transformation_expr_with_resolver(&pipeline_transform, resolve, available_names);

    assert!(
        matches!(result, Err(SchemaError::InvalidTransformationType(ref message)) if message.contains(TEST_TRANSFORMATION))
    );
}

#[test]
fn empty_type_name_is_rejected() {
    let pipeline_transform = transformation("");

    let result =
        execute_transformation_expr_with_resolver(&pipeline_transform, resolve, available_names);

    assert!(
        matches!(result, Err(SchemaError::InvalidTransformationType(ref message)) if message.contains("must not be empty"))
    );
}

#[test]
fn available_names_from_metadata_sorts_names() {
    let metadata = vec![
        metadata(
            "Zulu",
            seaglass_registry_model::TransformationCategory::Data,
        ),
        metadata(
            "Alpha",
            seaglass_registry_model::TransformationCategory::String,
        ),
    ];

    let names = available_names_from_metadata(&metadata);

    assert_eq!(names, vec!["Alpha".to_string(), "Zulu".to_string()]);
}

#[test]
fn available_names_from_metadata_preserves_duplicate_names_for_diagnostics() {
    let metadata = vec![
        metadata(
            "Alpha",
            seaglass_registry_model::TransformationCategory::Data,
        ),
        metadata(
            "Alpha",
            seaglass_registry_model::TransformationCategory::String,
        ),
    ];

    let names = available_names_from_metadata(&metadata);

    assert_eq!(names, vec!["Alpha".to_string(), "Alpha".to_string()]);
}

#[test]
fn available_name_errors_are_reported() {
    let details = format_missing_transformation_details(|| -> Result<Vec<String>, String> {
        Err("registry offline".to_string())
    });

    assert!(details.contains("registry offline"));
}

#[test]
fn an_unknown_type_suggests_the_closest_registered_name() {
    let names = || -> Result<Vec<String>, String> {
        Ok(vec!["UpperCase".to_string(), "LowerCase".to_string()])
    };
    let error = execute_transformation_with_args_and_resolver(
        "Uppercase",
        &seaglass_registry_model::TransformationArgs {
            column: "name".to_string(),
            params: std::collections::HashMap::new(),
            where_clause: None,
        },
        |_| -> TransformationLookupResult<String> { Ok(None) },
        names,
    )
    .expect_err("unknown type");
    let message = error.to_string();
    assert!(message.contains("'Uppercase'; did you mean 'UpperCase'?"), "{message}");
    assert!(message.contains("Available transformations: UpperCase, LowerCase"), "{message}");
}

#[test]
fn available_name_empty_list_is_reported() {
    let details =
        format_missing_transformation_details(|| -> Result<Vec<String>, String> { Ok(Vec::new()) });

    assert!(details.contains("No transformations available"));
}

#[test]
fn execution_owner_exports_available_name_core() {
    let metadata = vec![
        metadata(
            "Zulu",
            seaglass_registry_model::TransformationCategory::Data,
        ),
        metadata(
            "Alpha",
            seaglass_registry_model::TransformationCategory::String,
        ),
    ];

    let names = crate::execution_owner::available_names_from_metadata(&metadata);

    assert_eq!(names, vec!["Alpha".to_string(), "Zulu".to_string()]);
}

#[test]
fn expression_helpers_can_build_literal() {
    let expr = lit("value");
    let rendered = format!("{expr:?}");

    assert!(rendered.contains("value"));
}
