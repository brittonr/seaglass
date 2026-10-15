//! Functional core: shared utilities and constants for numeric ops
//!
//! This module provides shared functionality used across all numeric transformation types,
//! including parameter parsing, validation, and example creation utilities.

use crate::registry::{Example, ParamValidationError, SchemaError};
type HashMap<K, V> = std::collections::HashMap<K, V>;

// ============================================================================
// PARAMETER NAME CONSTANTS
// ============================================================================

/// Static parameter name constants to reduce allocations and ensure consistency
pub const PARAM_VALUE: &str = "value";
pub const PARAM_DECIMALS: &str = "decimals";
pub const PARAM_EXPONENT: &str = "exponent";
pub const PARAM_BASE: &str = "base";
pub const PARAM_DIVISOR: &str = "divisor";

const NUMERIC_ZERO: f64 = 0.0;

/// Typed parameter contract for arithmetic transformations that accept one numeric value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumericValueParam {
    value: f64,
}

impl NumericValueParam {
    /// Return the admitted finite numeric value.
    pub fn value(self) -> f64 {
        self.value
    }
}

/// Structured error from the arithmetic numeric-value compatibility adapter.
#[derive(Debug, Clone, PartialEq)]
pub enum NumericValueParamError {
    Missing { parameter: String },
    InvalidNumber { parameter: String, value: String },
    NonFinite { parameter: String, value: String },
    Zero { parameter: String, value: String },
    UnsupportedParameter { parameter: String, value: String },
}

impl NumericValueParamError {
    /// Lower the typed contract error to the existing validation API shape.
    pub fn to_validation_error(&self) -> ParamValidationError {
        match self {
            Self::Missing { parameter } => {
                ParamValidationError::MissingParameter(parameter.clone())
            }
            Self::InvalidNumber { parameter, .. } => ParamValidationError::InvalidParameter {
                parameter: parameter.clone(),
                message: "must be a valid number".to_string(),
            },
            Self::NonFinite { parameter, .. } => ParamValidationError::InvalidParameter {
                parameter: parameter.clone(),
                message: "must be finite".to_string(),
            },
            Self::Zero { parameter, .. } => ParamValidationError::InvalidParameter {
                parameter: parameter.clone(),
                message: "must not be zero".to_string(),
            },
            Self::UnsupportedParameter { parameter, .. } => {
                ParamValidationError::InvalidParameter {
                    parameter: parameter.clone(),
                    message: "unsupported parameter for arithmetic numeric value contract"
                        .to_string(),
                }
            }
        }
    }

    /// Lower the typed contract error to the existing execution API shape.
    pub fn to_schema_error(&self, transformation: &str) -> SchemaError {
        match self {
            Self::Missing { parameter } => SchemaError::MissingParameter {
                transformation: transformation.to_string(),
                parameter: parameter.clone(),
            },
            Self::InvalidNumber { parameter, value } => SchemaError::InvalidParameterValue {
                parameter: parameter.clone(),
                value: value.clone(),
                reason: "must be a valid number".to_string(),
            },
            Self::NonFinite { parameter, value } => SchemaError::InvalidParameterValue {
                parameter: parameter.clone(),
                value: value.clone(),
                reason: "must be finite".to_string(),
            },
            Self::Zero { parameter, value } => SchemaError::InvalidParameterValue {
                parameter: parameter.clone(),
                value: value.clone(),
                reason: "must not be zero".to_string(),
            },
            Self::UnsupportedParameter { parameter, value } => SchemaError::InvalidParameterValue {
                parameter: parameter.clone(),
                value: value.clone(),
                reason: "unsupported parameter for arithmetic numeric value contract".to_string(),
            },
        }
    }
}

// ============================================================================
// PARSING UTILITIES
// ============================================================================

/// Parse the one-value arithmetic parameter contract from the legacy string map.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "fallible parsing preserves structured rejection behavior; assertions would turn invalid input into panics"
    )
)]
pub fn parse_required_numeric_value_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<NumericValueParam, NumericValueParamError> {
    reject_unsupported_numeric_value_keys(params, param_name)?;
    let Some(value_text) = params.get(param_name) else {
        return Err(NumericValueParamError::Missing {
            parameter: param_name.to_string(),
        });
    };
    let value = value_text
        .parse::<f64>()
        .map_err(|_| NumericValueParamError::InvalidNumber {
            parameter: param_name.to_string(),
            value: value_text.clone(),
        })?;
    if !value.is_finite() {
        return Err(NumericValueParamError::NonFinite {
            parameter: param_name.to_string(),
            value: value_text.clone(),
        });
    }
    Ok(NumericValueParam { value })
}

/// Parse the one-value arithmetic contract and reject zero for division-like transforms.
pub fn parse_non_zero_numeric_value_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<NumericValueParam, NumericValueParamError> {
    let value = parse_required_numeric_value_param(params, param_name)?;
    if value.value == NUMERIC_ZERO {
        return Err(NumericValueParamError::Zero {
            parameter: param_name.to_string(),
            value: value.value.to_string(),
        });
    }
    Ok(value)
}

/// Validate the typed arithmetic value contract for compatibility callers.
pub fn validate_required_numeric_value_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<(), ParamValidationError> {
    parse_required_numeric_value_param(params, param_name)
        .map(|_| ())
        .map_err(|error| error.to_validation_error())
}

/// Validate the typed non-zero arithmetic value contract for compatibility callers.
pub fn validate_non_zero_numeric_value_param(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<(), ParamValidationError> {
    parse_non_zero_numeric_value_param(params, param_name)
        .map(|_| ())
        .map_err(|error| error.to_validation_error())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn reject_unsupported_numeric_value_keys(
    params: &HashMap<String, String>,
    param_name: &str,
) -> Result<(), NumericValueParamError> {
    let unsupported = params.keys().filter(|key| key.as_str() != param_name).min();
    let Some(parameter) = unsupported else {
        return Ok(());
    };
    Err(NumericValueParamError::UnsupportedParameter {
        parameter: parameter.clone(),
        value: params.get(parameter).cloned().unwrap_or_default(),
    })
}

// Helper function to parse and validate a numeric parameter from the parameter map
include!("common/validation.rs");
include!("common/examples.rs");

#[cfg(test)]
mod tests;
