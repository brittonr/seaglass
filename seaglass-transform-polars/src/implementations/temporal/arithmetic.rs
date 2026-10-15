//! Functional core: date arithmetic transformations (add, subtract, diff)
//!
//! This module provides transformations for performing arithmetic operations on dates:
//! - AddDays: Add days to a date
//! - SubtractDays: Subtract days from a date
//! - DateDiff: Calculate difference between two dates

use super::common::*;
use crate::registry::*;

const AMBIGUOUS_TIME_POLICY_RAISE: &str = "raise";

fn date_diff_operand(column_name: &str) -> Expr {
    col(column_name)
        .cast(DataType::String)
        .str()
        .to_datetime(
            Some(TimeUnit::Milliseconds),
            None,
            default_strptime_options(),
            lit(AMBIGUOUS_TIME_POLICY_RAISE),
        )
        .dt()
        .date()
}

/// AddDays transformation - add days to date
pub struct AddDaysTransformation;

impl TransformationDefinition for AddDaysTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "AddDays".to_string(),
            category: TransformationCategory::DateTime,
            description: "Add specified number of days to date column".to_string(),
            parameters: vec![ParameterDef {
                name: "days".to_string(),
                param_type: ParameterType::Integer {
                    min: None,
                    max: None,
                },
                required: true,
                default_value: None,
                description: "Number of days to add".to_string(),
                validation: None,
                ui_hint: UiHint::NumberInput,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "2023-12-25".to_string(),
                params: {
                    let mut map = std::collections::HashMap::new();
                    map.insert("days".to_string(), "7".to_string());
                    map
                },
                output: "2024-01-01".to_string(),
                description: Some("Add 7 days".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        let days = args.params.get("days").ok_or_else(|| {
            seaglass_types::errors::SchemaError::MissingParameter {
                transformation: "AddDays".to_string(),
                parameter: "days".to_string(),
            }
        })?;

        let days = days.parse::<i64>().map_err(|_| {
            seaglass_types::errors::SchemaError::InvalidParameterValue {
                parameter: "days".to_string(),
                value: days.clone(),
                reason: "must be a valid integer".to_string(),
            }
        })?;

        // Add days using duration literal
        Ok(col(&args.column)
            + lit(days).cast(DataType::Duration(TimeUnit::Milliseconds)) * lit(24 * 60 * 60 * 1000))
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        if !params.contains_key("days") {
            return Err(ParamValidationError::MissingParameter("days".to_string()));
        }

        if let Some(days) = params.get("days") {
            if days.parse::<i64>().is_err() {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "days".to_string(),
                    message: "must be a valid integer".to_string(),
                });
            }
        }

        Ok(())
    }
}

/// SubtractDays transformation - subtract days from date
pub struct SubtractDaysTransformation;

impl TransformationDefinition for SubtractDaysTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "SubtractDays".to_string(),
            category: TransformationCategory::DateTime,
            description: "Subtract specified number of days from date column".to_string(),
            parameters: vec![ParameterDef {
                name: "days".to_string(),
                param_type: ParameterType::Integer {
                    min: None,
                    max: None,
                },
                required: true,
                default_value: None,
                description: "Number of days to subtract".to_string(),
                validation: None,
                ui_hint: UiHint::NumberInput,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "2024-01-01".to_string(),
                params: {
                    let mut map = std::collections::HashMap::new();
                    map.insert("days".to_string(), "7".to_string());
                    map
                },
                output: "2023-12-25".to_string(),
                description: Some("Subtract 7 days".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        let days = args.params.get("days").ok_or_else(|| {
            seaglass_types::errors::SchemaError::MissingParameter {
                transformation: "SubtractDays".to_string(),
                parameter: "days".to_string(),
            }
        })?;

        let days = days.parse::<i64>().map_err(|_| {
            seaglass_types::errors::SchemaError::InvalidParameterValue {
                parameter: "days".to_string(),
                value: days.clone(),
                reason: "must be a valid integer".to_string(),
            }
        })?;

        // Subtract days using duration literal
        Ok(col(&args.column)
            - lit(days).cast(DataType::Duration(TimeUnit::Milliseconds)) * lit(24 * 60 * 60 * 1000))
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        if !params.contains_key("days") {
            return Err(ParamValidationError::MissingParameter("days".to_string()));
        }

        if let Some(days) = params.get("days") {
            if days.parse::<i64>().is_err() {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "days".to_string(),
                    message: "must be a valid integer".to_string(),
                });
            }
        }

        Ok(())
    }
}

/// DateDiff transformation - calculate difference between two dates
pub struct DateDiffTransformation;

impl TransformationDefinition for DateDiffTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "DateDiff".to_string(),
            category: TransformationCategory::DateTime,
            description: "Calculate difference between two dates in days".to_string(),
            parameters: vec![ParameterDef {
                name: "other_column".to_string(),
                param_type: ParameterType::Column,
                required: true,
                default_value: None,
                description: "Column containing the other date".to_string(),
                validation: None,
                ui_hint: UiHint::ColumnSelector,
            }],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![Example {
                input: "start: 2023-12-25, end: 2024-01-01".to_string(),
                params: {
                    let mut map = std::collections::HashMap::new();
                    map.insert("other_column".to_string(), "end_date".to_string());
                    map
                },
                output: "9".to_string(),
                description: Some("Days between dates".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::fast_simple(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        let other_column = args.params.get("other_column").ok_or_else(|| {
            seaglass_types::errors::SchemaError::MissingParameter {
                transformation: "DateDiff".to_string(),
                parameter: "other_column".to_string(),
            }
        })?;

        let date1 = date_diff_operand(&args.column);
        let date2 = date_diff_operand(other_column);

        Ok((date2 - date1).dt().total_days(false))
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        if !params.contains_key("other_column") {
            return Err(ParamValidationError::MissingParameter(
                "other_column".to_string(),
            ));
        }
        Ok(())
    }
}
