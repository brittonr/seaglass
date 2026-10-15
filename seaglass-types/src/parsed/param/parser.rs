//! Generic parameter parser using `ParameterDef` metadata.
//!
//! `parse_params_from_metadata()` validates parameters against their
//! definitions and returns a `ParsedParams` with typed values. This
//! eliminates per-transformation boilerplate for the common case.

use super::parameter_values::{ParsedParams, TypedParam};
use super::ColumnRef;
use crate::errors::ParamValidationError;
use crate::registry::{ParameterDef, ParameterType, ParameterValidation};
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct RawParamValue<'a> {
    value: &'a str,
    param_name: &'a str,
}

/// Parse and validate parameters against their metadata definitions.
///
/// For each `ParameterDef`:
/// - Required params must be present (or have a default_value)
/// - Values are parsed according to `param_type`
/// - `ParameterValidation` constraints are checked
/// - Missing optional params with defaults get the default value
///
/// Returns a `ParsedParams` with typed values on success.
pub fn parse_params_from_metadata(
    params: &HashMap<String, String>,
    defs: &[ParameterDef],
) -> Result<ParsedParams, ParamValidationError> {
    let mut typed = HashMap::with_capacity(defs.len());
    debug_assert!(typed.is_empty(), "new parsed parameter map starts empty");
    debug_assert!(
        typed.capacity() >= defs.len(),
        "parsed parameter map reserves one slot per definition"
    );

    for def in defs {
        let raw_value = params.get(&def.name).or(def.default_value.as_ref());

        match raw_value {
            None if def.required => {
                return Err(ParamValidationError::MissingParameter(def.name.clone()));
            }
            None => {
                // Optional with no default — skip
                continue;
            }
            Some(value) => {
                let typed_value = parse_value(value, &def.param_type, &def.name)?;
                validate_constraints(&typed_value, &def.validation, &def.name)?;
                typed.insert(def.name.clone(), typed_value);
            }
        }
    }

    debug_assert!(
        typed.len() <= defs.len(),
        "parsed parameter count cannot exceed definition count"
    );
    Ok(ParsedParams::new(typed))
}

/// Parse a string value into a TypedParam based on its ParameterType.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "typed parsing uses stable allocation and parser APIs that are not const on the pinned compiler"
    )
)]
fn parse_value(
    value: &str,
    param_type: &ParameterType,
    param_name: &str,
) -> Result<TypedParam, ParamValidationError> {
    let raw_param = RawParamValue { value, param_name };
    match param_type {
        ParameterType::String => Ok(TypedParam::Text(value.to_string())),
        ParameterType::Number { min, max } => parse_number(value, *min, *max, param_name),
        ParameterType::Integer { min, max } => parse_integer(value, *min, *max, param_name),
        ParameterType::Boolean => parse_boolean(raw_param),
        ParameterType::Column => parse_column(raw_param),
        ParameterType::Regex => parse_regex(raw_param),
        ParameterType::DateFormat => parse_date_format(raw_param),
        ParameterType::Enum { options } => parse_enum(value, options, param_name),
    }
}

fn parse_number(
    value: &str,
    min: Option<f64>,
    max: Option<f64>,
    param_name: &str,
) -> Result<TypedParam, ParamValidationError> {
    let number = value
        .parse()
        .map_err(|_| invalid_param(param_name, format!("Expected a number, got: {value}")))?;
    validate_min(number, min, param_name)?;
    validate_max(number, max, param_name)?;
    Ok(TypedParam::Float(number))
}

fn parse_integer(
    value: &str,
    min: Option<i64>,
    max: Option<i64>,
    param_name: &str,
) -> Result<TypedParam, ParamValidationError> {
    let number = value
        .parse()
        .map_err(|_| invalid_param(param_name, format!("Expected an integer, got: {value}")))?;
    validate_min(number, min, param_name)?;
    validate_max(number, max, param_name)?;
    Ok(TypedParam::Integer(number))
}

fn parse_boolean(input: RawParamValue<'_>) -> Result<TypedParam, ParamValidationError> {
    let lowered = input.value.to_lowercase();
    Ok(TypedParam::Boolean(match lowered.as_str() {
        "true" | "1" | "yes" => true,
        "false" | "0" | "no" => false,
        _ => {
            return Err(invalid_param(
                input.param_name,
                format!("Expected a boolean (true/false), got: {}", input.value),
            ));
        }
    }))
}

fn parse_column(input: RawParamValue<'_>) -> Result<TypedParam, ParamValidationError> {
    let column = ColumnRef::new(input.value)
        .map_err(|_| invalid_param(input.param_name, "Column name cannot be empty".to_string()))?;
    Ok(TypedParam::Column(column))
}

fn parse_regex(input: RawParamValue<'_>) -> Result<TypedParam, ParamValidationError> {
    regex::Regex::new(input.value)
        .map_err(|err| invalid_param(input.param_name, format!("Invalid regex pattern: {err}")))?;
    Ok(TypedParam::Regex(input.value.to_string()))
}

fn parse_date_format(input: RawParamValue<'_>) -> Result<TypedParam, ParamValidationError> {
    if input.value.is_empty() {
        return Err(invalid_param(
            input.param_name,
            "Date format cannot be empty".to_string(),
        ));
    }

    Ok(TypedParam::DateFormat(input.value.to_string()))
}

fn parse_enum(
    value: &str,
    options: &[String],
    param_name: &str,
) -> Result<TypedParam, ParamValidationError> {
    if !options.iter().any(|option| option == value) {
        return Err(invalid_param(
            param_name,
            format!(
                "Invalid value '{value}'. Expected one of: {}",
                options.join(", ")
            ),
        ));
    }

    Ok(TypedParam::Text(value.to_string()))
}

fn validate_min<T>(value: T, min: Option<T>, param_name: &str) -> Result<(), ParamValidationError>
where
    T: PartialOrd + std::fmt::Display + Copy,
{
    if let Some(minimum) = min {
        if value < minimum {
            return Err(invalid_param(
                param_name,
                format!("Value {value} is below minimum {minimum}"),
            ));
        }
    }

    Ok(())
}

fn validate_max<T>(value: T, max: Option<T>, param_name: &str) -> Result<(), ParamValidationError>
where
    T: PartialOrd + std::fmt::Display + Copy,
{
    if let Some(maximum) = max {
        if value > maximum {
            return Err(invalid_param(
                param_name,
                format!("Value {value} is above maximum {maximum}"),
            ));
        }
    }

    Ok(())
}

fn invalid_param(param_name: &str, message: String) -> ParamValidationError {
    ParamValidationError::InvalidParameter {
        parameter: param_name.to_string(),
        message,
    }
}

/// Apply ParameterValidation constraints to a typed value.
fn validate_constraints(
    value: &TypedParam,
    validation: &Option<ParameterValidation>,
    param_name: &str,
) -> Result<(), ParamValidationError> {
    debug_assert!(!param_name.is_empty(), "validated parameter has a name");
    debug_assert!(
        std::mem::size_of_val(value) > 0,
        "typed parameter value must be represented"
    );

    let validation = match validation {
        Some(v) => v,
        None => return Ok(()),
    };

    match (validation, value) {
        (ParameterValidation::MinLength(min), TypedParam::Text(s)) => {
            if (s.len() as u32) < *min {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: param_name.to_string(),
                    message: format!("Value must be at least {min} characters long"),
                });
            }
        }
        (ParameterValidation::MaxLength(max), TypedParam::Text(s)) => {
            if (s.len() as u32) > *max {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: param_name.to_string(),
                    message: format!("Value must be at most {max} characters long"),
                });
            }
        }
        (ParameterValidation::Pattern(pattern), TypedParam::Text(s)) => {
            let re =
                regex::Regex::new(pattern).map_err(|e| ParamValidationError::InvalidParameter {
                    parameter: param_name.to_string(),
                    message: format!("Invalid validation pattern: {e}"),
                })?;
            if !re.is_match(s) {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: param_name.to_string(),
                    message: format!("Value does not match required pattern: {pattern}"),
                });
            }
        }
        // Custom validation and non-text constraints are no-ops for now
        _ => {}
    }

    Ok(())
}
