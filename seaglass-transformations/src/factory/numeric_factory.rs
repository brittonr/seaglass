//! Numeric transformation factory
//!
//! Functional core: pure numeric transformation creation from parameters.

use super::TransformationFactoryError;
use crate::factory::validation_helpers::{parse_numeric_param, NumericParam};
use seaglass_types::pipeline::Transformation;

/// Factory for creating numeric transformations
pub struct NumericTransformationFactory;

impl NumericTransformationFactory {
    /// Create a numeric transformation
    pub fn create_transformation(
        transformation_type: &str,
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        match transformation_type {
            // Rounding and mathematical functions (single parameter or no parameters)
            "Round" => Self::create_round_transformation(column, params),
            "Abs" => Ok(Transformation::abs(column)),
            "Floor" => Ok(Transformation::floor(column)),
            "Ceil" => Ok(Transformation::ceil(column)),

            // Arithmetic operations (require value parameter)
            "Add" | "Subtract" | "Multiply" | "Divide" => {
                Self::create_arithmetic_transformation(transformation_type, column, params)
            }

            _ => Err(TransformationFactoryError::UnknownType(
                transformation_type.to_string(),
            )),
        }
    }

    /// Create a round transformation with decimal places parameter
    fn create_round_transformation(
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        let decimals = parse_numeric_param::<u32>(NumericParam {
            parameter_value: params,
            parameter_name: "Decimal places",
        })
        .map_err(|e| TransformationFactoryError::InvalidParameters(e.to_string()))?;
        Ok(Transformation::round(column, decimals))
    }

    /// Create an arithmetic transformation (Add, Subtract, Multiply, Divide)
    fn create_arithmetic_transformation(
        transformation_type: &str,
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        let value = parse_numeric_param::<f64>(NumericParam {
            parameter_value: params,
            parameter_name: transformation_type,
        })
        .map_err(|e| TransformationFactoryError::InvalidParameters(e.to_string()))?;

        match transformation_type {
            "Add" => Ok(Transformation::add(column, value)),
            "Subtract" => Ok(Transformation::subtract(column, value)),
            "Multiply" => Ok(Transformation::multiply(column, value)),
            "Divide" => {
                // Validate that we're not dividing by zero
                if value == 0.0 {
                    return Err(TransformationFactoryError::InvalidParameters(
                        "Cannot divide by zero".to_string(),
                    ));
                }
                Ok(Transformation::divide(column, value))
            }
            _ => Err(TransformationFactoryError::UnknownType(
                transformation_type.to_string(),
            )),
        }
    }

    /// Get list of available numeric transformations
    pub fn get_available_transformations() -> Vec<String> {
        vec![
            "Round".to_string(),
            "Abs".to_string(),
            "Floor".to_string(),
            "Ceil".to_string(),
            "Add".to_string(),
            "Subtract".to_string(),
            "Multiply".to_string(),
            "Divide".to_string(),
        ]
    }

    /// Get transformation description for UI display
    pub fn get_transformation_description(transformation_type: &str) -> Option<String> {
        match transformation_type {
            "Round" => Some("Round numbers to specified decimal places".to_string()),
            "Abs" => Some("Calculate absolute value".to_string()),
            "Floor" => Some("Round down to nearest integer".to_string()),
            "Ceil" => Some("Round up to nearest integer".to_string()),
            "Add" => Some("Add a value to the number".to_string()),
            "Subtract" => Some("Subtract a value from the number".to_string()),
            "Multiply" => Some("Multiply the number by a value".to_string()),
            "Divide" => Some("Divide the number by a value".to_string()),
            _ => None,
        }
    }

    /// Get parameter requirements for a transformation
    pub fn get_parameter_requirements(transformation_type: &str) -> Option<String> {
        match transformation_type {
            "Round" => Some("Number of decimal places (0-10)".to_string()),
            "Add" | "Subtract" | "Multiply" | "Divide" => Some("Numeric value".to_string()),
            "Abs" | "Floor" | "Ceil" => None, // No parameters required
            _ => None,
        }
    }

    /// Validate parameters before creating transformation
    pub fn validate_parameters(
        transformation_type: &str,
        params: &str,
    ) -> Result<(), TransformationFactoryError> {
        match transformation_type {
            "Round" => {
                let decimals = parse_numeric_param::<u32>(NumericParam {
                    parameter_value: params,
                    parameter_name: "Decimal places",
                })
                .map_err(|e| TransformationFactoryError::InvalidParameters(e.to_string()))?;
                if decimals > 10 {
                    return Err(TransformationFactoryError::InvalidParameters(
                        "Decimal places must be between 0 and 10".to_string(),
                    ));
                }
                Ok(())
            }
            "Add" | "Subtract" | "Multiply" => {
                parse_numeric_param::<f64>(NumericParam {
                    parameter_value: params,
                    parameter_name: transformation_type,
                })
                .map_err(|e| TransformationFactoryError::InvalidParameters(e.to_string()))?;
                Ok(())
            }
            "Divide" => {
                let value = parse_numeric_param::<f64>(NumericParam {
                    parameter_value: params,
                    parameter_name: transformation_type,
                })
                .map_err(|e| TransformationFactoryError::InvalidParameters(e.to_string()))?;
                if value == 0.0 {
                    return Err(TransformationFactoryError::InvalidParameters(
                        "Cannot divide by zero".to_string(),
                    ));
                }
                Ok(())
            }
            "Abs" | "Floor" | "Ceil" => {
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
