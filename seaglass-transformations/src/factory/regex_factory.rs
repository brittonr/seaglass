//! Regex transformation factory
//!
//! Functional core: pure regex transformation creation with secure pattern validation.

use super::TransformationFactoryError;
use crate::factory::validation_helpers::{
    parse_comma_separated_list, parse_numeric_param, validate_non_empty, NonEmptyField,
    NumericParam,
};
use seaglass_types::pipeline::Transformation;
use seaglass_types::regex_utils::compile_user_regex;

/// Factory for creating regex transformations
pub struct RegexTransformationFactory;

impl RegexTransformationFactory {
    /// Create a regex transformation
    pub fn create_transformation(
        transformation_type: &str,
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        match transformation_type {
            "RegexExtract" => Self::create_regex_extract_transformation(column, params),
            "RegexValidate" => Self::create_regex_validate_transformation(column, params),
            "RegexReplace" => Self::create_regex_replace_transformation(column, params),
            _ => Err(TransformationFactoryError::UnknownType(
                transformation_type.to_string(),
            )),
        }
    }

    /// Create a regex extract transformation
    fn create_regex_extract_transformation(
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        let parts = parse_comma_separated_list(params);
        if parts.is_empty() {
            return Err(TransformationFactoryError::InvalidParameters(
                "RegexExtract requires 'pattern' or 'pattern,group' parameters".to_string(),
            ));
        }

        validate_non_empty(NonEmptyField {
            field_value: &parts[0],
            field_name: "Pattern",
        })
        .map_err(|e| TransformationFactoryError::MissingParameter(e.to_string()))?;

        // An omitted group selects the whole match, as the executor does.
        let group_index = if parts.len() > 1 && !parts[1].is_empty() {
            Some(
                parse_numeric_param::<u32>(NumericParam {
                    parameter_value: &parts[1],
                    parameter_name: "Group index",
                })
                .map_err(|e| TransformationFactoryError::InvalidParameters(e.to_string()))?,
            )
        } else {
            None
        };

        Ok(Transformation::regex_extract(
            column,
            &parts[0],
            group_index,
        ))
    }

    /// Create a regex validate transformation
    fn create_regex_validate_transformation(
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        if params.trim().is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "pattern".to_string(),
            ));
        }
        Ok(Transformation::regex_validate(column, params))
    }

    /// Create a regex replace transformation
    fn create_regex_replace_transformation(
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        let parts: Vec<&str> = params.splitn(2, '|').collect();
        if parts.len() != 2 {
            return Err(TransformationFactoryError::InvalidParameters(
                "RegexReplace requires pattern|replacement format".to_string(),
            ));
        }

        let pattern = parts[0].trim();
        let replacement = parts[1].trim();

        if pattern.is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "pattern".to_string(),
            ));
        }

        Ok(Transformation::regex_replace(column, pattern, replacement))
    }

    /// Get list of available regex transformations
    pub fn get_available_transformations() -> Vec<String> {
        vec![
            "RegexExtract".to_string(),
            "RegexValidate".to_string(),
            "RegexReplace".to_string(),
        ]
    }

    /// Get transformation description for UI display
    pub fn get_transformation_description(transformation_type: &str) -> Option<String> {
        match transformation_type {
            "RegexExtract" => {
                Some("Extract text matching a regular expression pattern".to_string())
            }
            "RegexValidate" => {
                Some("Check if text matches a regular expression pattern".to_string())
            }
            "RegexReplace" => Some("Replace text matching a pattern with new text".to_string()),
            _ => None,
        }
    }

    /// Get parameter requirements for a transformation
    pub fn get_parameter_requirements(transformation_type: &str) -> Option<String> {
        match transformation_type {
            "RegexExtract" => Some("Pattern[,group_number] (e.g., '\\d+' or '\\d+,1')".to_string()),
            "RegexValidate" => Some("Regular expression pattern".to_string()),
            "RegexReplace" => Some("Pattern|replacement (e.g., '\\d+|X')".to_string()),
            _ => None,
        }
    }

    /// Validate parameters before creating transformation
    pub fn validate_parameters(
        transformation_type: &str,
        params: &str,
    ) -> Result<(), TransformationFactoryError> {
        match transformation_type {
            "RegexExtract" => {
                let parts = parse_comma_separated_list(params);
                if parts.is_empty() {
                    return Err(TransformationFactoryError::MissingParameter(
                        "pattern".to_string(),
                    ));
                }

                validate_non_empty(NonEmptyField {
                    field_value: &parts[0],
                    field_name: "Pattern",
                })
                .map_err(|e| TransformationFactoryError::MissingParameter(e.to_string()))?;

                // Validate group index if provided
                if parts.len() > 1 && !parts[1].is_empty() {
                    parse_numeric_param::<usize>(NumericParam {
                        parameter_value: &parts[1],
                        parameter_name: "Group index",
                    })
                    .map_err(|e| TransformationFactoryError::InvalidParameters(e.to_string()))?;
                }
                Ok(())
            }
            "RegexValidate" => {
                if params.trim().is_empty() {
                    return Err(TransformationFactoryError::MissingParameter(
                        "pattern".to_string(),
                    ));
                }
                Ok(())
            }
            "RegexReplace" => {
                let parts: Vec<&str> = params.splitn(2, '|').collect();
                if parts.len() != 2 {
                    return Err(TransformationFactoryError::InvalidParameters(
                        "RegexReplace requires pattern|replacement format".to_string(),
                    ));
                }

                if parts[0].trim().is_empty() {
                    return Err(TransformationFactoryError::MissingParameter(
                        "pattern".to_string(),
                    ));
                }
                Ok(())
            }
            _ => Err(TransformationFactoryError::UnknownType(
                transformation_type.to_string(),
            )),
        }
    }

    /// Test if a pattern is a valid regex (for validation)
    ///
    /// Uses secure compilation with size limits to prevent ReDoS attacks
    pub fn validate_regex_pattern(pattern: &str) -> Result<(), TransformationFactoryError> {
        compile_user_regex(pattern).map_err(|e| {
            TransformationFactoryError::InvalidParameters(format!("Invalid regex pattern: {e}"))
        })?;
        Ok(())
    }
}
