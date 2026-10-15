#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
use seaglass_transformations::parameter_validator::ParameterValidator;
use std::collections::HashMap;

struct TestValidator;

impl ParameterValidator for TestValidator {}

// ── Generators ──────────────────────────────────────────────────────

fn param_name_gen() -> impl hegel::Generator<String> {
    sampled_from(vec![
        "value".to_string(),
        "count".to_string(),
        "pattern".to_string(),
        "divisor".to_string(),
        "threshold".to_string(),
    ])
}

fn numeric_str_gen() -> impl hegel::Generator<String> {
    floats::<f64>()
        .min_value(-1e6)
        .max_value(1e6)
        .allow_nan(false)
        .allow_infinity(false)
        .map(|f| f.to_string())
}

fn positive_int_str_gen() -> impl hegel::Generator<String> {
    integers::<u32>()
        .min_value(0)
        .max_value(10_000)
        .map(|n| n.to_string())
}

// ── Property Tests ──────────────────────────────────────────────────

#[hegel::test]
fn empty_params_validates_no_params(_tc: TestCase) {
    let params = HashMap::new();
    let validator = TestValidator;
    assert!(validator.validate_no_params(&params).is_ok());
}

#[hegel::test]
fn nonempty_params_fails_no_params(tc: TestCase) {
    let name = tc.draw(param_name_gen());
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert(name, "anything".to_string());
    assert!(
        validator.validate_no_params(&params).is_err(),
        "non-empty params should fail validate_no_params"
    );
}

#[hegel::test]
fn present_param_passes_required(tc: TestCase) {
    let name = tc.draw(param_name_gen());
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert(name.clone(), "some_value".to_string());
    assert!(validator.validate_required_param(&params, &name).is_ok());
}

#[hegel::test]
fn missing_param_fails_required(tc: TestCase) {
    let name = tc.draw(param_name_gen());
    let params = HashMap::new();
    let validator = TestValidator;
    assert!(
        validator.validate_required_param(&params, &name).is_err(),
        "missing param should fail required validation"
    );
}

#[hegel::test]
fn valid_number_parses(tc: TestCase) {
    let name = tc.draw(param_name_gen());
    let val = tc.draw(numeric_str_gen());
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert(name.clone(), val.clone());

    let result = validator.validate_required_numeric_param(&params, &name);
    assert!(result.is_ok(), "valid number '{val}' should parse");
}

#[hegel::test]
fn non_numeric_string_fails(tc: TestCase) {
    let name = tc.draw(param_name_gen());
    let bad = tc.draw(sampled_from(vec![
        "abc".to_string(),
        "12.34.56".to_string(),
        "not_a_number".to_string(),
        "".to_string(),
    ]));
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert(name.clone(), bad.clone());

    let result = validator.validate_required_numeric_param(&params, &name);
    assert!(
        result.is_err(),
        "non-numeric '{bad}' should fail numeric validation"
    );
}

#[hegel::test]
fn valid_positive_integer_parses(tc: TestCase) {
    let name = tc.draw(param_name_gen());
    let val = tc.draw(positive_int_str_gen());
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert(name.clone(), val.clone());

    let result = validator.validate_required_positive_integer_param(&params, &name);
    assert!(result.is_ok(), "valid positive int '{val}' should parse");
}

#[hegel::test]
fn negative_fails_positive_integer(tc: TestCase) {
    let name = tc.draw(param_name_gen());
    let neg = tc.draw(
        integers::<i32>()
            .min_value(-10000)
            .max_value(-1)
            .map(|n| n.to_string()),
    );
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert(name.clone(), neg.clone());

    let result = validator.validate_required_positive_integer_param(&params, &name);
    assert!(
        result.is_err(),
        "negative '{neg}' should fail positive integer validation"
    );
}

#[hegel::test]
fn optional_missing_returns_none(tc: TestCase) {
    let name = tc.draw(param_name_gen());
    let params = HashMap::new();
    let validator = TestValidator;

    let result = validator.validate_optional_numeric_param(&params, &name);
    assert!(result.is_ok());
    let Ok(value) = result else {
        return;
    };
    assert_eq!(value, None, "missing optional should return None");
}

#[hegel::test]
fn optional_present_returns_some(tc: TestCase) {
    let name = tc.draw(param_name_gen());
    let val = tc.draw(numeric_str_gen());
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert(name.clone(), val);

    let result = validator.validate_optional_numeric_param(&params, &name);
    assert!(result.is_ok());
    let Ok(value) = result else {
        return;
    };
    assert!(value.is_some(), "present optional should return Some");
}

#[hegel::test]
fn zero_fails_non_zero_validation(_tc: TestCase) {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("divisor".to_string(), "0".to_string());

    let result = validator.validate_numeric_param_non_zero(&params, "divisor");
    assert!(result.is_err(), "zero should fail non-zero validation");
}

#[hegel::test]
fn nonzero_passes_non_zero_validation(tc: TestCase) {
    let val = tc.draw(
        floats::<f64>()
            .min_value(0.001)
            .max_value(1e6)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("divisor".to_string(), val.to_string());

    let result = validator.validate_numeric_param_non_zero(&params, "divisor");
    assert!(
        result.is_ok(),
        "nonzero {val} should pass non-zero validation"
    );
}

#[hegel::test]
fn empty_string_fails_required_string(tc: TestCase) {
    let name = tc.draw(param_name_gen());
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert(name.clone(), "   ".to_string());

    let result = validator.validate_required_string_param(&params, &name);
    assert!(
        result.is_err(),
        "whitespace-only should fail required string"
    );
}

#[hegel::test]
fn nonempty_string_passes_required_string(tc: TestCase) {
    let name = tc.draw(param_name_gen());
    let val = tc.draw(text().min_size(1).max_size(50));
    tc.assume(!val.trim().is_empty());
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert(name.clone(), val);

    let result = validator.validate_required_string_param(&params, &name);
    assert!(
        result.is_ok(),
        "non-empty string should pass required string"
    );
}
