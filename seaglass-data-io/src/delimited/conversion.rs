use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;

pub fn apply_detected_types_to_dataframe(
    dataframe: DataFrame,
    config: &crate::csv::config::CsvConfig,
) -> Result<DataFrame, PolarsError> {
    debug_assert!(dataframe.width() > 0, "dataframe should have columns");
    debug_assert!(
        !config.type_confidence_threshold.is_nan(),
        "confidence threshold should be valid"
    );

    let sample_rows = config
        .type_inference_rows
        .or(config.schema_inference_rows)
        .unwrap_or(super::inference::DEFAULT_TYPE_SAMPLE_ROWS)
        .min(dataframe.height());

    if sample_rows == 0 {
        return Ok(dataframe);
    }

    let sample_dataframe = dataframe.head(Some(sample_rows));
    let mut lazy_frame = dataframe.clone().lazy();
    let mut applied_conversions = 0;

    for column in sample_dataframe.get_column_names() {
        let Ok(series) = sample_dataframe.column(column) else {
            continue;
        };
        if !matches!(series.dtype(), DataType::String) {
            continue;
        }

        let sample_values = collect_type_samples(series)?;
        if sample_values.is_empty() {
            continue;
        }

        let (detected_type, confidence) = super::inference::analyze_column_type(&sample_values);
        if confidence < config.type_confidence_threshold {
            continue;
        }

        let (next_frame, did_apply) = apply_detected_cast(lazy_frame, column, detected_type);
        lazy_frame = next_frame;
        if did_apply {
            applied_conversions += 1;
        }
    }

    finalize_casts(dataframe, lazy_frame, applied_conversions)
}

fn collect_type_samples(series: &Column) -> Result<Vec<String>, PolarsError> {
    let string_series = series
        .str()
        .map_err(|e| PolarsError::ComputeError(format!("Failed to get string data: {e}").into()))?;

    Ok(string_series
        .iter()
        .flatten()
        .take(super::inference::TYPE_SAMPLE_STRING_LIMIT)
        .map(str::to_owned)
        .collect())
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
    detected_type: super::inference::DetectedColumnType,
) -> (LazyFrame, bool) {
    match detected_type {
        super::inference::DetectedColumnType::Integer => (
            lazy_frame.with_columns([col(column.as_str())
                .cast(DataType::Int64)
                .alias(column.as_str())]),
            true,
        ),
        super::inference::DetectedColumnType::Float => (
            lazy_frame.with_columns([col(column.as_str())
                .cast(DataType::Float64)
                .alias(column.as_str())]),
            true,
        ),
        super::inference::DetectedColumnType::Boolean => (lazy_frame, false),
        super::inference::DetectedColumnType::Date => (
            lazy_frame.with_columns([col(column.as_str())
                .str()
                .to_date(crate::delimited::defaults::strptime_options())
                .alias(column.as_str())]),
            true,
        ),
        super::inference::DetectedColumnType::DateTime => (
            lazy_frame.with_columns([col(column.as_str())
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
    }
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
