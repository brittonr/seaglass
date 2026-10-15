#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_mapping_runtime::{
    MappingExecutionPlanner, MappingExecutor, MappingExecutorError, PolarsMappingBackend,
    TransformGenerator,
};
use seaglass_types::mapping_schema::{
    DataEndpoint, DataFormat, FieldMapping, FieldReference, MappingDocument, MappingMetadata,
};

const DOCUMENT_NAME: &str = "runtime fixture";
const DOCUMENT_VERSION: &str = "1.0";
const SOURCE_NAME: &str = "name";
const TARGET_UPPER_NAME: &str = "name_upper";
const MISSING_SOURCE_NAME: &str = "missing_name";
const TRANSFORM_UPPER_CASE: &str = "UpperCase";
const TRANSFORM_UNKNOWN: &str = "DefinitelyMissingTransform";
const FIRST_INPUT_NAME: &str = "Alice";
const SECOND_INPUT_NAME: &str = "Bob";
const THIRD_INPUT_NAME: &str = "Carol";
const FIRST_OUTPUT_NAME: &str = "ALICE";
const SECOND_OUTPUT_NAME: &str = "BOB";
const THIRD_OUTPUT_NAME: &str = "CAROL";
const EXPECTED_OUTPUT_WIDTH: usize = 1;
const EXPECTED_MAPPING_COUNT: usize = 1;
const FIRST_MAPPING_INDEX: usize = 0;

#[test]
fn mapping_runtime_executes_uppercase_fixture() -> Result<(), String> {
    init_builtin_registry()?;
    let document = mapping_document(vec![field_mapping(
        SOURCE_NAME,
        TARGET_UPPER_NAME,
        TRANSFORM_UPPER_CASE,
    )]);
    let executor = MappingExecutor::new(document);

    let output = executor
        .execute(input_dataframe().map_err(|error| error.to_string())?)
        .map_err(|error| error.to_string())?;

    assert_eq!(output.width(), EXPECTED_OUTPUT_WIDTH);
    let column = output
        .column(TARGET_UPPER_NAME)
        .map_err(|error| error.to_string())?;
    assert_eq!(
        string_values(column).map_err(|error| error.to_string())?,
        expected_uppercase_values()
    );
    Ok(())
}

#[test]
fn mapping_runtime_summary_reports_runtime_document() {
    let document = mapping_document(vec![field_mapping(
        SOURCE_NAME,
        TARGET_UPPER_NAME,
        TRANSFORM_UPPER_CASE,
    )]);
    let executor = MappingExecutor::new(document);
    let summary = executor.summary();

    assert_eq!(summary.name, DOCUMENT_NAME);
    assert_eq!(summary.num_mappings, EXPECTED_MAPPING_COUNT);
    assert_eq!(summary.source_fields, vec![SOURCE_NAME.to_string()]);
    assert_eq!(summary.target_fields, vec![TARGET_UPPER_NAME.to_string()]);
    assert_eq!(
        summary.transform_types,
        vec![TRANSFORM_UPPER_CASE.to_string()]
    );
}

#[test]
fn mapping_runtime_plan_exposes_backend_neutral_semantic_facts() -> Result<(), String> {
    let document = mapping_document(vec![field_mapping(
        SOURCE_NAME,
        TARGET_UPPER_NAME,
        TRANSFORM_UPPER_CASE,
    )]);

    let plan =
        MappingExecutionPlanner::plan_document(&document).map_err(|error| error.to_string())?;
    let expected_targets = vec![TARGET_UPPER_NAME.to_string()];
    let intents = plan.transform_intents();

    assert_eq!(intents.len(), EXPECTED_MAPPING_COUNT);
    assert_eq!(plan.target_fields(), expected_targets.as_slice());
    assert!(plan.validation().is_none());
    assert_eq!(
        intents[FIRST_MAPPING_INDEX].transformation_type,
        TRANSFORM_UPPER_CASE
    );
    assert_eq!(intents[FIRST_MAPPING_INDEX].source_column, SOURCE_NAME);
    assert_eq!(intents[FIRST_MAPPING_INDEX].target_field, TARGET_UPPER_NAME);
    Ok(())
}

#[test]
fn polars_backend_executes_planned_uppercase_fixture() -> Result<(), String> {
    init_builtin_registry()?;
    let document = mapping_document(vec![field_mapping(
        SOURCE_NAME,
        TARGET_UPPER_NAME,
        TRANSFORM_UPPER_CASE,
    )]);
    let plan =
        MappingExecutionPlanner::plan_document(&document).map_err(|error| error.to_string())?;

    let output =
        PolarsMappingBackend::execute(input_dataframe().map_err(|error| error.to_string())?, &plan)
            .map_err(|error| error.to_string())?;

    assert_eq!(output.width(), EXPECTED_OUTPUT_WIDTH);
    let column = output
        .column(TARGET_UPPER_NAME)
        .map_err(|error| error.to_string())?;
    assert_eq!(
        string_values(column).map_err(|error| error.to_string())?,
        expected_uppercase_values()
    );
    Ok(())
}

#[test]
fn mapping_runtime_rejects_unknown_transform() -> Result<(), String> {
    init_builtin_registry()?;
    let document = mapping_document(vec![field_mapping(
        SOURCE_NAME,
        TARGET_UPPER_NAME,
        TRANSFORM_UNKNOWN,
    )]);
    let executor = MappingExecutor::new(document);

    let error = executor
        .execute(input_dataframe().map_err(|error| error.to_string())?)
        .expect_err("unknown transform should fail");

    assert!(matches!(error, MappingExecutorError::TransformError(_)));
    assert!(error.to_string().contains(TRANSFORM_UNKNOWN));
    Ok(())
}

#[test]
fn mapping_runtime_rejects_missing_source_column() -> Result<(), String> {
    init_builtin_registry()?;
    let document = mapping_document(vec![field_mapping(
        MISSING_SOURCE_NAME,
        TARGET_UPPER_NAME,
        TRANSFORM_UPPER_CASE,
    )]);
    let executor = MappingExecutor::new(document);

    let error = executor
        .execute(input_dataframe().map_err(|error| error.to_string())?)
        .expect_err("missing source column should fail");

    assert!(error.to_string().contains(MISSING_SOURCE_NAME));
    Ok(())
}

#[test]
fn polars_backend_rejects_missing_source_column() -> Result<(), String> {
    init_builtin_registry()?;
    let document = mapping_document(vec![field_mapping(
        MISSING_SOURCE_NAME,
        TARGET_UPPER_NAME,
        TRANSFORM_UPPER_CASE,
    )]);
    let plan =
        MappingExecutionPlanner::plan_document(&document).map_err(|error| error.to_string())?;

    let error =
        PolarsMappingBackend::execute(input_dataframe().map_err(|error| error.to_string())?, &plan)
            .expect_err("missing source column should fail in the backend adapter");

    assert!(matches!(error, MappingExecutorError::PolarsError(_)));
    assert!(error.to_string().contains(MISSING_SOURCE_NAME));
    Ok(())
}

#[test]
fn mapping_runtime_plan_rejects_unsupported_multiple_sources_without_dataframe() {
    let document = mapping_document(vec![multi_source_field_mapping()]);

    let error = MappingExecutionPlanner::plan_document(&document)
        .expect_err("semantic plan should reject unsupported multiple sources");

    assert!(error.to_string().contains(TRANSFORM_UPPER_CASE));
}

#[test]
fn transform_generator_rejects_unsupported_multiple_sources() -> Result<(), String> {
    init_builtin_registry()?;
    let mapping = multi_source_field_mapping();

    let error = TransformGenerator::generate_transformation(&mapping)
        .expect_err("uppercase should reject multiple source fields");

    assert!(error.to_string().contains(TRANSFORM_UPPER_CASE));
    Ok(())
}

fn init_builtin_registry() -> Result<(), String> {
    seaglass_transformations::init::try_init_builtin_transformations()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn mapping_document(mappings: Vec<FieldMapping>) -> MappingDocument {
    MappingDocument {
        metadata: MappingMetadata {
            name: DOCUMENT_NAME.to_string(),
            version: DOCUMENT_VERSION.to_string(),
            description: None,
            author: None,
            created_at: None,
        },
        source: data_endpoint(),
        target: data_endpoint(),
        mappings,
        validation: None,
    }
}

fn data_endpoint() -> DataEndpoint {
    DataEndpoint {
        format: DataFormat::Csv,
        schema: None,
        options: None,
    }
}

fn field_mapping(source: &str, target: &str, transform: &str) -> FieldMapping {
    FieldMapping {
        source_field: FieldReference::Single(source.to_string()),
        target_field: target.to_string(),
        transformation_type: transform.to_string(),
        params: None,
        where_clause: None,
        output_mode: None,
    }
}

fn multi_source_field_mapping() -> FieldMapping {
    FieldMapping {
        source_field: FieldReference::Multiple(vec![
            SOURCE_NAME.to_string(),
            MISSING_SOURCE_NAME.to_string(),
        ]),
        target_field: TARGET_UPPER_NAME.to_string(),
        transformation_type: TRANSFORM_UPPER_CASE.to_string(),
        params: None,
        where_clause: None,
        output_mode: None,
    }
}

fn input_dataframe() -> PolarsResult<DataFrame> {
    df! {
        SOURCE_NAME => &[FIRST_INPUT_NAME, SECOND_INPUT_NAME, THIRD_INPUT_NAME],
    }
}

fn expected_uppercase_values() -> Vec<&'static str> {
    vec![FIRST_OUTPUT_NAME, SECOND_OUTPUT_NAME, THIRD_OUTPUT_NAME]
}

fn string_values(column: &Column) -> Result<Vec<&str>, PolarsError> {
    Ok(column.str()?.iter().flatten().collect())
}
