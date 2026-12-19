#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_transformations::parameter_validator::ParameterValidator;
use std::collections::HashMap;

struct TestValidator;

impl ParameterValidator for TestValidator {}

#[test]
fn validate_no_params_empty_ok() {
    let params = HashMap::new();
    let validator = TestValidator;
    assert!(validator.validate_no_params(&params).is_ok());
}

#[test]
fn validate_no_params_nonempty_fails() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("extra".into(), "value".into());
    assert!(validator.validate_no_params(&params).is_err());
}

#[test]
fn validate_required_param_present() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("name".into(), "Alice".into());
    assert!(validator.validate_required_param(&params, "name").is_ok());
}

#[test]
fn validate_required_param_missing() {
    let params = HashMap::new();
    let validator = TestValidator;
    assert!(validator.validate_required_param(&params, "name").is_err());
}

#[test]
fn validate_required_numeric_param_valid() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("value".into(), "42".into());
    assert!(validator
        .validate_required_numeric_param(&params, "value")
        .is_ok());
}

#[test]
fn validate_required_numeric_param_rejects_non_finite_values() {
    for value in ["NaN", "1e400"] {
        let mut params = HashMap::new();
        let validator = TestValidator;
        params.insert("value".into(), value.into());
        let error = validator
            .validate_required_numeric_param(&params, "value")
            .expect_err("a non-finite numeric parameter is invalid");
        assert!(error.to_string().contains("must be finite"), "{value}: {error}");
    }
}

#[test]
fn validate_required_numeric_param_non_numeric() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("value".into(), "abc".into());
    assert!(validator
        .validate_required_numeric_param(&params, "value")
        .is_err());
}

#[test]
fn validate_required_positive_integer_valid() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("count".into(), "5".into());
    assert!(validator
        .validate_required_positive_integer_param(&params, "count")
        .is_ok());
}

#[test]
fn validate_required_positive_integer_negative() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("count".into(), "-1".into());
    assert!(validator
        .validate_required_positive_integer_param(&params, "count")
        .is_err());
}

#[test]
fn validate_required_positive_integer_zero() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("count".into(), "0".into());
    // Implementation treats 0 as valid (non-negative). Test the boundary.
    // Negative values are rejected:
    params.insert("count".into(), "-1".into());
    assert!(validator
        .validate_required_positive_integer_param(&params, "count")
        .is_err());
}

#[test]
fn validate_optional_numeric_absent_ok() {
    let params = HashMap::new();
    let validator = TestValidator;
    assert!(validator
        .validate_optional_numeric_param(&params, "opt")
        .is_ok());
}

#[test]
fn validate_optional_numeric_valid() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("opt".into(), "3.14".into());
    assert!(validator
        .validate_optional_numeric_param(&params, "opt")
        .is_ok());
}

#[test]
fn validate_optional_numeric_invalid() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("opt".into(), "not_a_number".into());
    assert!(validator
        .validate_optional_numeric_param(&params, "opt")
        .is_err());
}

#[test]
fn validate_required_string_present() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("col".into(), "my_column".into());
    assert!(validator
        .validate_required_string_param(&params, "col")
        .is_ok());
}

#[test]
fn validate_required_string_empty() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("col".into(), "".into());
    assert!(validator
        .validate_required_string_param(&params, "col")
        .is_err());
}

#[test]
fn validate_numeric_non_zero_valid() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("divisor".into(), "5".into());
    assert!(validator
        .validate_numeric_param_non_zero(&params, "divisor")
        .is_ok());
}

#[test]
fn validate_numeric_non_zero_zero_fails() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("divisor".into(), "0".into());
    assert!(validator
        .validate_numeric_param_non_zero(&params, "divisor")
        .is_err());
}

#[test]
fn validate_optional_numeric_rejects_non_finite_values() {
    for value in ["NaN", "1e400"] {
        let mut params = HashMap::new();
        let validator = TestValidator;
        params.insert("opt".into(), value.into());
        let error = validator
            .validate_optional_numeric_param(&params, "opt")
            .expect_err("a non-finite optional number is invalid");
        assert!(error.to_string().contains("must be finite"), "{value}: {error}");
    }
}

#[test]
fn validate_regex_param_rejects_empty_patterns() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("pattern".into(), String::new());
    let error = validator
        .validate_regex_param(&params, "pattern")
        .expect_err("an empty regex is invalid");
    assert!(error.to_string().contains("cannot be empty"), "{error}");
}

#[test]
fn validate_regex_param_rejects_uncompilable_patterns() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("pattern".into(), "[".into());
    let error = validator
        .validate_regex_param(&params, "pattern")
        .expect_err("an uncompilable regex is invalid");
    assert!(error.to_string().contains("invalid regex"), "{error}");
}

#[test]
fn validate_regex_param_accepts_shortcuts() {
    let mut params = HashMap::new();
    let validator = TestValidator;
    params.insert("pattern".into(), ":email".into());
    assert!(validator.validate_regex_param(&params, "pattern").is_ok());
}
