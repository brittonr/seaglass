use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;

/// Apply confident inferred types without discarding unconvertible values.
///
/// Selected scalar casts trim surrounding Unicode whitespace, matching inference.
/// Text/mixed columns and existing nulls are preserved.
///
/// Inferred booleans accept `true`/`false`, `yes`/`no` (ASCII case-insensitive),
/// and `1`/`0`.
///
/// # Errors
/// Selected casts reject unconvertible non-null values,
/// including values outside the inference sample.
pub fn apply_detected_types_to_dataframe(
    dataframe: DataFrame,
    config: &crate::csv::config::CsvConfig,
) -> Result<DataFrame, PolarsError> {
    debug_assert!(dataframe.width() > 0, "dataframe should have columns");
    debug_assert!(
        !config.type_confidence_threshold.is_nan(),
        "confidence threshold should be valid"
    );

    let row_count = dataframe.height();
    let sample_rows = config
        .type_inference_rows
        .or(config.schema_inference_rows)
        .unwrap_or(row_count)
        .min(row_count);

    if sample_rows == 0 {
        return Ok(dataframe);
    }

    let mut lazy_frame = dataframe.clone().lazy();
    let mut applied_conversions = 0;

    for column in dataframe.get_column_names() {
        let Ok(series) = dataframe.column(column) else {
            continue;
        };
        if !matches!(series.dtype(), DataType::String) {
            continue;
        }

        let string_series = series.str()?;
        let sample_values = string_series.iter().take(sample_rows).flatten();
        let (detected_type, confidence) = super::inference::analyze_column_type(sample_values);
        if confidence < config.type_confidence_threshold {
            continue;
        }

        let (next_frame, did_apply) =
            apply_detected_cast(lazy_frame, column, string_series, detected_type)?;
        lazy_frame = next_frame;
        if did_apply {
            applied_conversions += 1;
        }
    }

    finalize_casts(dataframe, lazy_frame, applied_conversions)
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "Polars lazy-frame construction is a runtime adapter operation"
    )
)]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "each detected column type requires an explicit cast policy"
    )
)]
fn apply_detected_cast(
    lazy_frame: LazyFrame,
    column: &PlSmallStr,
    string_series: &StringChunked,
    detected_type: super::inference::DetectedColumnType,
) -> PolarsResult<(LazyFrame, bool)> {
    let trimmed_column = || col(column.as_str()).str().strip_chars(lit(Null {}));
    Ok(match detected_type {
        super::inference::DetectedColumnType::Integer => (
            lazy_frame.with_columns([trimmed_column()
                .strict_cast(DataType::Int64)
                .alias(column.as_str())]),
            true,
        ),
        super::inference::DetectedColumnType::Float => (
            lazy_frame.with_columns([trimmed_column()
                .strict_cast(DataType::Float64)
                .alias(column.as_str())]),
            true,
        ),
        super::inference::DetectedColumnType::Boolean => (
            lazy_frame
                .with_columns([lit(parse_boolean_column(string_series)?).alias(column.as_str())]),
            true,
        ),
        super::inference::DetectedColumnType::Date => (
            lazy_frame.with_columns([trimmed_column()
                .str()
                .to_date(crate::delimited::defaults::strptime_options())
                .alias(column.as_str())]),
            true,
        ),
        super::inference::DetectedColumnType::DateTime => (
            lazy_frame.with_columns([trimmed_column()
                .str()
                .to_datetime(
                    Some(TimeUnit::Microseconds),
                    None,
                    crate::delimited::defaults::strptime_options(),
                    lit("raise"),
                )
                .alias(column.as_str())]),
            true,
        ),
        super::inference::DetectedColumnType::Text
        | super::inference::DetectedColumnType::Mixed => (lazy_frame, false),
    })
}

fn parse_boolean_column(values: &StringChunked) -> PolarsResult<Series> {
    let parsed = values
        .iter()
        .map(|value| match value {
            None => Ok(None),
            Some(value) => super::inference::parse_boolean(value.trim())
                .map(Some)
                .ok_or_else(|| {
                    PolarsError::ComputeError(
                        format!(
                            "conversion from `str` to `bool` failed in column '{}' for value {value:?}",
                            values.name()
                        )
                        .into(),
                    )
                }),
        })
        .collect::<PolarsResult<BooleanChunked>>()?;
    Ok(parsed.into_series())
}

fn finalize_casts(
    dataframe: DataFrame,
    lazy_frame: LazyFrame,
    applied_conversions: usize,
) -> Result<DataFrame, PolarsError> {
    if applied_conversions == 0 {
        return Ok(dataframe);
    }

    let result_dataframe = lazy_frame.collect_in_memory()?;
    debug_assert_eq!(
        result_dataframe.width(),
        dataframe.width(),
        "column count should be preserved"
    );
    Ok(result_dataframe)
}
