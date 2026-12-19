#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for contract_validation module — Rust-side parameter validation.

#![cfg(feature = "registry-contracts")]

use seaglass_config_nickel::contract_validation::{
    validate_pipeline_contracts, validate_pipeline_contracts_from_operations, ContractViolation,
};
use seaglass_registry_model::{
    OperationMetadata, ParameterDef, ParameterField, ParameterSchema, ParameterType,
    ParameterValueType, ProviderCapability, TableSchemaRef, TransformationMetadata,
};
use serde_json::json;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn meta(name: &str, params: Vec<ParameterDef>) -> TransformationMetadata {
    TransformationMetadata::new(name, params)
}

fn required_string(name: &str) -> ParameterDef {
    ParameterDef::required(name, ParameterType::String)
}

fn optional_string(name: &str) -> ParameterDef {
    ParameterDef::new(name)
}

fn required_number(name: &str, min: Option<f64>, max: Option<f64>) -> ParameterDef {
    ParameterDef::required(name, ParameterType::Number { min, max })
}

fn required_integer(name: &str, min: Option<i64>, max: Option<i64>) -> ParameterDef {
    ParameterDef::required(name, ParameterType::Integer { min, max })
}

fn required_bool(name: &str) -> ParameterDef {
    ParameterDef::required(name, ParameterType::Boolean)
}

fn required_regex(name: &str) -> ParameterDef {
    ParameterDef::required(name, ParameterType::Regex)
}

fn required_enum(name: &str, options: Vec<String>) -> ParameterDef {
    ParameterDef::required(name, ParameterType::Enum { options })
}

fn abi_operation(name: &str) -> OperationMetadata {
    OperationMetadata {
        name: name.to_string(),
        display_name: name.to_string(),
        description: format!("{name} ABI operation"),
        parameter_schema: ParameterSchema {
            fields: vec![
                ParameterField {
                    name: "pattern".to_string(),
                    value_type: ParameterValueType::Regex,
                    required: true,
                    description: "regex pattern".to_string(),
                    default_value: None,
                },
                ParameterField {
                    name: "enabled".to_string(),
                    value_type: ParameterValueType::Boolean,
                    required: false,
                    description: "enable flag".to_string(),
                    default_value: None,
                },
            ],
            allow_extra: false,
        },
        input_schema: TableSchemaRef::Any,
        output_schema: TableSchemaRef::SameAsInput,
        capabilities: vec![ProviderCapability::PureTransformPlan],
        deterministic: true,
    }
}

fn pipeline_json(transforms: Vec<serde_json::Value>) -> serde_json::Value {
    json!({
        "version": "0.1.0",
        "pipeline": [
            {
                "id": "node_1",
                "name": "Test Node",
                "transformations": transforms,
            }
        ]
    })
}

fn transform_json(type_name: &str, params: serde_json::Value) -> serde_json::Value {
    json!({
        "type": type_name,
        "column": "col",
        "index": 0,
        "params": params,
    })
}

// ---------------------------------------------------------------------------
// Structural tests
// ---------------------------------------------------------------------------

#[test]
fn empty_pipeline_no_violations() {
    let pipeline = json!({ "version": "0.1.0", "pipeline": [] });
    let metadata = vec![meta("UpperCase", vec![])];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert!(violations.is_empty());
}

#[test]
fn no_pipeline_key_no_violations() {
    let pipeline = json!({ "version": "0.1.0" });
    let metadata = vec![meta("UpperCase", vec![])];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert!(violations.is_empty());
}

#[test]
fn unknown_transformation_skipped() {
    let pipeline = pipeline_json(vec![transform_json(
        "UnknownPlugin",
        json!({ "foo": "bar" }),
    )]);
    let metadata = vec![meta("UpperCase", vec![])];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert!(violations.is_empty());
}

#[test]
fn no_param_transforms_pass() {
    let pipeline = pipeline_json(vec![
        json!({ "type": "UpperCase", "column": "name", "index": 0 }),
    ]);
    let metadata = vec![meta("UpperCase", vec![])];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert!(violations.is_empty());
}

// ---------------------------------------------------------------------------
// Required parameters
// ---------------------------------------------------------------------------

#[test]
fn required_param_present_passes() {
    let pipeline = pipeline_json(vec![transform_json(
        "RegexReplace",
        json!({ "pattern": "\\d+", "replacement": "X" }),
    )]);
    let metadata = vec![meta(
        "RegexReplace",
        vec![required_string("pattern"), required_string("replacement")],
    )];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert!(violations.is_empty());
}

#[test]
fn required_param_missing_reports_violation() {
    let pipeline = pipeline_json(vec![transform_json(
        "RegexReplace",
        json!({ "pattern": "\\d+" }),
    )]);
    let metadata = vec![meta(
        "RegexReplace",
        vec![required_string("pattern"), required_string("replacement")],
    )];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].parameter, "replacement");
    assert!(violations[0].message.contains("missing"));
}

#[test]
fn optional_param_missing_passes() {
    let pipeline = pipeline_json(vec![transform_json(
        "RegexReplace",
        json!({ "pattern": "\\d+" }),
    )]);
    let metadata = vec![meta(
        "RegexReplace",
        vec![required_string("pattern"), optional_string("flags")],
    )];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert!(violations.is_empty());
}

#[test]
fn missing_params_entirely_reports_required() {
    let pipeline = pipeline_json(vec![
        json!({ "type": "RegexReplace", "column": "col", "index": 0 }),
    ]);
    let metadata = vec![meta("RegexReplace", vec![required_string("pattern")])];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].parameter, "pattern");
}

// ---------------------------------------------------------------------------
// Number validation
// ---------------------------------------------------------------------------

#[test]
fn valid_number_passes() {
    let pipeline = pipeline_json(vec![transform_json("Scale", json!({ "factor": "2.5" }))]);
    let metadata = vec![meta("Scale", vec![required_number("factor", None, None)])];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert!(violations.is_empty());
}

#[test]
fn non_numeric_string_fails_number() {
    let pipeline = pipeline_json(vec![transform_json("Scale", json!({ "factor": "abc" }))]);
    let metadata = vec![meta("Scale", vec![required_number("factor", None, None)])];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("expected a number"));
}

#[test]
fn number_below_min_fails() {
    let pipeline = pipeline_json(vec![transform_json("Scale", json!({ "factor": "-5" }))]);
    let metadata = vec![meta(
        "Scale",
        vec![required_number("factor", Some(0.0), None)],
    )];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("below minimum"));
}

#[test]
fn number_above_max_fails() {
    let pipeline = pipeline_json(vec![transform_json("Scale", json!({ "factor": "200" }))]);
    let metadata = vec![meta(
        "Scale",
        vec![required_number("factor", None, Some(100.0))],
    )];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("exceeds maximum"));
}

// ---------------------------------------------------------------------------
// Integer validation
// ---------------------------------------------------------------------------

#[test]
fn valid_integer_passes() {
    let pipeline = pipeline_json(vec![transform_json("Split", json!({ "index": "3" }))]);
    let metadata = vec![meta("Split", vec![required_integer("index", None, None)])];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert!(violations.is_empty());
}

#[test]
fn float_string_fails_integer() {
    let pipeline = pipeline_json(vec![transform_json("Split", json!({ "index": "2.5" }))]);
    let metadata = vec![meta("Split", vec![required_integer("index", None, None)])];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("expected an integer"));
}

#[test]
fn integer_below_min_fails() {
    let pipeline = pipeline_json(vec![transform_json("Split", json!({ "index": "-1" }))]);
    let metadata = vec![meta(
        "Split",
        vec![required_integer("index", Some(0), None)],
    )];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("below minimum"));
}

#[test]
fn integer_above_max_fails() {
    let pipeline = pipeline_json(vec![transform_json("Split", json!({ "index": "50" }))]);
    let metadata = vec![meta(
        "Split",
        vec![required_integer("index", None, Some(10))],
    )];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("exceeds maximum"));
}

// ---------------------------------------------------------------------------
// Boolean validation
// ---------------------------------------------------------------------------

#[test]
fn valid_booleans_pass() {
    for val in &["true", "false"] {
        let pipeline = pipeline_json(vec![transform_json("Toggle", json!({ "flag": val }))]);
        let metadata = vec![meta("Toggle", vec![required_bool("flag")])];
        let violations = validate_pipeline_contracts(&pipeline, &metadata);
        assert!(violations.is_empty(), "'{val}' should pass");
    }
}

#[test]
fn invalid_boolean_fails() {
    let pipeline = pipeline_json(vec![transform_json("Toggle", json!({ "flag": "yes" }))]);
    let metadata = vec![meta("Toggle", vec![required_bool("flag")])];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("expected 'true' or 'false'"));
}

// ---------------------------------------------------------------------------
// Regex validation
// ---------------------------------------------------------------------------

#[test]
fn valid_regex_passes() {
    let pipeline = pipeline_json(vec![transform_json(
        "Match",
        json!({ "pattern": "^[a-z]+$" }),
    )]);
    let metadata = vec![meta("Match", vec![required_regex("pattern")])];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert!(violations.is_empty());
}

#[test]
fn invalid_regex_fails() {
    let pipeline = pipeline_json(vec![transform_json(
        "Match",
        json!({ "pattern": "[unclosed" }),
    )]);
    let metadata = vec![meta("Match", vec![required_regex("pattern")])];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("invalid regex"));
}

// ---------------------------------------------------------------------------
// Enum validation
// ---------------------------------------------------------------------------

#[test]
fn valid_enum_passes() {
    let pipeline = pipeline_json(vec![transform_json("Pad", json!({ "side": "left" }))]);
    let metadata = vec![meta(
        "Pad",
        vec![required_enum(
            "side",
            vec!["left".into(), "right".into(), "both".into()],
        )],
    )];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert!(violations.is_empty());
}

#[test]
fn invalid_enum_fails() {
    let pipeline = pipeline_json(vec![transform_json("Pad", json!({ "side": "center" }))]);
    let metadata = vec![meta(
        "Pad",
        vec![required_enum(
            "side",
            vec!["left".into(), "right".into(), "both".into()],
        )],
    )];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("not in allowed values"));
}

// ---------------------------------------------------------------------------
// Multiple violations
// ---------------------------------------------------------------------------

#[test]
fn multiple_violations_in_one_transform() {
    let pipeline = pipeline_json(vec![transform_json(
        "Scale",
        json!({ "factor": "abc", "offset": "xyz" }),
    )]);
    let metadata = vec![meta(
        "Scale",
        vec![
            required_number("factor", None, None),
            required_number("offset", None, None),
        ],
    )];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 2);
}

#[test]
fn violations_across_multiple_transforms() {
    let pipeline = pipeline_json(vec![
        transform_json("Scale", json!({ "factor": "abc" })),
        transform_json("Match", json!({ "pattern": "[bad" })),
    ]);
    let metadata = vec![
        meta("Scale", vec![required_number("factor", None, None)]),
        meta("Match", vec![required_regex("pattern")]),
    ];
    let violations = validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), 2);
}

#[test]
fn abi_operation_metadata_drives_pipeline_contract_validation() {
    let operation = abi_operation("Match");

    let valid = pipeline_json(vec![transform_json(
        "Match",
        json!({ "pattern": "^[a-z]+$", "enabled": "true" }),
    )]);
    let violations =
        validate_pipeline_contracts_from_operations(&valid, std::slice::from_ref(&operation));
    assert!(violations.is_empty());

    let invalid = pipeline_json(vec![transform_json(
        "Match",
        json!({ "pattern": "[bad", "enabled": "yes" }),
    )]);
    let violations = validate_pipeline_contracts_from_operations(&invalid, &[operation]);
    assert_eq!(violations.len(), 2);
    assert!(violations
        .iter()
        .any(|violation| violation.parameter == "pattern"));
    assert!(violations
        .iter()
        .any(|violation| violation.parameter == "enabled"));
}

// ---------------------------------------------------------------------------
// Display trait
// ---------------------------------------------------------------------------

#[test]
fn violation_display_with_parameter() {
    let v = ContractViolation {
        node_id: "node_1".into(),
        transformation: "RegexReplace".into(),
        parameter: "pattern".into(),
        message: "invalid regex".into(),
    };
    let s = v.to_string();
    assert!(s.contains("node_1"));
    assert!(s.contains("RegexReplace"));
    assert!(s.contains("pattern"));
    assert!(s.contains("invalid regex"));
}

#[test]
fn violation_display_without_parameter() {
    let v = ContractViolation {
        node_id: "node_2".into(),
        transformation: "Split".into(),
        parameter: String::new(),
        message: "missing params".into(),
    };
    let s = v.to_string();
    assert!(s.contains("node_2"));
    assert!(s.contains("Split"));
    assert!(s.contains("missing params"));
    // Should NOT contain a dot separator for empty parameter
    assert!(!s.contains("Split."));
}
