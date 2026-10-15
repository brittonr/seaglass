#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        tigerstyle::assertion_density,
        tigerstyle::excessive_file_length,
        tigerstyle::non_trait_imports,
        tigerstyle::path_segment_repetition,
        reason = "this bounded Polars adapter preserves profile diagnostics while delegating deterministic profile policy to the display owner"
    )
)]

//! Polars-owned adapter for column profile display facts.
//!
//! Functional core: convert DataFrame columns into backend-neutral display facts.
//! Imperative shells can decide whether to render errors or an empty profile state.

use polars::prelude::{AnyValue, Column, DataFrame, DataType, Series, SortOptions};
use seaglass_display_model::column_profile_logic::{
    compute_column_profiles, ColumnProfile, ColumnProfileError, ColumnProfileFacts,
};
use std::collections::HashMap;
use thiserror::Error;

const TOP_VALUE_UNIQUE_LIMIT: u64 = 100_000;
const ZERO_FRACTION: f64 = 0.0;
const MAX_INTEGER_WITHOUT_DECIMALS: f64 = i64::MAX as f64;
const INTEGER_DECIMAL_PLACES: usize = 0;
const FRACTIONAL_DECIMAL_PLACES: usize = 2;
const COUNT_ROW: &str = "row_count";
const COUNT_NULL: &str = "null_count";
const COUNT_UNIQUE: &str = "unique_count";
const DATAFRAME_SCOPE: &str = "dataframe";

#[derive(Debug, Error, Clone, PartialEq)]
pub enum DataFrameProfileError {
    #[error("failed to adapt runtime table for display: {message}")]
    TableAdapter { message: String },
    #[error("failed to compute unique count for column {column_name}: {message}")]
    UniqueCount {
        column_name: String,
        message: String,
    },
    #[error("failed to read row {row_index} for column {column_name}: {message}")]
    ValueRead {
        column_name: String,
        row_index: u64,
        message: String,
    },
    #[error("{count_name} {value} exceeds supported profile range for {scope}")]
    CountOutOfRange {
        scope: String,
        count_name: &'static str,
        value: usize,
    },
    #[error("invalid display profile facts: {0}")]
    InvalidFacts(#[from] ColumnProfileError),
}

/// Convert a backend-neutral runtime table into display column profiles.
pub fn column_profiles_from_runtime_table(
    table: &seaglass_runtime::RuntimeTable,
) -> Result<Vec<ColumnProfile>, DataFrameProfileError> {
    let dataframe = seaglass_runtime::adapter_owner::runtime_table_to_dataframe(table.clone())
        .map_err(|error| DataFrameProfileError::TableAdapter {
            message: error.to_string(),
        })?;
    column_profiles_from_dataframe(&dataframe)
}

/// Convert a Polars DataFrame into display column profiles.
pub fn column_profiles_from_dataframe(
    df: &DataFrame,
) -> Result<Vec<ColumnProfile>, DataFrameProfileError> {
    let row_count = usize_to_u64(df.height(), DATAFRAME_SCOPE, COUNT_ROW)?;
    let mut facts = Vec::with_capacity(df.width());

    for column in df.columns() {
        facts.push(profile_column_facts(column, row_count)?);
    }

    compute_column_profiles(&facts).map_err(DataFrameProfileError::from)
}

fn profile_column_facts(
    column: &Column,
    row_count: u64,
) -> Result<ColumnProfileFacts, DataFrameProfileError> {
    let series = column.as_materialized_series();
    let column_name = series.name().to_string();
    let dtype = series.dtype().to_string();
    let null_count = usize_to_u64(series.null_count(), &column_name, COUNT_NULL)?;
    let unique_count = unique_count(series, &column_name)?;
    let (min, max) = compute_min_max(series);
    let mean = compute_mean(series);
    let (top_value, top_freq) = compute_top_value(series, &column_name, unique_count)?;

    Ok(ColumnProfileFacts {
        column_name,
        dtype,
        row_count,
        null_count,
        unique_count,
        min,
        max,
        mean,
        top_value,
        top_freq,
    })
}

fn unique_count(series: &Series, column_name: &str) -> Result<u64, DataFrameProfileError> {
    let unique = series
        .n_unique()
        .map_err(|error| DataFrameProfileError::UniqueCount {
            column_name: column_name.to_string(),
            message: error.to_string(),
        })?;
    usize_to_u64(unique, column_name, COUNT_UNIQUE)
}

fn usize_to_u64(
    value: usize,
    scope: &str,
    count_name: &'static str,
) -> Result<u64, DataFrameProfileError> {
    u64::try_from(value).map_err(|_| DataFrameProfileError::CountOutOfRange {
        scope: scope.to_string(),
        count_name,
        value,
    })
}

/// Compute min and max as display strings for numeric and temporal types.
fn compute_min_max(series: &Series) -> (Option<String>, Option<String>) {
    debug_assert!(series.null_count() <= series.len());
    if series.is_empty() || series.null_count() == series.len() {
        return (None, None);
    }

    let dtype = series.dtype();

    if matches!(dtype, DataType::Int128 | DataType::UInt128) {
        let min = series_extreme_str(series, true);
        let max = series_extreme_str(series, false);
        return (min, max);
    }

    if dtype.is_numeric() {
        let min = numeric_min_str(series);
        let max = numeric_max_str(series);
        return (min, max);
    }

    match dtype {
        DataType::Date | DataType::Datetime(_, _) | DataType::Time | DataType::Duration(_) => {
            let min = series_extreme_str(series, true);
            let max = series_extreme_str(series, false);
            (min, max)
        }
        DataType::String => {
            let min = string_extreme(series, true);
            let max = string_extreme(series, false);
            (min, max)
        }
        _ => (None, None),
    }
}

/// Get the min or max of a numeric series as a formatted string.
fn numeric_min_str(series: &Series) -> Option<String> {
    if let Ok(casted) = series.cast(&DataType::Float64) {
        if let Ok(ca) = casted.f64() {
            let val = ca.iter().flatten().fold(f64::INFINITY, f64::min);
            if val.is_finite() {
                return Some(format_numeric(val));
            }
        }
    }
    None
}

fn numeric_max_str(series: &Series) -> Option<String> {
    if let Ok(casted) = series.cast(&DataType::Float64) {
        if let Ok(ca) = casted.f64() {
            let val = ca.iter().flatten().fold(f64::NEG_INFINITY, f64::max);
            if val.is_finite() {
                return Some(format_numeric(val));
            }
        }
    }
    None
}

/// Format a numeric value, dropping trailing ".0" for integers.
fn format_numeric(val: f64) -> String {
    if val.fract() == ZERO_FRACTION && val.abs() < MAX_INTEGER_WITHOUT_DECIMALS {
        format!("{val:.precision$}", precision = INTEGER_DECIMAL_PLACES)
    } else {
        format!("{val:.precision$}", precision = FRACTIONAL_DECIMAL_PLACES)
    }
}

/// Get exact min/max text for sortable columns without numeric narrowing.
fn series_extreme_str(series: &Series, is_min: bool) -> Option<String> {
    debug_assert!(!series.is_empty());
    debug_assert!(series.null_count() < series.len());

    let ascending_options = SortOptions {
        descending: false,
        nulls_last: true,
        multithreaded: true,
        maintain_order: false,
        limit: None,
    };
    let descending_options = SortOptions {
        descending: true,
        nulls_last: true,
        multithreaded: true,
        maintain_order: false,
        limit: None,
    };
    let sorted = if is_min {
        series.sort(ascending_options).ok()?
    } else {
        series.sort(descending_options).ok()?
    };

    for index in 0..sorted.len() {
        let val = sorted.get(index).ok()?;
        if val != AnyValue::Null {
            let value = any_value_display_key(&val);
            return Some(value);
        }
    }
    None
}

/// Get lexicographic min/max for string columns.
fn string_extreme(series: &Series, is_min: bool) -> Option<String> {
    debug_assert!(!series.is_empty());
    debug_assert!(series.null_count() < series.len());

    let ca = series.str().ok()?;
    let mut result: Option<&str> = None;

    for val in ca.iter().flatten() {
        result = Some(match result {
            None => val,
            Some(current) => {
                if is_min {
                    if val < current {
                        val
                    } else {
                        current
                    }
                } else if val > current {
                    val
                } else {
                    current
                }
            }
        });
    }

    result.map(String::from)
}

/// Compute mean for numeric columns. Returns None for non-numeric types.
fn compute_mean(series: &Series) -> Option<f64> {
    if !series.dtype().is_numeric() || series.is_empty() {
        return None;
    }
    series.mean()
}

/// Find the most frequent value and its count.
///
/// Skips computation if unique_count exceeds TOP_VALUE_UNIQUE_LIMIT
/// to avoid slow scans on high-cardinality columns.
fn compute_top_value(
    series: &Series,
    column_name: &str,
    unique_count: u64,
) -> Result<(Option<String>, u64), DataFrameProfileError> {
    debug_assert!(series.null_count() <= series.len());
    if !series.is_empty() {
        debug_assert!(unique_count > 0);
    }

    if series.is_empty() || unique_count > TOP_VALUE_UNIQUE_LIMIT {
        return Ok((None, 0));
    }

    let mut counter = FrequencyCounter::default();
    for index in 0..series.len() {
        let row_index = usize_to_u64(index, column_name, COUNT_ROW)?;
        let value = series
            .get(index)
            .map_err(|error| DataFrameProfileError::ValueRead {
                column_name: column_name.to_string(),
                row_index,
                message: error.to_string(),
            })?;
        if value == AnyValue::Null {
            continue;
        }
        counter.observe(any_value_display_key(&value));
    }

    Ok(counter.finish())
}

fn any_value_display_key(value: &AnyValue<'_>) -> String {
    format!("{value}").trim_matches('"').to_string()
}

#[derive(Default)]
struct FrequencyCounter {
    counts: HashMap<String, u64>,
    top_value: Option<String>,
    top_freq: u64,
}

impl FrequencyCounter {
    fn observe(&mut self, value: String) {
        let count = self.counts.entry(value.clone()).or_insert(0);
        *count = count.saturating_add(1);
        if *count > self.top_freq {
            self.top_freq = *count;
            self.top_value = Some(value);
        }
    }

    fn finish(self) -> (Option<String>, u64) {
        (self.top_value, self.top_freq)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use polars::prelude::*;

    const NUMERIC_COLUMN: &str = "age";
    const STRING_COLUMN: &str = "city";
    const BOOLEAN_COLUMN: &str = "active";
    const INTEGER_DTYPE: &str = "i64";
    const STRING_DTYPE: &str = "str";
    const NUMERIC_ROW_COUNT: u32 = 5;
    const NUMERIC_NULL_COUNT: u32 = 1;
    const NUMERIC_UNIQUE_COUNT: u32 = 4;
    const NUMERIC_MIN: &str = "25";
    const NUMERIC_MAX: &str = "40";
    const NUMERIC_MEAN: f64 = 30.0;
    const NUMERIC_TOP_VALUE: &str = "25";
    const NUMERIC_TOP_FREQ: u32 = 2;
    const EXPECTED_NULL_PCT: f64 = 20.0;
    const FLOAT_TOLERANCE: f64 = 0.01;
    const WIDE_INTEGER_COLUMN: &str = "wide_integer";
    const WIDE_INTEGER_MIN: i128 = i64::MAX as i128 + 1;
    const WIDE_INTEGER_MAX: i128 = WIDE_INTEGER_MIN + 2;

    fn make_df(columns: Vec<Series>) -> DataFrame {
        let len = columns
            .first()
            .map(|series| series.len())
            .unwrap_or_default();
        let cols: Vec<Column> = columns.into_iter().map(Column::from).collect();
        DataFrame::new(len, cols).expect("test df should be valid")
    }

    #[test]
    fn column_profiles_from_dataframe_accepts_numeric_column() {
        let series = Series::new(
            NUMERIC_COLUMN.into(),
            &[Some(25i64), Some(30), None, Some(25), Some(40)],
        );
        let df = make_df(vec![series]);

        let profiles = column_profiles_from_dataframe(&df).expect("valid dataframe should profile");

        assert_eq!(profiles.len(), 1);
        let profile = &profiles[0];
        assert_eq!(profile.column_name, NUMERIC_COLUMN);
        assert_eq!(profile.dtype, INTEGER_DTYPE);
        assert_eq!(profile.row_count, NUMERIC_ROW_COUNT);
        assert_eq!(profile.null_count, NUMERIC_NULL_COUNT);
        assert!((profile.null_pct - EXPECTED_NULL_PCT).abs() < FLOAT_TOLERANCE);
        assert_eq!(profile.unique_count, NUMERIC_UNIQUE_COUNT);
        assert_eq!(profile.min.as_deref(), Some(NUMERIC_MIN));
        assert_eq!(profile.max.as_deref(), Some(NUMERIC_MAX));
        assert!(profile.mean.is_some());
        assert!((profile.mean.unwrap_or_default() - NUMERIC_MEAN).abs() < FLOAT_TOLERANCE);
        assert_eq!(profile.top_value.as_deref(), Some(NUMERIC_TOP_VALUE));
        assert_eq!(profile.top_freq, NUMERIC_TOP_FREQ);
    }

    #[test]
    fn column_profiles_preserve_exact_int128_extrema() {
        let series = Series::new(
            WIDE_INTEGER_COLUMN.into(),
            &[WIDE_INTEGER_MIN, WIDE_INTEGER_MAX],
        );
        let df = make_df(vec![series]);

        let profiles = column_profiles_from_dataframe(&df).expect("Int128 column should profile");
        let profile = &profiles[0];
        let expected_min = WIDE_INTEGER_MIN.to_string();
        let expected_max = WIDE_INTEGER_MAX.to_string();

        assert_eq!(profile.min.as_deref(), Some(expected_min.as_str()));
        assert_eq!(profile.max.as_deref(), Some(expected_max.as_str()));
    }

    #[test]
    fn column_profiles_from_dataframe_accepts_string_and_boolean_columns() {
        let city = Series::new(
            STRING_COLUMN.into(),
            &[Some("NYC"), Some("NYC"), Some("LA"), None],
        );
        let active = Series::new(
            BOOLEAN_COLUMN.into(),
            &[Some(true), Some(true), Some(false), None],
        );
        let df = make_df(vec![city, active]);

        let profiles = column_profiles_from_dataframe(&df).expect("valid dataframe should profile");

        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].column_name, STRING_COLUMN);
        assert_eq!(profiles[0].dtype, STRING_DTYPE);
        assert!(profiles[0].mean.is_none());
        assert_eq!(profiles[0].min.as_deref(), Some("LA"));
        assert_eq!(profiles[0].max.as_deref(), Some("NYC"));
        assert_eq!(profiles[0].top_value.as_deref(), Some("NYC"));
        assert_eq!(profiles[1].column_name, BOOLEAN_COLUMN);
        assert!(profiles[1].mean.is_none());
    }

    #[test]
    fn column_profiles_from_dataframe_documents_empty_dataframe_columns() {
        let first = Series::new_empty("a".into(), &DataType::Int64);
        let second = Series::new_empty("b".into(), &DataType::String);
        let df = make_df(vec![first, second]);

        let profiles = column_profiles_from_dataframe(&df).expect("empty dataframe should profile");

        assert_eq!(profiles.len(), 2);
        for profile in &profiles {
            assert_eq!(profile.row_count, 0);
            assert_eq!(profile.null_count, 0);
            assert_eq!(profile.unique_count, 0);
            assert!(profile.min.is_none());
            assert!(profile.max.is_none());
            assert!(profile.mean.is_none());
            assert!(profile.top_value.is_none());
        }
    }

    #[test]
    fn dataframe_profile_error_wraps_invalid_display_facts() {
        let source = ColumnProfileError::EmptyColumnName;

        let error = DataFrameProfileError::from(source);

        assert!(matches!(error, DataFrameProfileError::InvalidFacts(_)));
    }
}
