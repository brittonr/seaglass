#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for DataFrameFormatter — pure value formatting edge cases

use polars::prelude::*;
use seaglass_dataframe_display_adapter::dataframe::formatter::DataFrameFormatter;

const NEGATIVE_SUBSECOND_MICROS: i64 = -1;
const INVALID_TIME_NANOS: i64 = -1;
const UNSUPPORTED_BYTES: &[u8] = b"abc";

#[test]
fn format_duration() {
    let fmt = DataFrameFormatter::new();
    let val = AnyValue::Duration(1_000_000_000, TimeUnit::Nanoseconds);
    let result = fmt.format_value(&val);
    assert!(result.contains("ns"));
}

#[test]
fn format_datetime_epoch() {
    let fmt = DataFrameFormatter::new();
    // 0 microseconds = 1970-01-01 00:00:00
    let val = AnyValue::Datetime(0, TimeUnit::Microseconds, None);
    let result = fmt.format_value(&val);
    assert!(result.contains("1970-01-01"));
}

#[test]
fn format_datetime_recent() {
    let fmt = DataFrameFormatter::new();
    // 2024-01-01 00:00:00 UTC in microseconds since epoch
    let micros = 1_704_067_200_000_000i64;
    let val = AnyValue::Datetime(micros, TimeUnit::Microseconds, None);
    let result = fmt.format_value(&val);
    assert!(result.contains("2024-01-01"));
}

#[test]
fn format_time_midnight() {
    let fmt = DataFrameFormatter::new();
    let val = AnyValue::Time(0);
    assert_eq!(fmt.format_value(&val), "00:00:00");
}

#[test]
fn format_time_noon() {
    let fmt = DataFrameFormatter::new();
    let noon_ns = 12 * 3_600_000_000_000i64;
    let val = AnyValue::Time(noon_ns);
    assert_eq!(fmt.format_value(&val), "12:00:00");
}

#[test]
fn format_float_very_large_whole() {
    let fmt = DataFrameFormatter::new();
    // Very large whole numbers use standard format
    let val = AnyValue::Float64(1e15);
    let result = fmt.format_value(&val);
    // Should use precision format since abs >= 1e10
    assert!(result.contains("000"));
}

#[test]
fn format_series_empty() {
    let fmt = DataFrameFormatter::new();
    let s = Series::new("empty".into(), Vec::<i64>::new());
    let result = fmt.format_series(&s, 10);
    assert!(result.contains("empty"));
    assert!(result.contains("[]"));
}

#[test]
fn format_uint_types() {
    let fmt = DataFrameFormatter::new();
    assert_eq!(fmt.format_value(&AnyValue::UInt16(1000)), "1000");
    assert_eq!(
        fmt.format_value(&AnyValue::UInt64(u64::MAX)),
        u64::MAX.to_string()
    );
}

#[test]
fn format_int_types() {
    let fmt = DataFrameFormatter::new();
    assert_eq!(fmt.format_value(&AnyValue::Int8(-128)), "-128");
    assert_eq!(fmt.format_value(&AnyValue::Int16(32767)), "32767");
}

#[test]
fn format_date_negative_days() {
    let fmt = DataFrameFormatter::new();
    // Day -365 = ~1969-01-01
    let val = AnyValue::Date(-365);
    let result = fmt.format_value(&val);
    assert!(result.contains("1969"));
}

#[test]
fn format_datetime_negative_subsecond_degrades_explicitly() {
    let fmt = DataFrameFormatter::new();
    let val = AnyValue::Datetime(NEGATIVE_SUBSECOND_MICROS, TimeUnit::Microseconds, None);

    assert_eq!(fmt.format_value(&val), "-1 μs");
}

#[test]
fn format_time_negative_degrades_explicitly() {
    let fmt = DataFrameFormatter::new();
    let val = AnyValue::Time(INVALID_TIME_NANOS);

    assert_eq!(fmt.format_value(&val), "-1 ns");
}

#[test]
fn format_unsupported_value_uses_debug_fallback() {
    let fmt = DataFrameFormatter::new();
    let val = AnyValue::Binary(UNSUPPORTED_BYTES);

    assert_eq!(fmt.format_value(&val), format!("{val:?}"));
}
