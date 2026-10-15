// src/utils/transformation_parsing.rs
//! Functional core: transformation parameter validation
//! Pure functions for parsing and validating transformation parameters
//! Extracted from UI components to enable unit testing

use polars::prelude::DataFrame;
use seaglass_dataframe_model::dataframe_helpers;
use std::collections::HashMap;

const EMPTY_PARAM_VALUE: &str = "";

/// Validates that a column exists in the DataFrame schema
pub fn validate_column_exists(
    column_name: &str,
    df: &DataFrame,
) -> Result<(), crate::common_errors::TransformationError> {
    use crate::common_errors::TransformationError;

    dataframe_helpers::validate_column_exists(column_name, df).map_err(|_| {
        TransformationError::ColumnNotFound {
            column: column_name.to_string(),
        }
    })
}

/// Validates transformation parameters based on transformation type
pub fn validate_transformation_params(
    type_name: &str,
    params: &HashMap<String, String>,
) -> Result<(), crate::common_errors::TransformationError> {
    match type_name {
        "Replace" => validate_replace_params(params),
        "Concatenate" => validate_concatenate_params(params),
        "ConditionalReplace" => validate_conditional_replace_params(params),
        "Math" => validate_math_params(params),
        "RegexReplace" => validate_regex_replace_params(params),
        "Split" => validate_split_params(params),
        _ => Ok(()),
    }
}

/// Validates parameters for Replace transformation using new service utilities
fn validate_replace_params(
    params: &HashMap<String, String>,
) -> Result<(), crate::common_errors::TransformationError> {
    use crate::common_errors::TransformationError;
    use crate::parameter_extraction::ParameterExtractionService;

    ParameterExtractionService::require_parameters(params, &["from", "to"])
        .map_err(|e| TransformationError::MissingParameter(e.to_string()))
}

/// Validates parameters for Concatenate transformation
fn validate_concatenate_params(
    params: &HashMap<String, String>,
) -> Result<(), crate::common_errors::TransformationError> {
    use crate::common_errors::TransformationError;

    if !params.contains_key("with_column") {
        return Err(TransformationError::MissingParameter(
            "with_column".to_string(),
        ));
    }

    Ok(())
}

/// Validates parameters for ConditionalReplace transformation
fn validate_conditional_replace_params(
    params: &HashMap<String, String>,
) -> Result<(), crate::common_errors::TransformationError> {
    use crate::common_errors::TransformationError;

    if !params.contains_key("condition") {
        return Err(TransformationError::MissingParameter(
            "condition".to_string(),
        ));
    }
    if !params.contains_key("value") {
        return Err(TransformationError::MissingParameter("value".to_string()));
    }
    Ok(())
}

/// Validates parameters for Math transformation using new service utilities
fn validate_math_params(
    params: &HashMap<String, String>,
) -> Result<(), crate::common_errors::TransformationError> {
    use crate::common_errors::TransformationError;
    use crate::parameter_extraction::{ParameterConstraint, ParameterExtractionService};

    debug_assert!(
        !params.keys().any(|key| key.is_empty()),
        "math parameter keys should not be empty"
    );

    ParameterExtractionService::require_parameters(params, &["operation"])
        .map_err(|e| TransformationError::MissingParameter(e.to_string()))?;

    let valid_operations = [
        "add", "subtract", "multiply", "divide", "power", "sqrt", "log", "mod",
    ];
    let operation_constraint = ParameterConstraint::OneOf {
        key: "operation".to_string(),
        options: valid_operations
            .iter()
            .map(|value| value.to_string())
            .collect(),
    };

    ParameterExtractionService::validate_parameter_constraints(params, &[operation_constraint])
        .map_err(|e| TransformationError::InvalidParameter {
            parameter: "operation".to_string(),
            reason: e.to_string(),
        })?;

    let operation = params
        .get("operation")
        .ok_or_else(|| TransformationError::MissingParameter("operation".to_string()))?;
    let value_required = ["add", "subtract", "multiply", "divide", "power", "mod"];
    if value_required.contains(&operation.as_str()) {
        let _value: f64 = ParameterExtractionService::get_required_number(params, "value")
            .map_err(|e| TransformationError::InvalidParameter {
                parameter: "value".to_string(),
                reason: format!("Math operation '{operation}' requires valid numeric value: {e}"),
            })?;
    }

    Ok(())
}

/// Validates parameters for RegexReplace transformation
fn validate_regex_replace_params(
    params: &HashMap<String, String>,
) -> Result<(), crate::common_errors::TransformationError> {
    use crate::common_errors::TransformationError;

    debug_assert!(
        !params.keys().any(|key| key.is_empty()),
        "regex parameter keys should not be empty"
    );

    if !params.contains_key("pattern") {
        return Err(TransformationError::MissingParameter("pattern".to_string()));
    }
    if !params.contains_key("replacement") {
        return Err(TransformationError::MissingParameter(
            "replacement".to_string(),
        ));
    }

    let pattern = params
        .get("pattern")
        .ok_or_else(|| TransformationError::MissingParameter("pattern".to_string()))?;
    if pattern.is_empty() {
        return Err(TransformationError::RegexError(
            "Regex pattern cannot be empty".to_string(),
        ));
    }
    if let Err(error) = regex::Regex::new(pattern) {
        return Err(TransformationError::RegexError(format!(
            "Invalid regex pattern: {error}"
        )));
    }

    Ok(())
}

/// Validates parameters for Split transformation
fn validate_split_params(
    params: &HashMap<String, String>,
) -> Result<(), crate::common_errors::TransformationError> {
    use crate::common_errors::TransformationError;

    if !params.contains_key("delimiter") {
        return Err(TransformationError::MissingParameter(
            "delimiter".to_string(),
        ));
    }
    Ok(())
}

/// Formats transformation description based on type and parameters
pub fn format_transformation_description(
    type_name: impl AsRef<str>,
    column: impl AsRef<str>,
    params: Option<&HashMap<String, String>>,
) -> String {
    let type_name = type_name.as_ref();
    let column = column.as_ref();

    debug_assert!(!type_name.is_empty(), "type name must not be empty");
    debug_assert!(!column.is_empty(), "column name must not be empty");

    match type_name {
        "Replace" => {
            if let Some(p) = params {
                format!(
                    "Replace '{}' with '{}' in '{}'",
                    p.get("from")
                        .map(String::as_str)
                        .unwrap_or(EMPTY_PARAM_VALUE),
                    p.get("to").map(String::as_str).unwrap_or(EMPTY_PARAM_VALUE),
                    column
                )
            } else {
                format!("Replace on '{column}'")
            }
        }
        "Concatenate" => {
            if let Some(p) = params {
                let with_col = p
                    .get("with_column")
                    .map(String::as_str)
                    .unwrap_or(EMPTY_PARAM_VALUE);
                let separator = p
                    .get("separator")
                    .map(String::as_str)
                    .unwrap_or(EMPTY_PARAM_VALUE);
                if separator.is_empty() {
                    format!("Concatenate '{column}' with '{with_col}'")
                } else {
                    format!(
                        "Concatenate '{column}' with '{with_col}' using separator '{separator}'"
                    )
                }
            } else {
                format!("Concatenate on '{column}'")
            }
        }
        "Math" => {
            if let Some(p) = params {
                let operation = p
                    .get("operation")
                    .map(String::as_str)
                    .unwrap_or(EMPTY_PARAM_VALUE);
                let value = p
                    .get("value")
                    .map(String::as_str)
                    .unwrap_or(EMPTY_PARAM_VALUE);
                match operation {
                    "add" => format!("Add {value} to '{column}'"),
                    "subtract" => format!("Subtract {value} from '{column}'"),
                    "multiply" => format!("Multiply '{column}' by {value}"),
                    "divide" => format!("Divide '{column}' by {value}"),
                    "power" => format!("Raise '{column}' to power {value}"),
                    "sqrt" => format!("Square root of '{column}'"),
                    "log" => format!("Natural logarithm of '{column}'"),
                    "mod" => format!("'{column}' modulo {value}"),
                    _ => format!("{operation} on '{column}'"),
                }
            } else {
                format!("Math on '{column}'")
            }
        }
        _ => format!("{type_name} on '{column}'"),
    }
}

/// Parses transformation parameters from user input using new parameter extraction service
/// Returns validated parameters or error message
pub fn parse_transformation_params(
    type_name: impl AsRef<str>,
    raw_params: impl AsRef<str>,
) -> Result<HashMap<String, String>, crate::common_errors::TransformationError> {
    use crate::common_errors::TransformationError;
    use crate::parameter_extraction::ParameterExtractionService;

    let type_name = type_name.as_ref();
    let raw_params = raw_params.as_ref();

    let params = ParameterExtractionService::parse_key_value_pairs(raw_params, None)
        .map_err(|e| TransformationError::ExpressionError(e.to_string()))?;

    validate_transformation_params(type_name, &params)?;

    Ok(params)
}

#[cfg(test)]
mod tests {
    use super::validate_column_exists;
    use crate::common_errors::TransformationError;
    use polars::df;

    #[test]
    fn legacy_validate_column_exists_delegates_successfully() {
        let dataframe = df!("name" => &["ada", "grace"]).unwrap();

        let result = validate_column_exists("name", &dataframe);

        assert!(result.is_ok());
    }

    #[test]
    fn legacy_validate_column_exists_maps_missing_column_error() {
        let dataframe = df!("name" => &["ada", "grace"]).unwrap();

        let error = validate_column_exists("age", &dataframe).unwrap_err();

        assert!(matches!(
            error,
            TransformationError::ColumnNotFound { column } if column == "age"
        ));
    }
}
