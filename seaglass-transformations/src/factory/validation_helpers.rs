//! Functional core: common validation helper functions
//! Common validation helper functions to reduce code duplication
//!
//! These functions now use the centralized FieldValidationError type from
//! common_errors.rs for consistency across the codebase.

use seaglass_types::common_errors::FieldValidationError;

/// Named request for parsing a numeric parameter.
pub struct NumericParam<'a> {
    pub parameter_value: &'a str,
    pub parameter_name: &'a str,
}

/// Named request for parsing an integer parameter with inclusive bounds.
pub struct IntegerRangeParam<'a> {
    pub parameter_value: &'a str,
    pub parameter_name: &'a str,
    pub min_value: Option<i64>,
    pub max_value: Option<i64>,
}

/// Named request for parsing a float parameter with inclusive bounds.
pub struct FloatRangeParam<'a> {
    pub parameter_value: &'a str,
    pub parameter_name: &'a str,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
}

/// Named request for non-empty string validation.
pub struct NonEmptyField<'a> {
    pub field_value: &'a str,
    pub field_name: &'a str,
}

/// Parse a string parameter into a numeric type with proper error handling
pub fn parse_numeric_param<T: std::str::FromStr>(
    request: NumericParam<'_>,
) -> Result<T, FieldValidationError> {
    debug_assert!(!request.parameter_name.trim().is_empty());
    debug_assert!(!request.parameter_name.contains('\n'));

    let trimmed = request.parameter_value.trim();

    if trimmed.is_empty() {
        return Err(FieldValidationError::MissingRequiredField(
            request.parameter_name.to_string(),
        ));
    }

    trimmed.parse::<T>().map_err(|_| {
        FieldValidationError::InvalidFormat(format!(
            "{} requires a valid numeric value",
            request.parameter_name
        ))
    })
}

/// Parse a string parameter into an integer with range validation
pub fn parse_integer_param_with_range(
    request: IntegerRangeParam<'_>,
) -> Result<i64, FieldValidationError> {
    debug_assert!(!request.parameter_name.trim().is_empty());
    if let (Some(min_value), Some(max_value)) = (request.min_value, request.max_value) {
        debug_assert!(min_value <= max_value);
    }

    let value = parse_numeric_param::<i64>(NumericParam {
        parameter_value: request.parameter_value,
        parameter_name: request.parameter_name,
    })?;

    if let Some(min_value) = request.min_value {
        if value < min_value {
            return Err(FieldValidationError::OutOfRange(format!(
                "{} must be at least {min_value}",
                request.parameter_name
            )));
        }
    }

    if let Some(max_value) = request.max_value {
        if value > max_value {
            return Err(FieldValidationError::OutOfRange(format!(
                "{} must be at most {max_value}",
                request.parameter_name
            )));
        }
    }

    Ok(value)
}

/// Parse a string parameter into a float with range validation
pub fn parse_float_param_with_range(
    request: FloatRangeParam<'_>,
) -> Result<f64, FieldValidationError> {
    debug_assert!(!request.parameter_name.trim().is_empty());
    if let (Some(min_value), Some(max_value)) = (request.min_value, request.max_value) {
        debug_assert!(min_value <= max_value);
    }

    let value = parse_numeric_param::<f64>(NumericParam {
        parameter_value: request.parameter_value,
        parameter_name: request.parameter_name,
    })?;

    if let Some(min_value) = request.min_value {
        if value < min_value {
            return Err(FieldValidationError::OutOfRange(format!(
                "{} must be at least {min_value}",
                request.parameter_name
            )));
        }
    }

    if let Some(max_value) = request.max_value {
        if value > max_value {
            return Err(FieldValidationError::OutOfRange(format!(
                "{} must be at most {max_value}",
                request.parameter_name
            )));
        }
    }

    Ok(value)
}

/// Validate that a string is not empty
pub fn validate_non_empty(request: NonEmptyField<'_>) -> Result<(), FieldValidationError> {
    debug_assert!(!request.field_name.trim().is_empty());
    debug_assert!(!request.field_name.contains('\n'));

    if request.field_value.trim().is_empty() {
        Err(FieldValidationError::MissingRequiredField(
            request.field_name.to_string(),
        ))
    } else {
        Ok(())
    }
}

/// Parse a comma-separated list of values
pub fn parse_comma_separated_list(input: &str) -> Vec<String> {
    input
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}
