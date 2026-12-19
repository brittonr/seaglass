//! Functional core: arithmetic transformations (add, subtract, multiply, divide)
//!
//! This module provides arithmetic operations including addition, subtraction,
//! multiplication, and division transformations.

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn add_expr(column: &str, params: super::common::NumericValueParam) -> Expr {
    col(column).strict_cast(DataType::Float64) + lit(params.value())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn subtract_expr(column: &str, params: super::common::NumericValueParam) -> Expr {
    col(column).strict_cast(DataType::Float64) - lit(params.value())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn multiply_expr(column: &str, params: super::common::NumericValueParam) -> Expr {
    col(column).strict_cast(DataType::Float64) * lit(params.value())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn divide_expr(column: &str, params: super::common::NumericValueParam) -> Expr {
    col(column).strict_cast(DataType::Float64) / lit(params.value())
}

// ============================================================================
// ADD TRANSFORMATION
// ============================================================================

/// Add transformation - adds a value to numbers
pub struct AddTransformation;

impl TransformationDefinition for AddTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Add".to_string(),
            category: TransformationCategory::Numeric,
            description: "Add a value to each number".to_string(),
            parameters: vec![ParameterDef {
                name: super::common::PARAM_VALUE.to_string(),
                param_type: ParameterType::Number {
                    min: None,
                    max: None,
                },
                required: true,
                default_value: None,
                description: "Value to add".to_string(),
                validation: None,
                ui_hint: UiHint::NumberInput,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_numeric_example(
                super::common::NumericExample {
                    input: "10",
                    output: "15",
                    param_name: super::common::PARAM_VALUE,
                    param_value: "5",
                    description: "Add 5 to get 15",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let params = super::common::parse_required_numeric_value_param(
            &args.params,
            super::common::PARAM_VALUE,
        )
        .map_err(|error| error.to_schema_error("Add"))?;

        Ok(add_expr(&args.column, params))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::validate_required_numeric_value_param(params, super::common::PARAM_VALUE)
    }
}

// ============================================================================
// SUBTRACT TRANSFORMATION
// ============================================================================

/// Subtract transformation - subtracts a value from numbers
pub struct SubtractTransformation;

impl TransformationDefinition for SubtractTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Subtract".to_string(),
            category: TransformationCategory::Numeric,
            description: "Subtract a value from each number".to_string(),
            parameters: vec![ParameterDef {
                name: super::common::PARAM_VALUE.to_string(),
                param_type: ParameterType::Number {
                    min: None,
                    max: None,
                },
                required: true,
                default_value: None,
                description: "Value to subtract".to_string(),
                validation: None,
                ui_hint: UiHint::NumberInput,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_numeric_example(
                super::common::NumericExample {
                    input: "10",
                    output: "7",
                    param_name: super::common::PARAM_VALUE,
                    param_value: "3",
                    description: "Subtract 3 to get 7",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let params = super::common::parse_required_numeric_value_param(
            &args.params,
            super::common::PARAM_VALUE,
        )
        .map_err(|error| error.to_schema_error("Subtract"))?;

        Ok(subtract_expr(&args.column, params))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::validate_required_numeric_value_param(params, super::common::PARAM_VALUE)
    }
}

// ============================================================================
// MULTIPLY TRANSFORMATION
// ============================================================================

/// Multiply transformation - multiplies numbers by a value
pub struct MultiplyTransformation;

impl TransformationDefinition for MultiplyTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Multiply".to_string(),
            category: TransformationCategory::Numeric,
            description: "Multiply each number by a value".to_string(),
            parameters: vec![ParameterDef {
                name: super::common::PARAM_VALUE.to_string(),
                param_type: ParameterType::Number {
                    min: None,
                    max: None,
                },
                required: true,
                default_value: None,
                description: "Value to multiply by".to_string(),
                validation: None,
                ui_hint: UiHint::NumberInput,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_numeric_example(
                super::common::NumericExample {
                    input: "5",
                    output: "15",
                    param_name: super::common::PARAM_VALUE,
                    param_value: "3",
                    description: "Multiply by 3 to get 15",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let params = super::common::parse_required_numeric_value_param(
            &args.params,
            super::common::PARAM_VALUE,
        )
        .map_err(|error| error.to_schema_error("Multiply"))?;

        Ok(multiply_expr(&args.column, params))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::validate_required_numeric_value_param(params, super::common::PARAM_VALUE)
    }
}

// ============================================================================
// DIVIDE TRANSFORMATION
// ============================================================================

/// Divide transformation - divides numbers by a value
pub struct DivideTransformation;

impl TransformationDefinition for DivideTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Divide".to_string(),
            category: TransformationCategory::Numeric,
            description: "Divide each number by a value".to_string(),
            parameters: vec![ParameterDef {
                name: super::common::PARAM_VALUE.to_string(),
                param_type: ParameterType::Number {
                    min: None,
                    max: None,
                },
                required: true,
                default_value: None,
                description: "Value to divide by (non-zero)".to_string(),
                validation: None,
                ui_hint: UiHint::NumberInput,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_numeric_example(
                super::common::NumericExample {
                    input: "20",
                    output: "5",
                    param_name: super::common::PARAM_VALUE,
                    param_value: "4",
                    description: "Divide by 4 to get 5",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let params = super::common::parse_non_zero_numeric_value_param(
            &args.params,
            super::common::PARAM_VALUE,
        )
        .map_err(|error| error.to_schema_error("Divide"))?;

        Ok(divide_expr(&args.column, params))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::validate_non_zero_numeric_value_param(params, super::common::PARAM_VALUE)
    }
}
