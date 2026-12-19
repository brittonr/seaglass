#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
use seaglass_pipeline::executor::validation::{apply_node_validation, NodeValidationContext};
use seaglass_types::pipeline::validation_item::Validation;
use seaglass_types::validation::ValidationMode;

const NODE_ID: &str = "validation_node";
const NODE_NAME: &str = "Validation Node";
const NAME_COLUMN: &str = "name";
const VALIDATION_NAME: &str = "name_present";
const VALIDATION_DESCRIPTION: &str = "Name must be present";
const VALIDATION_EXPRESSION: &str = "name != ''";
const VALIDATION_ERROR: &str = "Name is required";
const VALIDATION_SEVERITY: &str = "error";
const TRANSFORM_ORDER: u32 = 0;
const EXPECTED_FAILURE_COUNT: usize = 1;
const AMOUNT_COLUMN: &str = "amount";
const CATEGORY_COLUMN: &str = "category";
const MALFORMED_AGGREGATE_EXPRESSION: &str = "SUM(amount) GROUP BY category,";
const TOO_MANY_AGGREGATE_GROUPS: usize = 10_001;
const AGGREGATE_GROUP_LIMIT: usize = 10_000;

fn validation_rule(mode: ValidationMode) -> Validation {
    validation_rule_with_expression(mode, VALIDATION_EXPRESSION)
}

fn validation_rule_with_expression(mode: ValidationMode, expression: &str) -> Validation {
    Validation {
        name: VALIDATION_NAME.to_string(),
        description: Some(VALIDATION_DESCRIPTION.to_string()),
        expression: Some(expression.to_string()),
        column: Some(NAME_COLUMN.to_string()),
        severity: Some(VALIDATION_SEVERITY.to_string()),
        active: true,
        where_clause: None,
        enabled: true,
        error_message: VALIDATION_ERROR.to_string(),
        mode,
        index: TRANSFORM_ORDER,
        color: None,
        tags: Vec::new(),
    }
}

fn validation_input() -> Result<DataFrame, String> {
    df![NAME_COLUMN => ["", "alice"]]
        .map_err(|error| format!("validation input dataframe should build: {error}"))
}

fn aggregate_validation_input() -> Result<DataFrame, String> {
    df![
        CATEGORY_COLUMN => ["a", "a", "b"],
        AMOUNT_COLUMN => [1i64, 2, 3],
    ]
    .map_err(|error| format!("aggregate validation input dataframe should build: {error}"))
}

fn oversized_aggregate_validation_input() -> Result<DataFrame, String> {
    let categories: Vec<_> = (0..TOO_MANY_AGGREGATE_GROUPS)
        .map(|index| format!("group_{index}"))
        .collect();
    let amounts: Vec<_> = vec![1i64; TOO_MANY_AGGREGATE_GROUPS];

    df![
        CATEGORY_COLUMN => categories,
        AMOUNT_COLUMN => amounts,
    ]
    .map_err(|error| {
        format!("oversized aggregate validation input dataframe should build: {error}")
    })
}

fn node_validation_context() -> NodeValidationContext<'static> {
    NodeValidationContext {
        node_id: NODE_ID,
        node_name: NODE_NAME,
    }
}

#[test]
fn fail_mode_records_structured_error() -> Result<(), String> {
    let dataframe = validation_input()?.into_shared();
    let validations = vec![validation_rule(ValidationMode::Fail)];
    let result = apply_node_validation(&dataframe, &validations, node_validation_context());

    let (_output, findings) =
        result.map_err(|error| format!("fail-mode validation should return findings: {error}"))?;
    assert_eq!(findings.errors.len(), EXPECTED_FAILURE_COUNT);
    assert_eq!(findings.warnings.len(), 0);
    assert!(findings.errors[0].message().contains(VALIDATION_ERROR));
    Ok(())
}

#[test]
fn skip_mode_positive_records_no_findings() -> Result<(), String> {
    let dataframe = validation_input()?.into_shared();
    let validations = vec![validation_rule(ValidationMode::Skip)];
    let result = apply_node_validation(&dataframe, &validations, node_validation_context());

    let (_output, findings) =
        result.map_err(|error| format!("skip-mode validation should return findings: {error}"))?;
    assert_eq!(findings.errors.len(), 0);
    assert_eq!(findings.warnings.len(), 0);
    Ok(())
}

#[test]
fn malformed_aggregate_validation_fails_closed_at_node_boundary() -> Result<(), String> {
    let dataframe = aggregate_validation_input()?.into_shared();
    let validations = vec![validation_rule_with_expression(
        ValidationMode::Fail,
        MALFORMED_AGGREGATE_EXPRESSION,
    )];

    let (_output, findings) = aggregate_validation_findings(dataframe, validations)?;

    assert_eq!(findings.errors.len(), EXPECTED_FAILURE_COUNT);
    assert_eq!(findings.warnings.len(), 0);

    let message = findings.errors[0].message();
    assert!(
        message.contains("Validation execution error"),
        "expected validation execution error, got: {message}"
    );
    assert!(
        message.contains("Failed to parse aggregate expression"),
        "expected aggregate parser error, got: {message}"
    );
    assert!(
        message.contains("GROUP BY must not end with a comma"),
        "expected separator boundary error, got: {message}"
    );
    Ok(())
}

fn aggregate_validation_findings(
    dataframe: seaglass_dataframe_model::shared_df::SharedDataFrame,
    validations: Vec<Validation>,
) -> Result<
    (
        seaglass_dataframe_model::shared_df::SharedDataFrame,
        seaglass_pipeline::validation::ValidationReport,
    ),
    String,
> {
    apply_node_validation(&dataframe, &validations, node_validation_context())
        .map_err(|error| format!("aggregate validation should return structured findings: {error}"))
}

#[test]
fn oversized_aggregate_validation_fails_closed_at_node_boundary() -> Result<(), String> {
    let dataframe = oversized_aggregate_validation_input()?.into_shared();
    let validations = vec![validation_rule_with_expression(
        ValidationMode::Fail,
        "COUNT(*) GROUP BY category > 0",
    )];

    let (_output, findings) = aggregate_validation_findings(dataframe, validations)?;

    assert_eq!(findings.errors.len(), EXPECTED_FAILURE_COUNT);
    assert_eq!(findings.warnings.len(), 0);

    let message = findings.errors[0].message();
    assert!(
        message.contains("Validation execution error"),
        "expected validation execution error, got: {message}"
    );
    assert!(
        message.contains(&format!(
            "Aggregate validation produced {TOO_MANY_AGGREGATE_GROUPS} groups"
        )),
        "expected group limit error, got: {message}"
    );
    assert!(
        message.contains(&format!("exceeding limit of {AGGREGATE_GROUP_LIMIT}")),
        "expected group limit in error, got: {message}"
    );
    Ok(())
}
