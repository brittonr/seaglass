#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_types::pipeline::{Node, Pipeline, Transformation, Validation};
use seaglass_validation::validation::column_validation::{
    ColumnReferenceType, ColumnValidationService, ValidationResult,
};
use std::collections::HashMap;

const NODE_ID: &str = "node-1";
const NODE_NAME: &str = "Test Node";
const TARGET_COLUMN: &str = "customer_id";
const OTHER_COLUMN: &str = "status";
const UNKNOWN_COLUMN: &str = "unknown_column";
const PARAM_SECONDARY_COLUMN: &str = "tenant_id";
const TARGET_TRANSFORM_INDEX: u32 = 0;
const WHERE_TRANSFORM_INDEX: u32 = 1;
const PARAM_TRANSFORM_INDEX: u32 = 2;
const VALIDATION_WHERE_INDEX: u32 = 3;
const EXPECTED_COMPATIBILITY_DEPENDENCY_COUNT: usize = 4;
const PARAMETER_LIST_KEY: &str = "by";
const PARAMETER_COLUMNS_KEY: &str = "columns";
const WHERE_THRESHOLD: &str = "10";
const IGNORED_LITERAL: &str = "literal";
const INVALID_JSON_PARAMETER_LIST: &str = "not-json";
const UNSUPPORTED_PARAMETER_SHAPE: &str = "[{\"name\":\"customer_id\"}]";

// --- ValidationResult ---

#[test]
fn validation_result_success() {
    let r = ValidationResult::success();
    assert!(r.is_valid());
    assert!(!r.has_errors());
    assert!(!r.has_warnings());
}

#[test]
fn validation_result_error() {
    let r = ValidationResult::error("bad".into());
    assert!(!r.is_valid());
    assert!(r.has_errors());
}

#[test]
fn validation_result_add_error() {
    let mut r = ValidationResult::new();
    r.add_error("first error".into());
    assert!(r.has_errors());
    assert!(!r.is_valid());
}

#[test]
fn validation_result_add_warning() {
    let mut r = ValidationResult::new();
    r.add_warning("watch out".into());
    assert!(r.has_warnings());
    assert!(r.is_valid());
}

#[test]
fn validation_result_add_error_with_context() {
    let mut r = ValidationResult::new();
    r.add_error_with_context("err".into(), vec!["col1".into()], vec![NODE_ID.into()]);
    assert!(r.has_errors());
}

// --- ColumnValidationService ---

fn empty_pipeline() -> Pipeline {
    Pipeline::new()
}

fn pipeline_with_transform(column: &str) -> Pipeline {
    let mut pipeline = Pipeline::new();
    let mut node = Node::new((NODE_ID).try_into().expect("valid fixture ID"), NODE_NAME);
    node.add_transformation(Transformation::new("UpperCase", column, "upper"));
    pipeline.pipeline.push(node);
    pipeline
}

fn compatibility_pipeline() -> Pipeline {
    let mut node = Node::new((NODE_ID).try_into().expect("valid fixture ID"), NODE_NAME);

    node.add_transformation(
        Transformation::new("UpperCase", TARGET_COLUMN, "target column")
            .with_index(TARGET_TRANSFORM_INDEX),
    );
    node.add_transformation(
        Transformation::new("Filter", OTHER_COLUMN, "where reference")
            .with_where_clause(format!("`{TARGET_COLUMN}` >= {WHERE_THRESHOLD}"))
            .with_index(WHERE_TRANSFORM_INDEX),
    );
    node.add_transformation(
        Transformation::new("Join", OTHER_COLUMN, "parameter reference")
            .with_params(parameter_list(TARGET_COLUMN))
            .with_index(PARAM_TRANSFORM_INDEX),
    );

    let mut where_validation =
        Validation::new("where validation", OTHER_COLUMN, "bad where clause")
            .with_index(VALIDATION_WHERE_INDEX);
    where_validation.where_clause = Some(format!("{TARGET_COLUMN} != '{IGNORED_LITERAL}'"));
    node.validations.push(where_validation);

    Pipeline::with_nodes(vec![node])
}

fn invalid_parameter_pipeline() -> Pipeline {
    let mut node = Node::new((NODE_ID).try_into().expect("valid fixture ID"), NODE_NAME);
    node.add_transformation(
        Transformation::new("Join", OTHER_COLUMN, "invalid json")
            .with_params(invalid_json_params()),
    );
    node.add_transformation(
        Transformation::new("Join", OTHER_COLUMN, "unsupported shape")
            .with_params(unsupported_shape_params()),
    );
    Pipeline::with_nodes(vec![node])
}

fn parameter_list(column: &str) -> HashMap<String, String> {
    let mut params = HashMap::new();
    params.insert(
        PARAMETER_LIST_KEY.to_string(),
        format!("[\"{column}\", \"{PARAM_SECONDARY_COLUMN}\"]"),
    );
    params
}

fn invalid_json_params() -> HashMap<String, String> {
    let mut params = HashMap::new();
    params.insert(
        PARAMETER_LIST_KEY.to_string(),
        INVALID_JSON_PARAMETER_LIST.to_string(),
    );
    params
}

fn unsupported_shape_params() -> HashMap<String, String> {
    let mut params = HashMap::new();
    params.insert(
        PARAMETER_COLUMNS_KEY.to_string(),
        UNSUPPORTED_PARAMETER_SHAPE.to_string(),
    );
    params
}

#[test]
fn find_column_dependencies_empty_name() {
    let pipeline = empty_pipeline();
    let deps = ColumnValidationService::find_column_dependencies("", &pipeline);
    assert!(deps.is_empty());
}

#[test]
fn find_detailed_column_dependencies_empty_name() {
    let pipeline = empty_pipeline();
    let deps = ColumnValidationService::find_detailed_column_dependencies("", &pipeline);
    assert!(deps.is_empty());
}

#[test]
fn find_column_dependencies_no_matches() {
    let pipeline = pipeline_with_transform("other_col");
    let deps = ColumnValidationService::find_column_dependencies("my_col", &pipeline);
    assert!(deps.is_empty());
}

#[test]
fn find_column_dependencies_with_match() {
    let pipeline = pipeline_with_transform("name");
    let deps = ColumnValidationService::find_column_dependencies("name", &pipeline);
    assert!(!deps.is_empty());
}

#[test]
fn find_column_dependencies_empty_pipeline() {
    let pipeline = empty_pipeline();
    let deps = ColumnValidationService::find_column_dependencies("name", &pipeline);
    assert!(deps.is_empty());
}

#[test]
fn facade_column_dependency_records_preserve_core_results() {
    let pipeline = compatibility_pipeline();

    let facade_deps = ColumnValidationService::find_column_dependencies(TARGET_COLUMN, &pipeline);

    assert_eq!(facade_deps.len(), EXPECTED_COMPATIBILITY_DEPENDENCY_COUNT);
    assert!(facade_deps.iter().any(|dep| {
        dep.index == Some(PARAM_TRANSFORM_INDEX)
            && dep.reference_type == ColumnReferenceType::TransformationParameter
    }));
}

#[test]
fn facade_detailed_dependencies_use_validation_owned_facts() {
    let pipeline = compatibility_pipeline();

    let facade_deps =
        ColumnValidationService::find_detailed_column_dependencies(TARGET_COLUMN, &pipeline);

    assert!(!facade_deps.is_empty());
}

#[test]
fn malformed_parameter_lists_block_column_rename() {
    let malformed = invalid_parameter_pipeline();
    let well_formed = compatibility_pipeline();

    assert!(
        !ColumnValidationService::validate_column_rename(UNKNOWN_COLUMN, "renamed", &malformed)
            .is_valid()
    );
    assert!(
        ColumnValidationService::validate_column_rename(UNKNOWN_COLUMN, "renamed", &well_formed)
            .is_valid()
    );
}
