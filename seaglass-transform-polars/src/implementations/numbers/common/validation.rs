pub fn parse_numeric_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<f64, ParamValidationError> {
    let value_str = params
        .get(param_name)
        .ok_or_else(|| ParamValidationError::MissingParameter(param_name.to_string()))?;

    value_str
        .parse::<f64>()
        .map_err(|_| ParamValidationError::InvalidParameter {
            parameter: param_name.to_string(),
            message: "must be a valid number".to_string(),
        })
}

/// Helper function to parse and validate a positive integer parameter
pub fn parse_positive_integer_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<u32, ParamValidationError> {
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

// ============================================================================
// VALIDATION UTILITIES
// ============================================================================

/// Validate that a parameter exists and is a valid number
pub fn validate_required_numeric_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<(), ParamValidationError> {
    if !params.contains_key(param_name) {
        return Err(ParamValidationError::MissingParameter(
            param_name.to_string(),
        ));
    }

    if let Some(value) = params.get(param_name) {
        if value.parse::<f64>().is_err() {
            return Err(ParamValidationError::InvalidParameter {
                parameter: param_name.to_string(),
                message: "must be a valid number".to_string(),
            });
        }
    }

    Ok(())
}

/// Validate that a parameter exists and is a valid positive integer
pub fn validate_required_positive_integer_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<(), ParamValidationError> {
    if !params.contains_key(param_name) {
        return Err(ParamValidationError::MissingParameter(
            param_name.to_string(),
        ));
    }

    if let Some(value) = params.get(param_name) {
        if value.parse::<u32>().is_err() {
            return Err(ParamValidationError::InvalidParameter {
                parameter: param_name.to_string(),
                message: "must be a positive integer".to_string(),
            });
        }
    }

    Ok(())
}

/// Validate a numeric parameter with zero-check (for division/modulo operations)
pub fn validate_numeric_param_non_zero(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<(), ParamValidationError> {
    debug_assert!(!param_name.trim().is_empty());
    debug_assert!(params.len() <= params.capacity());
    validate_required_numeric_param(params, param_name)?;

    let Some(value) = params.get(param_name) else {
        return Ok(());
    };
    let Ok(parsed_value) = value.parse::<f64>() else {
        return Ok(());
    };
    if parsed_value != 0.0 {
        return Ok(());
    }

    Err(ParamValidationError::InvalidParameter {
        parameter: param_name.to_string(),
        message: format!(
            "cannot {} by zero",
            if param_name == "divisor" {
                "divide"
            } else {
                "calculate modulo with"
            }
        ),
    })
}

// ============================================================================
// EXAMPLE CREATION UTILITIES
// ============================================================================
