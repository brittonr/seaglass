//! Service for parameter extraction and validation utilities
//!
//! Functional core: pure parameter parsing, validation, and conversion logic.

use std::collections::HashMap;
use thiserror::Error;

const DEFAULT_PARAMETER_SEPARATOR: char = ',';

#[derive(Error, Debug)]
pub enum ParameterExtractionError {
    #[error("Invalid parameter format: {0}")]
    InvalidFormat(String),

    #[error("Missing required parameter: {0}")]
    MissingParameter(String),

    #[error("Invalid parameter value for {parameter}: {message}")]
    InvalidValue { parameter: String, message: String },

    #[error("Type conversion failed for {parameter}: expected {expected}, got {actual}")]
    TypeConversion {
        parameter: String,
        expected: String,
        actual: String,
    },
}

/// Service for parameter extraction and validation
pub struct ParameterExtractionService;

impl ParameterExtractionService {
    /// Parse key-value pairs from parameter string
    /// Supports formats: "key1=value1,key2=value2" or "key1=value1;key2=value2"
    pub fn parse_key_value_pairs(
        params_str: &str,
        separator: Option<char>,
    ) -> Result<HashMap<String, String>, ParameterExtractionError> {
        if params_str.trim().is_empty() {
            return Ok(HashMap::new());
        }

        let separator = separator.unwrap_or(DEFAULT_PARAMETER_SEPARATOR);
        let estimated_pairs = params_str.matches(separator).count().saturating_add(1);
        let mut params = HashMap::with_capacity(estimated_pairs);

        for pair in params_str.split(separator) {
            let parts: Vec<&str> = pair.trim().splitn(2, '=').collect();
            if parts.len() != 2 {
                return Err(ParameterExtractionError::InvalidFormat(format!(
                    "Expected 'key=value' format, got: '{}'",
                    pair.trim()
                )));
            }

            let key = parts[0].trim().to_string();
            let value = parts[1]
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string();

            if key.is_empty() {
                return Err(ParameterExtractionError::InvalidFormat(
                    "Parameter key cannot be empty".to_string(),
                ));
            }

            params.insert(key, value);
        }

        Ok(params)
    }

    /// Extract and validate required parameters
    pub fn require_parameters(
        params: &HashMap<String, String>,
        required_keys: &[&str],
    ) -> Result<(), ParameterExtractionError> {
        for &key in required_keys {
            // Tiger Style: Use match instead of expect() for safer control flow.
            match params.get(key) {
                Some(value) if !value.is_empty() => continue,
                Some(_) | None => {
                    return Err(ParameterExtractionError::MissingParameter(key.to_string()));
                }
            }
        }
        Ok(())
    }

    /// Extract a required string parameter
    pub fn get_required_string(
        params: &HashMap<String, String>,
        key: &str,
    ) -> Result<String, ParameterExtractionError> {
        params
            .get(key)
            .filter(|v| !v.is_empty())
            .cloned()
            .ok_or_else(|| ParameterExtractionError::MissingParameter(key.to_string()))
    }

    /// Extract an optional string parameter with default
    pub fn get_optional_string(
        params: &HashMap<String, String>,
        key: &str,
        default: &str,
    ) -> String {
        params
            .get(key)
            .filter(|v| !v.is_empty())
            .cloned()
            .unwrap_or_else(|| default.to_string())
    }

    /// Extract and validate a numeric parameter
    pub fn get_required_number<T>(
        params: &HashMap<String, String>,
        key: &str,
    ) -> Result<T, ParameterExtractionError>
    where
        T: std::str::FromStr,
        T::Err: std::fmt::Display,
    {
        let value_str = Self::get_required_string(params, key)?;
        value_str
            .parse::<T>()
            .map_err(|e| ParameterExtractionError::InvalidValue {
                parameter: key.to_string(),
                message: format!("Could not parse as number: {e}"),
            })
    }

    /// Extract an optional numeric parameter with default
    pub fn get_optional_number<T>(
        params: &HashMap<String, String>,
        key: &str,
        default: T,
    ) -> Result<T, ParameterExtractionError>
    where
        T: std::str::FromStr + Clone,
        T::Err: std::fmt::Display,
    {
        if let Some(value_str) = params.get(key) {
            if !value_str.is_empty() {
                return value_str.parse::<T>().map_err(|e| {
                    ParameterExtractionError::InvalidValue {
                        parameter: key.to_string(),
                        message: format!("Could not parse as number: {e}"),
                    }
                });
            }
        }
        Ok(default)
    }

    /// Extract and validate a boolean parameter
    pub fn get_required_boolean(
        params: &HashMap<String, String>,
        key: &str,
    ) -> Result<bool, ParameterExtractionError> {
        let value_str = Self::get_required_string(params, key)?;
        Self::parse_boolean(&value_str).ok_or_else(|| ParameterExtractionError::InvalidValue {
            parameter: key.to_string(),
            message: format!("Invalid boolean value: '{value_str}'. Use true/false, yes/no, 1/0"),
        })
    }

    /// Extract an optional boolean parameter with default
    pub fn get_optional_boolean(
        params: &HashMap<String, String>,
        key: &str,
        default: bool,
    ) -> Result<bool, ParameterExtractionError> {
        if let Some(value_str) = params.get(key) {
            if !value_str.is_empty() {
                return Self::parse_boolean(value_str).ok_or_else(|| {
                    ParameterExtractionError::InvalidValue {
                        parameter: key.to_string(),
                        message: format!(
                            "Invalid boolean value: '{value_str}'. Use true/false, yes/no, 1/0"
                        ),
                    }
                });
            }
        }
        Ok(default)
    }

    /// Validate parameter values against constraints
    pub fn validate_parameter_constraints(
        params: &HashMap<String, String>,
        constraints: &[ParameterConstraint],
    ) -> Result<(), ParameterExtractionError> {
        for constraint in constraints {
            constraint.validate(params)?;
        }
        Ok(())
    }

    /// Create a human-readable parameter summary
    pub fn format_parameter_summary(
        params: &HashMap<String, String>,
        format_rules: &[ParameterFormatRule],
    ) -> String {
        let mut summary_parts = Vec::with_capacity(format_rules.len());

        for rule in format_rules {
            if let Some(formatted) = rule.format(params) {
                summary_parts.push(formatted);
            }
        }

        if summary_parts.is_empty() {
            "No parameters".to_string()
        } else {
            summary_parts.join(", ")
        }
    }

    /// Parse commonly used parameter formats
    pub fn parse_range_parameter(
        params: &HashMap<String, String>,
        key: &str,
    ) -> Result<(f64, f64), ParameterExtractionError> {
        let range_str = Self::get_required_string(params, key)?;
        let parts: Vec<&str> = range_str.split("..").collect();

        if parts.len() != 2 {
            return Err(ParameterExtractionError::InvalidValue {
                parameter: key.to_string(),
                message: "Range must be in format 'min..max'".to_string(),
            });
        }

        let min =
            parts[0]
                .trim()
                .parse::<f64>()
                .map_err(|_| ParameterExtractionError::InvalidValue {
                    parameter: key.to_string(),
                    message: "Range minimum must be a number".to_string(),
                })?;

        let max =
            parts[1]
                .trim()
                .parse::<f64>()
                .map_err(|_| ParameterExtractionError::InvalidValue {
                    parameter: key.to_string(),
                    message: "Range maximum must be a number".to_string(),
                })?;

        if min >= max {
            return Err(ParameterExtractionError::InvalidValue {
                parameter: key.to_string(),
                message: "Range minimum must be less than maximum".to_string(),
            });
        }

        Ok((min, max))
    }

    /// Parse list parameter (comma-separated values)
    pub fn parse_list_parameter(
        params: &HashMap<String, String>,
        key: &str,
        item_separator: Option<char>,
    ) -> Result<Vec<String>, ParameterExtractionError> {
        let list_str = Self::get_required_string(params, key)?;
        let separator = item_separator.unwrap_or(DEFAULT_PARAMETER_SEPARATOR);

        Ok(list_str
            .split(separator)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect())
    }

    // Private helper methods

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "case normalization allocates through stable String APIs that are not const on the pinned compiler"
        )
    )]
    fn parse_boolean(value_str: &str) -> Option<bool> {
        match value_str.to_lowercase().as_str() {
            "true" | "yes" | "1" | "on" => Some(true),
            "false" | "no" | "0" | "off" => Some(false),
            _ => None,
        }
    }
}

/// Constraint for parameter validation
pub enum ParameterConstraint {
    /// Value must be within numeric range
    NumericRange { key: String, min: f64, max: f64 },
    /// Value must be one of specified options
    OneOf { key: String, options: Vec<String> },
    /// Value must match regex pattern
    Pattern { key: String, pattern: String },
    /// Custom validation function
    Custom {
        key: String,
        validator: fn(&str) -> bool,
        message: String,
    },
}

impl ParameterConstraint {
    pub fn validate(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParameterExtractionError> {
        match self {
            ParameterConstraint::NumericRange { key, min, max } => {
                if let Some(value_str) = params.get(key) {
                    let value: f64 =
                        value_str
                            .parse()
                            .map_err(|_| ParameterExtractionError::InvalidValue {
                                parameter: key.clone(),
                                message: "Must be a number".to_string(),
                            })?;

                    if value < *min || value > *max {
                        return Err(ParameterExtractionError::InvalidValue {
                            parameter: key.clone(),
                            message: format!("Must be between {min} and {max}"),
                        });
                    }
                }
                Ok(())
            }
            ParameterConstraint::OneOf { key, options } => {
                if let Some(value) = params.get(key) {
                    if !options.contains(value) {
                        return Err(ParameterExtractionError::InvalidValue {
                            parameter: key.clone(),
                            message: format!("Must be one of: {}", options.join(", ")),
                        });
                    }
                }
                Ok(())
            }
            ParameterConstraint::Pattern { key, pattern } => {
                if let Some(value) = params.get(key) {
                    match regex::Regex::new(pattern) {
                        Ok(re) => {
                            if !re.is_match(value) {
                                return Err(ParameterExtractionError::InvalidValue {
                                    parameter: key.clone(),
                                    message: format!("Value does not match pattern: {pattern}"),
                                });
                            }
                        }
                        Err(e) => {
                            return Err(ParameterExtractionError::InvalidValue {
                                parameter: key.clone(),
                                message: format!("Invalid regex pattern: {e}"),
                            });
                        }
                    }
                }
                Ok(())
            }
            ParameterConstraint::Custom {
                key,
                validator,
                message,
            } => {
                if let Some(value) = params.get(key) {
                    if !validator(value) {
                        return Err(ParameterExtractionError::InvalidValue {
                            parameter: key.clone(),
                            message: message.clone(),
                        });
                    }
                }
                Ok(())
            }
        }
    }
}

/// Rule for formatting parameter display
pub enum ParameterFormatRule {
    /// Simple key-value display
    Simple { key: String, label: String },
    /// Conditional display based on presence
    Conditional { key: String, format: String },
    /// Custom formatting function
    Custom {
        keys: Vec<String>,
        formatter: fn(&HashMap<String, String>) -> Option<String>,
    },
}

impl ParameterFormatRule {
    pub fn format(&self, params: &HashMap<String, String>) -> Option<String> {
        match self {
            ParameterFormatRule::Simple { key, label } => {
                params.get(key).map(|value| format!("{label}: {value}"))
            }
            ParameterFormatRule::Conditional { key, format } => {
                params.get(key).map(|value| format.replace("{}", value))
            }
            ParameterFormatRule::Custom { keys: _, formatter } => formatter(params),
        }
    }
}
