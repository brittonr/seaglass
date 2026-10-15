#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_transformations::error_utils::TransformationErrorUtils;
use seaglass_transformations::registry::ParamValidationError;
use seaglass_types::errors::SchemaError;
use std::collections::HashMap;

fn params(entries: &[(&str, &str)]) -> HashMap<String, String> {
    entries
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

// --- get_required_param ---

#[test]
fn get_required_param_present() {
    let p = params(&[("name", "Alice")]);
    let result = TransformationErrorUtils::get_required_param(&p, "name", "TestTransform");
    assert!(result.is_ok());
    let Ok(value) = result else {
        return;
    };
    assert_eq!(value, "Alice");
}

#[test]
fn get_required_param_missing() {
    let p = params(&[]);
    let result = TransformationErrorUtils::get_required_param(&p, "name", "TestTransform");
    assert!(result.is_err());
    if let Err(SchemaError::MissingParameter {
        transformation,
        parameter,
    }) = result
    {
        assert_eq!(transformation, "TestTransform");
        assert_eq!(parameter, "name");
    }
}

// --- parse_required_integer ---

#[test]
fn parse_required_integer_valid() {
    let p = params(&[("count", "42")]);
    let result = TransformationErrorUtils::parse_required_integer(&p, "count", "Test");
    assert!(result.is_ok());
    let Ok(value) = result else {
        return;
    };
    assert_eq!(value, 42);
}

#[test]
fn parse_required_integer_negative() {
    let p = params(&[("offset", "-10")]);
    let result = TransformationErrorUtils::parse_required_integer(&p, "offset", "Test");
    assert!(result.is_ok());
    let Ok(value) = result else {
        return;
    };
    assert_eq!(value, -10);
}

#[test]
fn parse_required_integer_invalid_string() {
    let p = params(&[("count", "abc")]);
    let result = TransformationErrorUtils::parse_required_integer(&p, "count", "Test");
    assert!(result.is_err());
}

#[test]
fn parse_required_integer_missing() {
    let p = params(&[]);
    let result = TransformationErrorUtils::parse_required_integer(&p, "count", "Test");
    assert!(result.is_err());
}

// --- parse_required_positive_integer ---

#[test]
fn parse_required_positive_integer_valid() {
    let p = params(&[("size", "10")]);
    let result = TransformationErrorUtils::parse_required_positive_integer(&p, "size", "Test");
    assert!(result.is_ok());
    let Ok(value) = result else {
        return;
    };
    assert_eq!(value, 10);
}

#[test]
fn parse_required_positive_integer_zero() {
    let p = params(&[("size", "0")]);
    let result = TransformationErrorUtils::parse_required_positive_integer(&p, "size", "Test");
    assert!(result.is_ok());
    let Ok(value) = result else {
        return;
    };
    assert_eq!(value, 0); // 0 is non-negative
}

#[test]
fn parse_required_positive_integer_negative_errors() {
    let p = params(&[("size", "-5")]);
    let result = TransformationErrorUtils::parse_required_positive_integer(&p, "size", "Test");
    assert!(result.is_err());
}

// --- parse_required_float ---

#[test]
fn parse_required_float_valid() {
    let p = params(&[("rate", "3.14")]);
    let result = TransformationErrorUtils::parse_required_float(&p, "rate", "Test");
    assert!(result.is_ok());
    let Ok(value) = result else {
        return;
    };
    assert!((value - 3.14).abs() < f64::EPSILON);
}

#[test]
fn parse_required_float_integer_string() {
    let p = params(&[("rate", "42")]);
    let result = TransformationErrorUtils::parse_required_float(&p, "rate", "Test");
    assert!(result.is_ok());
    let Ok(value) = result else {
        return;
    };
    assert!((value - 42.0).abs() < f64::EPSILON);
}

#[test]
fn parse_required_float_invalid() {
    let p = params(&[("rate", "not_a_number")]);
    let result = TransformationErrorUtils::parse_required_float(&p, "rate", "Test");
    assert!(result.is_err());
}

// --- get_optional_param_with_default ---

#[test]
fn optional_param_present() {
    let p = params(&[("mode", "fast")]);
    let result = TransformationErrorUtils::get_optional_param_with_default(&p, "mode", "slow");
    assert_eq!(result, "fast");
}

#[test]
fn optional_param_missing_uses_default() {
    let p = params(&[]);
    let result = TransformationErrorUtils::get_optional_param_with_default(&p, "mode", "slow");
    assert_eq!(result, "slow");
}

// --- parse_optional_integer_with_default ---

#[test]
fn optional_int_present() {
    let p = params(&[("limit", "50")]);
    let result = TransformationErrorUtils::parse_optional_integer_with_default(&p, "limit", 10);
    assert!(result.is_ok());
    let Ok(value) = result else {
        return;
    };
    assert_eq!(value, 50);
}

#[test]
fn optional_int_missing_uses_default() {
    let p = params(&[]);
    let result = TransformationErrorUtils::parse_optional_integer_with_default(&p, "limit", 10);
    assert!(result.is_ok());
    let Ok(value) = result else {
        return;
    };
    assert_eq!(value, 10);
}

#[test]
fn optional_int_invalid_errors() {
    let p = params(&[("limit", "abc")]);
    let result = TransformationErrorUtils::parse_optional_integer_with_default(&p, "limit", 10);
    assert!(result.is_err());
}

// --- validate_non_empty_string ---

#[test]
fn validate_non_empty_ok() {
    assert!(TransformationErrorUtils::validate_non_empty_string("hello", "field").is_ok());
}

#[test]
fn validate_non_empty_empty_errors() {
    assert!(TransformationErrorUtils::validate_non_empty_string("", "field").is_err());
}

#[test]
fn validate_non_empty_whitespace_only_errors() {
    assert!(TransformationErrorUtils::validate_non_empty_string("   ", "field").is_err());
}

// --- validation_to_schema_error ---

#[test]
fn convert_missing_param_error() {
    let err = ParamValidationError::MissingParameter("column".to_string());
    let schema_err = TransformationErrorUtils::validation_to_schema_error(err, "UpperCase");
    assert!(matches!(schema_err, SchemaError::MissingParameter { .. }));
    if let SchemaError::MissingParameter {
        transformation,
        parameter,
    } = schema_err
    {
        assert_eq!(transformation, "UpperCase");
        assert_eq!(parameter, "column");
    }
}

#[test]
fn convert_invalid_param_error() {
    let err = ParamValidationError::InvalidParameter {
        parameter: "count".to_string(),
        message: "must be positive".to_string(),
    };
    let schema_err = TransformationErrorUtils::validation_to_schema_error(err, "Split");
    assert!(matches!(
        schema_err,
        SchemaError::InvalidParameterValue { .. }
    ));
    if let SchemaError::InvalidParameterValue {
        parameter, reason, ..
    } = schema_err
    {
        assert_eq!(parameter, "count");
        assert_eq!(reason, "must be positive");
    }
}

#[test]
fn convert_validation_failed_error() {
    let err = ParamValidationError::ValidationFailed("bad input".to_string());
    let schema_err = TransformationErrorUtils::validation_to_schema_error(err, "Test");
    assert!(matches!(
        schema_err,
        SchemaError::InvalidParameterValue { .. }
    ));
    if let SchemaError::InvalidParameterValue { reason, .. } = schema_err {
        assert_eq!(reason, "bad input");
    }
}
