//! Observable parameter definition and validation behavior.

use super::*;

const PARAMETER_NAME: &str = "threshold";
const COLUMN_NAME: &str = "amount";
const VALID_INTEGER: &str = "5";
const BELOW_INTEGER: &str = "-1";
const INVALID_INTEGER: &str = "abc";
const INTEGER_MINIMUM: i64 = 0;
const INTEGER_MAXIMUM: i64 = 10;
const MODE_FAST: &str = "fast";
const MODE_ACCURATE: &str = "accurate";
const MODE_MISSING: &str = "missing";

#[test]
fn delegated_accepts_valid_integer() {
    let result = parameter_input_validate_value(VALID_INTEGER, &integer_param(), &[]);

    assert_eq!(result, Ok(()));
}

#[test]
fn delegated_rejects_invalid_integer() {
    let result = parameter_input_validate_value(INVALID_INTEGER, &integer_param(), &[]);

    assert_eq!(result, Err(super::super::ParameterValidationError::InvalidFormat));
}

#[test]
fn delegated_rejects_below_minimum_integer() {
    let result = parameter_input_validate_value(BELOW_INTEGER, &integer_param(), &[]);

    assert_eq!(
        result,
        Err(super::super::ParameterValidationError::Custom(
            "Value must be at least 0".to_string()
        ))
    );
}

#[test]
fn delegated_accepts_available_column() {
    let param = seaglass_registry_model::ParameterDef::required(
        PARAMETER_NAME,
        seaglass_registry_model::ParameterType::Column,
    );
    let columns = vec![COLUMN_NAME.to_string()];

    let result = parameter_input_validate_value(COLUMN_NAME, &param, &columns);

    assert_eq!(result, Ok(()));
}

#[test]
fn delegated_rejects_missing_column() {
    let param = seaglass_registry_model::ParameterDef::required(
        PARAMETER_NAME,
        seaglass_registry_model::ParameterType::Column,
    );
    let columns = vec![COLUMN_NAME.to_string()];

    let result = parameter_input_validate_value("other", &param, &columns);

    assert_eq!(result, Err(super::super::ParameterValidationError::InvalidColumn));
}

#[test]
fn delegated_accepts_enum_option() {
    let param = enum_param();

    let result = parameter_input_validate_value(MODE_FAST, &param, &[]);

    assert_eq!(result, Ok(()));
}

#[test]
fn delegated_rejects_unknown_enum_option() {
    let param = enum_param();

    let result = parameter_input_validate_value(MODE_MISSING, &param, &[]);

    assert_eq!(
        result,
        Err(super::super::ParameterValidationError::Custom(
            "Must be one of: fast, accurate".to_string()
        ))
    );
}

fn integer_param() -> seaglass_registry_model::ParameterDef {
    seaglass_registry_model::ParameterDef::required(
        PARAMETER_NAME,
        seaglass_registry_model::ParameterType::Integer {
            min: Some(INTEGER_MINIMUM),
            max: Some(INTEGER_MAXIMUM),
        },
    )
}

fn enum_param() -> seaglass_registry_model::ParameterDef {
    seaglass_registry_model::ParameterDef::required(
        PARAMETER_NAME,
        seaglass_registry_model::ParameterType::Enum {
            options: vec![MODE_FAST.to_string(), MODE_ACCURATE.to_string()],
        },
    )
}
