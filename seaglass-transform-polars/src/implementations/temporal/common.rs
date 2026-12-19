//! Functional core: shared utilities for datetime transformations
//!
//! This module provides shared functionality used across all datetime transformation modules.

// Re-export commonly used types for convenience
pub use crate::registry::{
    ComputationalComplexity, Example, ExecutionTimeCategory, MemoryHints, MemoryPressure,
    OutputMode, ParamValidationError, ParameterDef, ParameterType, PerformanceHints,
    RegistryColumnType, TransformationArgs, TransformationCategory, TransformationDefinition,
    TransformationMetadata, UiHint, ValidationRule,
};

// Re-export polars types commonly used in datetime transformations
pub use polars::prelude::{col, lit, DataType, Expr, StrptimeOptions, TimeUnit};

pub fn default_performance_hints() -> PerformanceHints {
    PerformanceHints {
        complexity: ComputationalComplexity::Linear,
        parallel_safe: true,
        cache_friendly: true,
        execution_time: ExecutionTimeCategory::Fast,
        io_bound: false,
    }
}

pub fn default_memory_hints() -> MemoryHints {
    MemoryHints {
        base_overhead_per_row: 8,
        temporary_overhead_factor: 1.0,
        streaming_friendly: true,
        memory_pressure: MemoryPressure::Low,
        cache_intermediate: false,
    }
}

pub fn default_strptime_options() -> StrptimeOptions {
    StrptimeOptions {
        format: None,
        strict: true,
        exact: true,
        cache: true,
    }
}

pub fn strptime_options_with_format(format: &str) -> StrptimeOptions {
    StrptimeOptions {
        format: Some(format.into()),
        ..default_strptime_options()
    }
}

/// Refuse a `format` that is empty or that chrono cannot parse.
///
/// Polars parses `format` with chrono, so `%Q` (not a chrono specifier) made every value fail
/// as `` conversion from `str` to `date` failed ... `` — the error named the data, not the
/// mistyped format. The caller names its transformation because three share this check.
pub fn validate_strftime_format(
    transformation: &str,
    format: &str,
) -> Result<(), seaglass_types::errors::SchemaError> {
    use chrono::format::{Item, StrftimeItems};

    let reason = if format.is_empty() {
        Some("must not be empty".to_string())
    } else {
        StrftimeItems::new(format).find_map(|item| match item {
            Item::Error => Some("not a valid date format: chrono does not understand one of its specifiers".to_string()),
            _ => None,
        })
    };
    match reason {
        Some(reason) => Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
            parameter: "format".to_string(),
            value: format.to_string(),
            reason: format!("{transformation}: {reason}"),
        }),
        None => Ok(()),
    }
}

/// Refuse a column that is not date, datetime, or time before Polars reports the raw
/// `` `year` operation not supported for dtype `str` ``.
///
/// A CSV column of ISO dates loads as text, and the component extractors only accept a
/// temporal dtype, so the fix (parse it first) has to be named in the error.
fn require_temporal_column(
    column_name: &str,
    operation: &str,
    column: polars::prelude::Column,
) -> polars::prelude::PolarsResult<polars::prelude::Column> {
    if matches!(column.dtype(), DataType::Date | DataType::Datetime(..)) {
        return Ok(column);
    }
    if matches!(column.dtype(), DataType::Null) {
        return column.cast(&DataType::Datetime(TimeUnit::Milliseconds, None));
    }
    Err(polars::prelude::PolarsError::InvalidOperation(
        format!(
            "{operation} needs a date or datetime column, but column '{column_name}' holds \
             {:?}; convert it first with ParseDate and its format, or ToDate",
            column.dtype()
        )
        .into(),
    ))
}

/// Refuse a non-text source before Polars reports an internal dtype mismatch.
///
/// `ToDate`, `ToDateTime`, and `ParseDate` parse text. A date/datetime column is
/// usually a redundant conversion, while other dtypes need `ToString` first; name
/// that action instead of reaching Polars' `invalid series dtype: expected String`.
pub fn text_operand(column_name: &str, transformation: &'static str) -> Expr {
    let name = column_name.to_string();
    col(column_name).map(
        move |column| {
            if column.dtype().is_string() {
                return Ok(column);
            }
            if matches!(column.dtype(), DataType::Null) {
                return column.cast(&DataType::String);
            }
            let dtype = column.dtype();
            let already_date = matches!(dtype, DataType::Date);
            let already_datetime = matches!(dtype, DataType::Datetime(_, _));
            let reason = if (transformation == "ToDate" || transformation == "ParseDate")
                && already_date
            {
                format!(
                    "{transformation} needs a text column, but column '{name}' already holds a \
                     date; remove the {transformation} step"
                )
            } else if transformation == "ToDateTime" && already_datetime {
                format!(
                    "ToDateTime needs a text column, but column '{name}' already holds a \
                     datetime; remove the ToDateTime step"
                )
            } else if (transformation == "ToDate" || transformation == "ParseDate")
                && already_datetime
            {
                format!(
                    "{transformation} needs a text column, but column '{name}' holds a datetime; \
                     use FormatDate to render it as text if you need a date"
                )
            } else if transformation == "ToDateTime" && already_date {
                format!(
                    "ToDateTime needs a text column, but column '{name}' holds a date; use \
                     FormatDate to render it as text before ToDateTime"
                )
            } else {
                format!(
                    "{transformation} needs a text column, but column '{name}' holds {dtype}; \
                     convert it first with ToString"
                )
            };
            Err(polars::prelude::PolarsError::InvalidOperation(reason.into()))
        },
        |_, field| {
            Ok(polars::prelude::Field::new(
                field.name().clone(),
                DataType::String,
            ))
        },
    )
}

/// `column_name` checked as a temporal column, for a component extraction.
pub fn temporal_operand(column_name: &str, operation: &str) -> Expr {
    let name = column_name.to_string();
    let operation = operation.to_string();
    col(column_name).map(
        move |column| require_temporal_column(&name, &operation, column),
        |_, field| {
            let dtype = if matches!(field.dtype(), DataType::Null) {
                DataType::Datetime(TimeUnit::Milliseconds, None)
            } else {
                field.dtype().clone()
            };
            Ok(polars::prelude::Field::new(field.name().clone(), dtype))
        },
    )
}

fn require_datetime_column(
    column_name: &str,
    operation: &str,
    column: polars::prelude::Column,
) -> polars::prelude::PolarsResult<polars::prelude::Column> {
    if matches!(column.dtype(), DataType::Datetime(..)) {
        return Ok(column);
    }
    if matches!(column.dtype(), DataType::Null) {
        return column.cast(&DataType::Datetime(TimeUnit::Milliseconds, None));
    }
    let hint = if matches!(column.dtype(), DataType::Date) {
        "a date has no time of day; use ExtractDay, ExtractMonth, or ExtractYear"
    } else {
        "convert it first with ParseDate and its format, or ToDateTime"
    };
    Err(polars::prelude::PolarsError::InvalidOperation(
        format!(
            "{operation} needs a datetime column, but column '{column_name}' holds {:?}; {hint}",
            column.dtype()
        )
        .into(),
    ))
}

/// `column_name` checked as a datetime column, for hour/minute extraction.
pub fn datetime_operand(column_name: &str, operation: &str) -> Expr {
    let name = column_name.to_string();
    let operation = operation.to_string();
    col(column_name).map(
        move |column| require_datetime_column(&name, &operation, column),
        |_, field| {
            let dtype = if matches!(field.dtype(), DataType::Null) {
                DataType::Datetime(TimeUnit::Milliseconds, None)
            } else {
                field.dtype().clone()
            };
            Ok(polars::prelude::Field::new(field.name().clone(), dtype))
        },
    )
}

/// `column_name` checked as a temporal column before date arithmetic.
///
/// The mapper declares a datetime output so Polars accepts `operand + duration` while
/// planning; the check itself still runs first on the real column, so text reports the
/// ParseDate hint instead of `` `+` not allowed on str and duration[ms] ``.
pub fn temporal_arithmetic_operand(column_name: &str, operation: &str) -> Expr {
    let name = column_name.to_string();
    let operation = operation.to_string();
    col(column_name).map(
        move |column| require_temporal_column(&name, &operation, column),
        |_, field| {
            Ok(polars::prelude::Field::new(
                field.name().clone(),
                DataType::Datetime(TimeUnit::Milliseconds, None),
            ))
        },
    )
}

/// Helper function to validate integer parameters
pub fn validate_integer_param(
    params: &std::collections::HashMap<String, String>,
    param_name: &str,
    required: bool,
) -> Result<(), ParamValidationError> {
    if required && !params.contains_key(param_name) {
        return Err(ParamValidationError::MissingParameter(
            param_name.to_string(),
        ));
    }

    if let Some(value) = params.get(param_name) {
        if value.parse::<i32>().is_err() {
            return Err(ParamValidationError::InvalidParameter {
                parameter: param_name.to_string(),
                message: "must be a valid integer".to_string(),
            });
        }
    }

    Ok(())
}

/// Helper function to validate enum parameters
pub fn validate_enum_param(
    params: &std::collections::HashMap<String, String>,
    param_name: &str,
    valid_options: &[&str],
    required: bool,
) -> Result<(), ParamValidationError> {
    if required && !params.contains_key(param_name) {
        return Err(ParamValidationError::MissingParameter(
            param_name.to_string(),
        ));
    }

    if let Some(value) = params.get(param_name) {
        if !valid_options.contains(&value.as_str()) {
            return Err(ParamValidationError::InvalidParameter {
                parameter: param_name.to_string(),
                message: format!("must be one of: {}", valid_options.join(", ")),
            });
        }
    }

    Ok(())
}

/// Reject parameter keys a temporal transformation does not declare.
pub fn reject_unknown_temporal_params(
    params: &std::collections::HashMap<String, String>,
    allowed: &[&str],
) -> Result<(), seaglass_types::errors::ParamValidationError> {
    if let Some(key) = params
        .keys()
        .find(|key| !allowed.contains(&key.as_str()))
    {
        return Err(seaglass_types::errors::ParamValidationError::InvalidParameter {
            parameter: key.clone(),
            message: "unknown parameter".to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_strftime_format;

    #[test]
    fn a_parseable_format_passes() {
        for format in ["%Y-%m-%d", "%Y-%m-%d %H:%M:%S", "%d/%m/%Y", "%%", "2026"] {
            assert!(
                validate_strftime_format("ToDate", format).is_ok(),
                "{format} should parse"
            );
        }
    }

    #[test]
    fn an_unknown_specifier_names_the_format_not_the_data() {
        // `%Q` made every value fail as a str-to-date conversion error.
        let error = validate_strftime_format("ToDate", "%Q")
            .expect_err("an unknown specifier must be refused");

        let message = error.to_string();
        assert!(message.contains("'%Q'"), "{message}");
        assert!(message.contains("ToDate"), "{message}");
        assert!(message.contains("format"), "{message}");
    }

    #[test]
    fn an_empty_format_is_refused() {
        let error = validate_strftime_format("ParseDate", "")
            .expect_err("an empty format must be refused");

        assert!(error.to_string().contains("must not be empty"), "{error}");
    }
}
