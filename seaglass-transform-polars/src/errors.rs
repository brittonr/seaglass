//! Functional core: pure error handling helper functions
//!
//! Centralized error handling utilities for transformations
//!
//! This module provides utility functions to eliminate the 200+ lines of
//! duplicated error handling code across transformation implementations.

use crate::registry::ParamValidationError;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

/// Helper functions for common transformation error patterns
pub struct TransformationErrorUtils;

impl TransformationErrorUtils {
    /// Get a required string parameter or return a missing parameter error
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"
        )
    )]
    pub fn get_required_param<'a>(
        params: &'a HashMap<String, String>,
        param_name: &str,
        transformation_name: &str,
    ) -> Result<&'a String, SchemaError> {
        params
            .get(param_name)
            .ok_or_else(|| SchemaError::MissingParameter {
                transformation: transformation_name.to_string(),
                parameter: param_name.to_string(),
            })
    }

    /// Parse a required integer parameter with proper error handling
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"
        )
    )]
    pub fn parse_required_integer(
        params: &HashMap<String, String>,
        param_name: &str,
        transformation_name: &str,
    ) -> Result<i64, SchemaError> {
        let param_value = Self::get_required_param(params, param_name, transformation_name)?;
        param_value
            .parse::<i64>()
            .map_err(|_| SchemaError::InvalidParameterValue {
                parameter: param_name.to_string(),
                value: param_value.clone(),
                reason: "must be a valid integer".to_string(),
            })
    }

    /// Parse a required positive integer parameter (>= 0)
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"
        )
    )]
    pub fn parse_required_positive_integer(
        params: &HashMap<String, String>,
        param_name: &str,
        transformation_name: &str,
    ) -> Result<u32, SchemaError> {
        let value = Self::parse_required_integer(params, param_name, transformation_name)?;
        if value < 0 {
            return Err(SchemaError::InvalidParameterValue {
                parameter: param_name.to_string(),
                value: value.to_string(),
                reason: "must be a positive integer".to_string(),
            });
        }
        match u32::try_from(value) {
            Ok(parsed_value) => Ok(parsed_value),
            Err(_) => Err(SchemaError::InvalidParameterValue {
                parameter: param_name.to_string(),
                value: value.to_string(),
                reason: "must fit in a u32".to_string(),
            }),
        }
    }

    /// Parse a required float parameter with proper error handling
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"
        )
    )]
    pub fn parse_required_float(
        params: &HashMap<String, String>,
        param_name: &str,
        transformation_name: &str,
    ) -> Result<f64, SchemaError> {
        let param_value = Self::get_required_param(params, param_name, transformation_name)?;
        param_value
            .parse::<f64>()
            .map_err(|_| SchemaError::InvalidParameterValue {
                parameter: param_name.to_string(),
                value: param_value.clone(),
                reason: "must be a valid number".to_string(),
            })
    }

    /// Get an optional parameter with default value
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"
        )
    )]
    pub fn get_optional_param_with_default<'a>(
        params: &'a HashMap<String, String>,
        param_name: &str,
        default_value: &'a str,
    ) -> &'a str {
        params
            .get(param_name)
            .map(|s| s.as_str())
            .unwrap_or(default_value)
    }

    /// Parse an optional integer parameter with default value
    pub fn parse_optional_integer_with_default(
        params: &HashMap<String, String>,
        param_name: &str,
        default_value: i64,
    ) -> Result<i64, SchemaError> {
        match params.get(param_name) {
            Some(value) => value
                .parse::<i64>()
                .map_err(|_| SchemaError::InvalidParameterValue {
                    parameter: param_name.to_string(),
                    value: value.clone(),
                    reason: "must be a valid integer".to_string(),
                }),
            None => Ok(default_value),
        }
    }

    /// Parse an optional non-negative integer parameter.
    ///
    /// An absent parameter is `None`. One that is present but not an integer is an error
    /// rather than a request for the default, so a typo cannot silently change what a
    /// transformation does (`validate_params` already refuses it; `execute` is what the
    /// CLI and runner call).
    pub fn parse_optional_nonnegative_integer(
        params: &HashMap<String, String>,
        param_name: &str,
    ) -> Result<Option<u32>, SchemaError> {
        params
            .get(param_name)
            .map(|value| {
                value
                    .parse::<u32>()
                    .map_err(|_| SchemaError::InvalidParameterValue {
                        parameter: param_name.to_string(),
                        value: value.clone(),
                        reason: "must be a non-negative integer".to_string(),
                    })
            })
            .transpose()
    }

    /// Validate that a string parameter is not empty
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambiguous_params,
            reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"
        )
    )]
    pub fn validate_non_empty_string(
        param_value: &str,
        param_name: &str,
    ) -> Result<(), SchemaError> {
        if param_value.trim().is_empty() {
            return Err(SchemaError::InvalidParameterValue {
                parameter: param_name.to_string(),
                value: param_value.to_string(),
                reason: "cannot be empty".to_string(),
            });
        }
        Ok(())
    }

    /// Convert ParamValidationError to SchemaError with context
    pub fn validation_to_schema_error(
        validation_error: ParamValidationError,
        transformation_name: &str,
    ) -> SchemaError {
        match validation_error {
            ParamValidationError::MissingParameter(param) => SchemaError::MissingParameter {
                transformation: transformation_name.to_string(),
                parameter: param,
            },
            ParamValidationError::InvalidParameter { parameter, message } => {
                SchemaError::InvalidParameterValue {
                    parameter,
                    value: "unknown".to_string(),
                    reason: message,
                }
            }
            ParamValidationError::ColumnTypeMismatch { expected, actual } => {
                SchemaError::InvalidParameterValue {
                    parameter: "column".to_string(),
                    value: format!("{actual:?}"),
                    reason: format!("expected {expected:?}, got {actual:?}"),
                }
            }
            ParamValidationError::ValidationFailed(msg) => SchemaError::InvalidParameterValue {
                parameter: "validation".to_string(),
                value: "failed".to_string(),
                reason: msg,
            },
        }
    }
}

/// Macro for generating parameter extraction with error handling
#[macro_export]
macro_rules! extract_required_param {
    ($params:expr, $param_name:literal, $transformation_name:literal) => {
        $crate::error_utils::TransformationErrorUtils::get_required_param(
            $params,
            $param_name,
            $transformation_name,
        )?
    };
}

/// Macro for parsing required integer parameters
#[macro_export]
macro_rules! parse_required_int {
    ($params:expr, $param_name:literal, $transformation_name:literal) => {
        $crate::error_utils::TransformationErrorUtils::parse_required_integer(
            $params,
            $param_name,
            $transformation_name,
        )?
    };
}

/// Macro for parsing required positive integer parameters
#[macro_export]
macro_rules! parse_required_positive_int {
    ($params:expr, $param_name:literal, $transformation_name:literal) => {
        $crate::error_utils::TransformationErrorUtils::parse_required_positive_integer(
            $params,
            $param_name,
            $transformation_name,
        )?
    };
}

/// Macro for parsing required float parameters
#[macro_export]
macro_rules! parse_required_float {
    ($params:expr, $param_name:literal, $transformation_name:literal) => {
        $crate::error_utils::TransformationErrorUtils::parse_required_float(
            $params,
            $param_name,
            $transformation_name,
        )?
    };
}
