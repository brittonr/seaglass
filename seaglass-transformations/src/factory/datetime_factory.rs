//! DateTime transformation factory
//!
//! Functional core: pure date/time transformation creation from parameters.

use super::TransformationFactoryError;
use crate::factory::validation_helpers::{validate_non_empty, NonEmptyField};
use seaglass_types::pipeline::Transformation;

/// Factory for creating date and time transformations
pub struct DateTimeTransformationFactory;

impl DateTimeTransformationFactory {
    /// Create a date/time transformation
    pub fn create_transformation(
        transformation_type: &str,
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        match transformation_type {
            // Date parsing and formatting (require parameters)
            "ParseDate" => Self::create_parse_date_transformation(column, params),
            "FormatDate" => Self::create_format_date_transformation(column, params),

            // Date component extraction (no parameters - only implemented ones)
            "ExtractYear" => Ok(Transformation::extract_year(column)),
            "ExtractMonth" => Ok(Transformation::extract_month(column)),
            "ExtractDay" => Ok(Transformation::extract_day(column)),

            _ => Err(TransformationFactoryError::UnknownType(
                transformation_type.to_string(),
            )),
        }
    }

    /// Create a parse date transformation
    fn create_parse_date_transformation(
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        validate_non_empty(NonEmptyField {
            field_value: params,
            field_name: "Date format",
        })
        .map_err(|e| TransformationFactoryError::MissingParameter(e.to_string()))?;
        Ok(Transformation::parse_date(column, params))
    }

    /// Create a format date transformation
    fn create_format_date_transformation(
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        validate_non_empty(NonEmptyField {
            field_value: params,
            field_name: "Output format",
        })
        .map_err(|e| TransformationFactoryError::MissingParameter(e.to_string()))?;
        Ok(Transformation::format_date(column, params))
    }

    /// Get list of available datetime transformations
    pub fn get_available_transformations() -> Vec<String> {
        vec![
            "ParseDate".to_string(),
            "FormatDate".to_string(),
            "ExtractYear".to_string(),
            "ExtractMonth".to_string(),
            "ExtractDay".to_string(),
        ]
    }

    /// Get transformation description for UI display
    pub fn get_transformation_description(transformation_type: &str) -> Option<String> {
        match transformation_type {
            "ParseDate" => Some("Parse text as date using specified format".to_string()),
            "FormatDate" => Some("Format date using specified pattern".to_string()),
            "ExtractYear" => Some("Extract year from date".to_string()),
            "ExtractMonth" => Some("Extract month from date".to_string()),
            "ExtractDay" => Some("Extract day from date".to_string()),
            _ => None,
        }
    }

    /// Get parameter requirements for a transformation
    pub fn get_parameter_requirements(transformation_type: &str) -> Option<String> {
        match transformation_type {
            "ParseDate" => Some("Date format pattern (e.g., %Y-%m-%d)".to_string()),
            "FormatDate" => Some("Output format pattern (e.g., %d/%m/%Y)".to_string()),
            "ExtractYear" | "ExtractMonth" | "ExtractDay" => None, // No parameters required
            _ => None,
        }
    }

    /// Validate parameters before creating transformation
    pub fn validate_parameters(
        transformation_type: &str,
        params: &str,
    ) -> Result<(), TransformationFactoryError> {
        match transformation_type {
            "ParseDate" | "FormatDate" => {
                validate_non_empty(NonEmptyField {
                    field_value: params,
                    field_name: "Date format",
                })
                .map_err(|e| TransformationFactoryError::MissingParameter(e.to_string()))?;
                Ok(())
            }
            "ExtractYear" | "ExtractMonth" | "ExtractDay" => {
                if !params.trim().is_empty() {
                    return Err(TransformationFactoryError::InvalidParameters(format!(
                        "{transformation_type} transformation does not accept parameters"
                    )));
                }
                Ok(())
            }
            _ => Err(TransformationFactoryError::UnknownType(
                transformation_type.to_string(),
            )),
        }
    }
}
