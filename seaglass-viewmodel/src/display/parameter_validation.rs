//! Parameter field validation logic.
//!
//! Pure validation functions extracted from UI for reusability.
//! Functional core: no UI dependencies, easily testable.

use seaglass_registry_model::{ParameterDef, ParameterType, ParameterValidation};
use std::fmt::Display;

fn required_field_error(value: &str, required: bool) -> Option<String> {
    if value.is_empty() && required {
        return Some("This field is required".to_string());
    }
    None
}

struct PatternValidationInput<'a> {
    value: &'a str,
    pattern: &'a str,
}

fn pattern_validation_error(input: PatternValidationInput<'_>) -> Option<String> {
    match regex::Regex::new(input.pattern) {
        Ok(regex) => (!regex.is_match(input.value))
            .then(|| format!("Value must match pattern: {}", input.pattern)),
        Err(_) => Some("Invalid validation pattern".to_string()),
    }
}

fn validation_rule_error(
    value: &str,
    value_len: u32,
    validation: Option<&ParameterValidation>,
) -> Option<String> {
    let validation = validation?;

    match validation {
        ParameterValidation::MinLength(min) if value_len < *min => {
            Some(format!("Minimum length is {min} characters"))
        }
        ParameterValidation::MaxLength(max) if value_len > *max => {
            Some(format!("Maximum length is {max} characters"))
        }
        ParameterValidation::Pattern(pattern) => {
            pattern_validation_error(PatternValidationInput { value, pattern })
        }
        ParameterValidation::MinLength(_)
        | ParameterValidation::MaxLength(_)
        | ParameterValidation::Custom(_) => None,
    }
}

fn minimum_bound_error<T: Display + PartialOrd>(value: &T, min: Option<&T>) -> Option<String> {
    min.filter(|minimum| value < *minimum)
        .map(|minimum| format!("Value must be at least {minimum}"))
}

fn maximum_bound_error<T: Display + PartialOrd>(value: &T, max: Option<&T>) -> Option<String> {
    max.filter(|maximum| value > *maximum)
        .map(|maximum| format!("Value must be at most {maximum}"))
}

fn validate_bounded_value<T, E>(
    value: &str,
    min: Option<&T>,
    max: Option<&T>,
    invalid_message: &str,
    parse: impl FnOnce(&str) -> Result<T, E>,
) -> Option<String>
where
    T: Display + PartialOrd,
{
    if value.is_empty() {
        return None;
    }

    let parsed = match parse(value) {
        Ok(parsed) => parsed,
        Err(_) => return Some(invalid_message.to_string()),
    };

    minimum_bound_error(&parsed, min).or_else(|| maximum_bound_error(&parsed, max))
}

fn regex_type_error(value: &str) -> Option<String> {
    if value.is_empty() {
        return None;
    }

    regex::Regex::new(value)
        .err()
        .map(|error| format!("Invalid regex: {error}"))
}

fn type_validation_error(value: &str, param_type: &ParameterType) -> Option<String> {
    match param_type {
        ParameterType::Number { min, max } => validate_bounded_value(
            value,
            min.as_ref(),
            max.as_ref(),
            "Must be a valid number",
            |input| input.parse::<f64>(),
        ),
        ParameterType::Integer { min, max } => validate_bounded_value(
            value,
            min.as_ref(),
            max.as_ref(),
            "Must be a valid integer",
            |input| input.parse::<i64>(),
        ),
        ParameterType::Regex => regex_type_error(value),
        ParameterType::String
        | ParameterType::Boolean
        | ParameterType::Column
        | ParameterType::DateFormat
        | ParameterType::Enum { .. } => None,
    }
}

/// Validate a field value against its parameter definition
pub fn validate_field(value: &str, param: &ParameterDef) -> Option<String> {
    let value_len = match u32::try_from(value.len()) {
        Ok(value_len) => value_len,
        Err(_) => return Some("Value is too long to validate".to_string()),
    };

    if let Some(error) = required_field_error(value, param.required) {
        return Some(error);
    }
    if let Some(error) = validation_rule_error(value, value_len, param.validation.as_ref()) {
        return Some(error);
    }

    type_validation_error(value, &param.param_type)
}
