//! Functional core: pure parameter validation logic.
//!
//! Free functions keep each validation capability explicit. The compatibility
//! marker trait remains available without a broad default-method surface.

use crate::registry::ParamValidationError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

mod compatibility;
pub use compatibility::ParameterValidator;

pub fn validate_no_params(params: &HashMap<String, String>) -> Result<(), ParamValidationError> {
    if !params.is_empty() {
        let unexpected_params: Vec<String> = params.keys().cloned().collect();
        return Err(ParamValidationError::ValidationFailed(format!(
            "Unexpected parameters: {}",
            unexpected_params.join(", ")
        )));
    }
    Ok(())
}

pub fn validate_required_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<(), ParamValidationError> {
    if !params.contains_key(param_name) {
        return Err(ParamValidationError::MissingParameter(
            param_name.to_string(),
        ));
    }
    Ok(())
}

pub fn validate_required_numeric_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<f64, ParamValidationError> {
    validate_required_param(params, param_name)?;
    let value_str = params
        .get(param_name)
        .ok_or_else(|| ParamValidationError::MissingParameter(param_name.to_string()))?;
    let value = value_str
        .parse::<f64>()
        .map_err(|_| ParamValidationError::InvalidParameter {
            parameter: param_name.to_string(),
            message: "must be a valid number".to_string(),
        })?;
    if !value.is_finite() {
        return Err(ParamValidationError::InvalidParameter {
            parameter: param_name.to_string(),
            message: "must be finite".to_string(),
        });
    }
    Ok(value)
}

pub fn validate_required_positive_integer_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<u32, ParamValidationError> {
    validate_required_param(params, param_name)?;
    let value_str = params
        .get(param_name)
        .ok_or_else(|| ParamValidationError::MissingParameter(param_name.to_string()))?;
    value_str
        .parse::<u32>()
        .map_err(|_| ParamValidationError::InvalidParameter {
            parameter: param_name.to_string(),
            message: "must be a positive integer".to_string(),
        })
}

pub fn validate_required_integer_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<i64, ParamValidationError> {
    validate_required_param(params, param_name)?;
    let value_str = params
        .get(param_name)
        .ok_or_else(|| ParamValidationError::MissingParameter(param_name.to_string()))?;
    value_str
        .parse::<i64>()
        .map_err(|_| ParamValidationError::InvalidParameter {
            parameter: param_name.to_string(),
            message: "must be a valid integer".to_string(),
        })
}

pub fn validate_optional_numeric_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<Option<f64>, ParamValidationError> {
    params
        .get(param_name)
        .map(|value| {
            let parsed = value.parse::<f64>().map_err(|_| {
                ParamValidationError::InvalidParameter {
                    parameter: param_name.to_string(),
                    message: "must be a valid number".to_string(),
                }
            })?;
            if !parsed.is_finite() {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: param_name.to_string(),
                    message: "must be finite".to_string(),
                });
            }
            Ok(parsed)
        })
        .transpose()
}

pub fn validate_optional_positive_integer_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<Option<u32>, ParamValidationError> {
    params
        .get(param_name)
        .map(|value| {
            value
                .parse::<u32>()
                .map_err(|_| ParamValidationError::InvalidParameter {
                    parameter: param_name.to_string(),
                    message: "must be a positive integer".to_string(),
                })
        })
        .transpose()
}

pub fn validate_optional_integer_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<Option<i64>, ParamValidationError> {
    params
        .get(param_name)
        .map(|value| {
            value
                .parse::<i64>()
                .map_err(|_| ParamValidationError::InvalidParameter {
                    parameter: param_name.to_string(),
                    message: "must be a valid integer".to_string(),
                })
        })
        .transpose()
}

pub fn validate_numeric_param_non_zero(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<f64, ParamValidationError> {
    let value = validate_required_numeric_param(params, param_name)?;
    if value == 0.0 {
        let action = if param_name == "divisor" {
            "divide"
        } else {
            "calculate modulo with"
        };
        return Err(ParamValidationError::InvalidParameter {
            parameter: param_name.to_string(),
            message: format!("cannot {action} by zero"),
        });
    }
    Ok(value)
}

pub fn validate_required_string_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<String, ParamValidationError> {
    validate_required_param(params, param_name)?;
    let value = params
        .get(param_name)
        .ok_or_else(|| ParamValidationError::MissingParameter(param_name.to_string()))?;
    if value.trim().is_empty() {
        return Err(ParamValidationError::InvalidParameter {
            parameter: param_name.to_string(),
            message: "cannot be empty".to_string(),
        });
    }
    Ok(value.clone())
}

pub fn validate_optional_string_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<Option<String>, ParamValidationError> {
    Ok(params.get(param_name).cloned())
}

pub fn validate_required_params(
    params: &HashMap<String, String>,
    param_names: &[&str],
) -> Result<(), ParamValidationError> {
    for param_name in param_names {
        validate_required_param(params, param_name)?;
    }
    Ok(())
}

pub fn validate_enum_param(
    params: &HashMap<String, String>,
    param_name: &str,
    allowed_values: &[&str],
) -> Result<String, ParamValidationError> {
    let value = validate_required_string_param(params, param_name)?;
    if !allowed_values.contains(&value.as_str()) {
        return Err(ParamValidationError::InvalidParameter {
            parameter: param_name.to_string(),
            message: format!("must be one of: {}", allowed_values.join(", ")),
        });
    }
    Ok(value)
}

pub fn validate_regex_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<String, ParamValidationError> {
    let pattern = validate_required_string_param(params, param_name)?;
    if pattern.is_empty() {
        return Err(ParamValidationError::InvalidParameter {
            parameter: param_name.to_string(),
            message: "regex pattern cannot be empty".to_string(),
        });
    }
    let expanded = seaglass_types::regex_utils::expand_pattern(&pattern);
    seaglass_types::regex_cache::compile_regex_pattern(&expanded).map_err(|error| {
        ParamValidationError::InvalidParameter {
            parameter: param_name.to_string(),
            message: format!("invalid regex: {error}"),
        }
    })?;
    Ok(pattern)
}
