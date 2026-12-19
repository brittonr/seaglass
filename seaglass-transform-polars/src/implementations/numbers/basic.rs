//! Functional core: basic numeric transformations (round, abs, floor, ceil)
//!
//! This module provides fundamental numeric operations including rounding,
//! absolute value, floor, and ceiling transformations.

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

/// Largest `Round.decimals`: matches the metadata constraint and the documented 0 through 10
/// range, past which f64 rounding adds representation noise.
const MAX_DECIMALS: u32 = 10;

// ============================================================================
// ROUND TRANSFORMATION
// ============================================================================

/// Round transformation - rounds numbers to specified decimal places
pub struct RoundTransformation;

impl TransformationDefinition for RoundTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Round".to_string(),
            category: TransformationCategory::Numeric,
            description: "Round numbers to specified decimal places".to_string(),
            parameters: vec![ParameterDef {
                name: super::common::PARAM_DECIMALS.to_string(),
                param_type: ParameterType::Integer {
                    min: Some(0),
                    max: Some(10),
                },
                required: true,
                default_value: None,
                description: "Number of decimal places".to_string(),
                validation: None,
                ui_hint: UiHint::NumberInput,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_numeric_example(
                super::common::NumericExample {
                    input: "3.14159",
                    output: "3.14",
                    param_name: super::common::PARAM_DECIMALS,
                    param_value: "2",
                    description: "Round to 2 decimal places",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let decimals = crate::errors::TransformationErrorUtils::parse_required_positive_integer(
            &args.params,
            super::common::PARAM_DECIMALS,
            "Round",
        )?;

        // Validate bounds to prevent overflow/infinity from large exponents.
        if decimals > MAX_DECIMALS {
            return Err(SchemaError::InvalidParameterValue {
                parameter: super::common::PARAM_DECIMALS.to_string(),
                value: decimals.to_string(),
                reason: format!("must be an integer from 0 through {MAX_DECIMALS}"),
            });
        }
        debug_assert!(
            decimals <= MAX_DECIMALS,
            "decimals bounds should be validated"
        );

        Ok(col(&args.column).strict_cast(DataType::Float64).map(
            move |s| {
                let chunked_array = s.f64()?;
                let factor = 10_f64.powi(decimals as i32);
                let result = chunked_array.apply_values(move |x| (x * factor).round() / factor);
                Ok(result.into_column())
            },
            |_, _| Ok(Field::new("".into(), DataType::Float64)),
        ))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        if let Some(key) = params
            .keys()
            .find(|key| key.as_str() != super::common::PARAM_DECIMALS)
        {
            return Err(ParamValidationError::InvalidParameter {
                parameter: key.clone(),
                message: "unknown parameter".to_string(),
            });
        }
        let decimals = crate::parameters::validate_required_positive_integer_param(
            params,
            super::common::PARAM_DECIMALS,
        )?;
        if decimals > MAX_DECIMALS {
            return Err(ParamValidationError::InvalidParameter {
                parameter: super::common::PARAM_DECIMALS.to_string(),
                message: format!("must be an integer from 0 through {MAX_DECIMALS}"),
            });
        }
        Ok(())
    }
}

// ============================================================================
// ABSOLUTE VALUE TRANSFORMATION
// ============================================================================

/// Abs transformation - absolute value
pub struct AbsTransformation;

impl TransformationDefinition for AbsTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Abs".to_string(),
            category: TransformationCategory::Numeric,
            description: "Calculate absolute value of numbers".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_simple_numeric_example(
                super::common::SimpleNumericExample {
                    input: "-5.5",
                    output: "5.5",
                    description: "Convert negative to positive",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        // Absolute value using conditional logic
        Ok(when(col(&args.column).lt(0))
            .then(-col(&args.column))
            .otherwise(col(&args.column)))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

// ============================================================================
// FLOOR TRANSFORMATION
// ============================================================================

/// Floor transformation - rounds down to nearest integer
pub struct FloorTransformation;

impl TransformationDefinition for FloorTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Floor".to_string(),
            category: TransformationCategory::Numeric,
            description: "Round down to nearest integer".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_simple_numeric_example(
                super::common::SimpleNumericExample {
                    input: "3.7",
                    output: "3",
                    description: "Round down to 3",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        // Floor using map with closure
        Ok(col(&args.column).map(
            |s| Ok(s.f64()?.apply_values(f64::floor).into_column()),
            |_, _| Ok(Field::new("".into(), DataType::Float64)),
        ))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

// ============================================================================
// CEIL TRANSFORMATION
// ============================================================================

/// Ceil transformation - rounds up to nearest integer
pub struct CeilTransformation;

impl TransformationDefinition for CeilTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Ceil".to_string(),
            category: TransformationCategory::Numeric,
            description: "Round up to nearest integer".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_simple_numeric_example(
                super::common::SimpleNumericExample {
                    input: "3.2",
                    output: "4",
                    description: "Round up to 4",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        // Ceiling using map with closure
        Ok(col(&args.column).map(
            |s| Ok(s.f64()?.apply_values(f64::ceil).into_column()),
            |_, _| Ok(Field::new("".into(), DataType::Float64)),
        ))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_decimals(value: &str) -> HashMap<String, String> {
        let name = super::super::common::PARAM_DECIMALS;
        HashMap::from([(name.to_string(), value.to_string())])
    }

    #[test]
    fn round_validate_params_refuses_unparseable_decimals() {
        for value in ["two", "-1", "2.5", ""] {
            let error = RoundTransformation
                .validate_params(&round_decimals(value))
                .expect_err("a decimals value that does not parse must not read as absent");
            assert!(error.to_string().contains("decimals"), "{value:?}: {error}");
        }
    }

    #[test]
    fn round_validate_params_accepts_the_documented_range() {
        for value in ["0", "10"] {
            let outcome = RoundTransformation.validate_params(&round_decimals(value));
            assert!(outcome.is_ok(), "{value}: {outcome:?}");
        }
        let outcome = RoundTransformation.validate_params(&round_decimals("11"));
        assert!(outcome.is_err(), "{outcome:?}");
    }
}
