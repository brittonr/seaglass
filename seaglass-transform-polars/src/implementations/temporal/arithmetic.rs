//! Functional core: date arithmetic transformations (add, subtract, diff)
//!
//! This module provides transformations for performing arithmetic operations on dates:
//! - AddDays: Add days to a date
//! - SubtractDays: Subtract days from a date
//! - DateDiff: Calculate difference between two dates

use super::common::*;
use crate::registry::*;
use polars::prelude::*;

const AMBIGUOUS_TIME_POLICY_RAISE: &str = "raise";

/// Pure: whether `text` is an ISO 8601 calendar date (`YYYY-MM-DD`), alone or followed by a
/// time after a space or `T`.
///
/// This parses the whole value instead of only its date prefix. A prefix check accepted
/// `2024-01-15 garbage` and left Polars to report `could not find an appropriate format`
/// instead of the DateDiff message that names the column and the value.
fn is_iso_date_text(text: &str) -> bool {
    let date_text = text.get(..10).unwrap_or_default();
    if chrono::NaiveDate::parse_from_str(date_text, "%Y-%m-%d").is_err() {
        return false;
    }
    if text.len() == 10 {
        return true;
    }
    let Some(separator) = text.as_bytes().get(10) else {
        return false;
    };
    if !matches!(separator, b' ' | b'T') {
        return false;
    }
    let Some(time_text) = text.get(11..) else {
        return false;
    };
    let (clock, fraction) = match time_text.split_once('.') {
        Some((clock, fraction)) => (clock, Some(fraction)),
        None => (time_text, None),
    };
    if clock.len() != 8 || chrono::NaiveTime::parse_from_str(clock, "%H:%M:%S").is_err() {
        return false;
    }
    fraction.is_none_or(|fraction| {
        !fraction.is_empty() && fraction.bytes().all(|byte| byte.is_ascii_digit())
    })
}

/// Refuse text that is not an ISO date before Polars infers a date format.
///
/// Inference reads the first value's layout, so an ambiguous `01/02/2024` became 1 February
/// and a month-first column with no day above 12 produced wrong day counts without an error.
/// Date and datetime columns pass through unchanged.
fn require_iso_date_text(column_name: &str, column: Column) -> PolarsResult<Column> {
    if matches!(column.dtype(), DataType::Date | DataType::Datetime(_, _)) {
        return Ok(column);
    }
    if matches!(column.dtype(), DataType::Null) {
        return column.cast(&DataType::String);
    }
    if column.dtype() != &DataType::String {
        return Err(PolarsError::InvalidOperation(
            format!(
                concat!(
                    "DateDiff needs a date, datetime, or ISO 8601 text column, but column ",
                    "'{}' holds {}; convert it first with ParseDate"
                ),
                column_name,
                column.dtype()
            )
            .into(),
        ));
    }
    let name = column.name().clone();
    let values: Vec<Option<String>> = column
        .str()?
        .iter()
        .map(|value| value.map(|text| text.trim().to_string()))
        .collect();
    let trimmed = StringChunked::from_iter_options(name, values.into_iter()).into_column();
    let texts = trimmed.str()?;
    if let Some(text) = texts.iter().flatten().find(|text| !is_iso_date_text(text)) {
        return Err(PolarsError::InvalidOperation(
            format!(
                "DateDiff reads text only as ISO 8601 dates (YYYY-MM-DD, optionally followed by \
                 a time), but column '{column_name}' holds '{text}'; convert the column first \
                 with ParseDate and its format"
            )
            .into(),
        ));
    }
    Ok(trimmed)
}

fn date_diff_operand(column_name: &str) -> Expr {
    let name = column_name.to_string();
    col(column_name)
        .map(
            move |column| require_iso_date_text(&name, column),
            |_, field| Ok(field.clone()),
        )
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
/// Maximum whole-day offset accepted by `AddDays`/`SubtractDays`.
///
/// Polars stores the offset as an `i64` millisecond duration. Values above this bound (and
/// especially `i64::MAX`) overflow the multiplication or produce dates outside the range
/// `polars-arrow` can format, which panicked instead of failing. Ninety million days leaves
/// headroom below Chrono's year 262143 limit for ordinary source dates.
const MAX_DAY_OFFSET: i64 = 90_000_000;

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
                    min: Some(-MAX_DAY_OFFSET),
                    max: Some(MAX_DAY_OFFSET),
                },
                required: true,
                default_value: None,
                description: "Number of days to add (at most 90000000 in absolute value)".to_string(),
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
        if !(-MAX_DAY_OFFSET..=MAX_DAY_OFFSET).contains(&days) {
            return Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
                parameter: "days".to_string(),
                value: days.to_string(),
                reason: format!("must be between -{MAX_DAY_OFFSET} and {MAX_DAY_OFFSET} days"),
            });
        }

        // Add days using duration literal. The operand guard names the column and the fix
        // when it holds text; Polars otherwise reports `+ not allowed on str and
        // duration[ms]`, which names neither.
        Ok(temporal_arithmetic_operand(&args.column, "AddDays")
            + lit(days).cast(DataType::Duration(TimeUnit::Milliseconds)) * lit(24 * 60 * 60 * 1000))
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::reject_unknown_temporal_params(params, &["days"])?;
        if !params.contains_key("days") {
            return Err(ParamValidationError::MissingParameter("days".to_string()));
        }

        if let Some(days) = params.get("days") {
            let parsed = days.parse::<i64>().map_err(|_| {
                ParamValidationError::InvalidParameter {
                    parameter: "days".to_string(),
                    message: "must be a valid integer".to_string(),
                }
            })?;
            if !(-MAX_DAY_OFFSET..=MAX_DAY_OFFSET).contains(&parsed) {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "days".to_string(),
                    message: format!(
                        "must be between -{MAX_DAY_OFFSET} and {MAX_DAY_OFFSET} days"
                    ),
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
                    min: Some(-MAX_DAY_OFFSET),
                    max: Some(MAX_DAY_OFFSET),
                },
                required: true,
                default_value: None,
                description: "Number of days to subtract (at most 90000000 in absolute value)".to_string(),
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
        if !(-MAX_DAY_OFFSET..=MAX_DAY_OFFSET).contains(&days) {
            return Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
                parameter: "days".to_string(),
                value: days.to_string(),
                reason: format!("must be between -{MAX_DAY_OFFSET} and {MAX_DAY_OFFSET} days"),
            });
        }

        // Subtract days using duration literal, with the same temporal-operand guard.
        Ok(temporal_arithmetic_operand(&args.column, "SubtractDays")
            - lit(days).cast(DataType::Duration(TimeUnit::Milliseconds)) * lit(24 * 60 * 60 * 1000))
    }

    fn validate_params(
        &self,
        params: &std::collections::HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::reject_unknown_temporal_params(params, &["days"])?;
        if !params.contains_key("days") {
            return Err(ParamValidationError::MissingParameter("days".to_string()));
        }

        if let Some(days) = params.get("days") {
            let parsed = days.parse::<i64>().map_err(|_| {
                ParamValidationError::InvalidParameter {
                    parameter: "days".to_string(),
                    message: "must be a valid integer".to_string(),
                }
            })?;
            if !(-MAX_DAY_OFFSET..=MAX_DAY_OFFSET).contains(&parsed) {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "days".to_string(),
                    message: format!(
                        "must be between -{MAX_DAY_OFFSET} and {MAX_DAY_OFFSET} days"
                    ),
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
        super::common::reject_unknown_temporal_params(params, &["other_column"])?;
        let Some(other_column) = params.get("other_column") else {
            return Err(ParamValidationError::MissingParameter(
                "other_column".to_string(),
            ));
        };
        if other_column.trim().is_empty() {
            return Err(ParamValidationError::InvalidParameter {
                parameter: "other_column".to_string(),
                message: "must name a column".to_string(),
            });
        }
        if other_column.trim() == "*" {
            return Err(ParamValidationError::InvalidParameter {
                parameter: "other_column".to_string(),
                message: "'*' is the whole-row placeholder, not a column name".to_string(),
            });
        }
        Ok(())
    }
}
