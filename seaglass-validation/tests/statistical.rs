#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_validation::advanced::statistical::{StatisticalAnalyzer, StatisticalMetrics};
use std::fmt::Debug;

const VALUE_COLUMN: &str = "val";
const NAME_COLUMN: &str = "name";
const STRING_COLUMN: &str = "s";
const MISSING_COLUMN: &str = "nonexistent";
const FALLBACK_SERIES_NAME: &str = "fallback";
const EXPECTED_NUMERIC_COUNT: u64 = 5;
const EXPECTED_NUMERIC_UNIQUE_COUNT: u64 = 5;
const EXPECTED_STRING_COUNT: u64 = 3;
const EXPECTED_STRING_UNIQUE_COUNT: u64 = 2;
const EXPECTED_NULL_COUNT: u64 = 2;
const ZERO_NULL_COUNT: u64 = 0;
const EXPECTED_MIN_VALUE: f64 = 10.0;
const EXPECTED_MAX_VALUE: f64 = 50.0;
const EXPECTED_CENTER_VALUE: f64 = 30.0;
const FLOAT_EPSILON: f64 = 0.01;
const OUTLIER_REPEAT_COUNT: usize = 50;
const OUTLIER_VALUE: f64 = 100.0;
const EXTREME_OUTLIER_INDEX: u64 = 50;
const ZSCORE_THRESHOLD_EXTREME: f64 = 2.0;
const ZSCORE_THRESHOLD_NONE: f64 = 3.0;
const IQR_MULTIPLIER: f64 = 1.5;
const PERCENTILE_RANGE_END: u32 = 100;
const EXPECTED_PERCENTILE_KEYS: [&str; 3] = ["p25", "p50", "p75"];

fn ok_or_fallback<T, E: Debug>(result: Result<T, E>, fallback: T) -> T {
    assert!(result.is_ok());
    if let Ok(value) = result {
        value
    } else {
        fallback
    }
}

fn some_or_fallback<T>(value: Option<T>, fallback: T) -> T {
    assert!(value.is_some());
    if let Some(value) = value {
        value
    } else {
        fallback
    }
}

fn empty_metrics() -> StatisticalMetrics {
    StatisticalMetrics {
        count: 0,
        null_count: 0,
        unique_count: 0,
        mean: None,
        median: None,
        std_dev: None,
        min: None,
        max: None,
        percentiles: std::collections::HashMap::new(),
        outliers: Vec::new(),
        value_distribution: std::collections::HashMap::new(),
    }
}

fn dataframe_or_fallback(result: PolarsResult<DataFrame>) -> DataFrame {
    ok_or_fallback(result, DataFrame::empty())
}

fn metrics_or_fallback(result: Result<StatisticalMetrics, impl Debug>) -> StatisticalMetrics {
    ok_or_fallback(result, empty_metrics())
}

fn numeric_df() -> DataFrame {
    dataframe_or_fallback(df!(
        VALUE_COLUMN => [
            EXPECTED_MIN_VALUE,
            20.0f64,
            EXPECTED_CENTER_VALUE,
            40.0,
            EXPECTED_MAX_VALUE,
        ],
        NAME_COLUMN => ["a", "b", "c", "d", "e"]
    ))
}

fn percentile_df() -> DataFrame {
    dataframe_or_fallback(df!(
        VALUE_COLUMN => (1..=PERCENTILE_RANGE_END)
            .map(f64::from)
            .collect::<Vec<f64>>()
    ))
}

fn numeric_df_with_nulls() -> DataFrame {
    dataframe_or_fallback(df!(
        VALUE_COLUMN => [
            Some(EXPECTED_MIN_VALUE),
            None,
            Some(EXPECTED_CENTER_VALUE),
            None,
            Some(EXPECTED_MAX_VALUE),
        ]
    ))
}

fn string_df() -> DataFrame {
    dataframe_or_fallback(df!(STRING_COLUMN => ["hello", "world", "hello"]))
}

fn zscore_outlier_df() -> DataFrame {
    let mut values = vec![EXPECTED_MIN_VALUE; OUTLIER_REPEAT_COUNT];
    values.push(OUTLIER_VALUE);
    dataframe_or_fallback(df!(VALUE_COLUMN => values))
}

fn analyze_numeric_column(df: &DataFrame) -> StatisticalMetrics {
    metrics_or_fallback(StatisticalAnalyzer::analyze_column(df, VALUE_COLUMN))
}

fn materialized_value_series(df: &DataFrame) -> Series {
    let column_result = df.column(VALUE_COLUMN);
    assert!(column_result.is_ok());
    if let Ok(column) = column_result {
        column.as_materialized_series().clone()
    } else {
        Series::new_empty(FALLBACK_SERIES_NAME.into(), &DataType::Null)
    }
}

struct ApproxAssertion {
    actual: f64,
    expected: f64,
}

fn assert_approx_eq(assertion: ApproxAssertion) {
    assert!((assertion.actual - assertion.expected).abs() < FLOAT_EPSILON);
}

// --- analyze_column ---

#[test]
fn analyze_column_basic_counts() {
    let df = numeric_df();
    let metrics = analyze_numeric_column(&df);
    assert_eq!(metrics.count, EXPECTED_NUMERIC_COUNT);
    assert_eq!(metrics.null_count, ZERO_NULL_COUNT);
    assert_eq!(metrics.unique_count, EXPECTED_NUMERIC_UNIQUE_COUNT);
}

#[test]
fn analyze_column_mean() {
    let df = numeric_df();
    let metrics = analyze_numeric_column(&df);
    let mean = some_or_fallback(metrics.mean, 0.0);
    assert_approx_eq(ApproxAssertion {
        actual: mean,
        expected: EXPECTED_CENTER_VALUE,
    });
}

#[test]
fn analyze_column_median() {
    let df = numeric_df();
    let metrics = analyze_numeric_column(&df);
    let median = some_or_fallback(metrics.median, 0.0);
    assert_approx_eq(ApproxAssertion {
        actual: median,
        expected: EXPECTED_CENTER_VALUE,
    });
}

#[test]
fn analyze_column_min_max() {
    let df = numeric_df();
    let metrics = analyze_numeric_column(&df);
    let min_value = some_or_fallback(metrics.min, 0.0);
    let max_value = some_or_fallback(metrics.max, 0.0);
    assert_approx_eq(ApproxAssertion {
        actual: min_value,
        expected: EXPECTED_MIN_VALUE,
    });
    assert_approx_eq(ApproxAssertion {
        actual: max_value,
        expected: EXPECTED_MAX_VALUE,
    });
}

#[test]
fn analyze_column_std_dev() {
    let df = numeric_df();
    let metrics = analyze_numeric_column(&df);
    let standard_deviation = some_or_fallback(metrics.std_dev, 0.0);
    assert!(standard_deviation > 0.0);
}

#[test]
fn analyze_column_percentiles() {
    let df = percentile_df();
    let metrics = analyze_numeric_column(&df);
    assert!(!metrics.percentiles.is_empty());
    for percentile_key in EXPECTED_PERCENTILE_KEYS {
        assert!(metrics.percentiles.contains_key(percentile_key));
    }
}

#[test]
fn analyze_column_with_nulls() {
    let df = numeric_df_with_nulls();
    let metrics = analyze_numeric_column(&df);
    assert_eq!(metrics.count, EXPECTED_NUMERIC_COUNT);
    assert_eq!(metrics.null_count, EXPECTED_NULL_COUNT);
}

#[test]
fn analyze_column_string_type() {
    let df = string_df();
    let metrics = metrics_or_fallback(StatisticalAnalyzer::analyze_column(&df, STRING_COLUMN));
    assert_eq!(metrics.count, EXPECTED_STRING_COUNT);
    assert_eq!(metrics.unique_count, EXPECTED_STRING_UNIQUE_COUNT);
}

#[test]
fn analyze_column_missing_errors() {
    let df = numeric_df();
    let result = StatisticalAnalyzer::analyze_column(&df, MISSING_COLUMN);
    assert!(result.is_err());
}

// --- detect_outliers_zscore ---

#[test]
fn zscore_outlier_detection_finds_extreme() {
    let df = zscore_outlier_df();
    let series = materialized_value_series(&df);
    let outlier_indices = ok_or_fallback(
        StatisticalAnalyzer::detect_outliers_zscore(&series, ZSCORE_THRESHOLD_EXTREME),
        Vec::new(),
    );
    assert!(!outlier_indices.is_empty());
    assert!(outlier_indices.contains(&EXTREME_OUTLIER_INDEX));
}

#[test]
fn zscore_outlier_detection_no_outliers() {
    let df = numeric_df();
    let series = materialized_value_series(&df);
    let outlier_indices = ok_or_fallback(
        StatisticalAnalyzer::detect_outliers_zscore(&series, ZSCORE_THRESHOLD_NONE),
        Vec::new(),
    );
    assert!(outlier_indices.is_empty());
}

#[test]
fn iqr_outlier_detection_finds_extreme() {
    let df = zscore_outlier_df();
    let series = materialized_value_series(&df);
    let outlier_indices = ok_or_fallback(
        StatisticalAnalyzer::detect_outliers_iqr(&series, IQR_MULTIPLIER),
        Vec::new(),
    );
    assert_eq!(outlier_indices, vec![EXTREME_OUTLIER_INDEX]);
}

#[test]
fn iqr_outlier_detection_no_outliers() {
    let df = numeric_df();
    let series = materialized_value_series(&df);
    let outlier_indices = ok_or_fallback(
        StatisticalAnalyzer::detect_outliers_iqr(&series, IQR_MULTIPLIER),
        Vec::new(),
    );
    assert!(outlier_indices.is_empty());
}
