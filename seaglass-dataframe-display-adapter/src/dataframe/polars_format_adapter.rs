#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::underscore_in_module_filename,
        reason = "the explicit adapter module name makes the Polars-to-display ownership boundary searchable"
    )
)]

//! Polars display-fact conversion for service compatibility wrappers.

use polars::prelude::{AnyValue, DataType, TimeUnit};
use seaglass_display_model::dataframe_format::{
    DisplayColumnKind, DisplayValue, MICROSECONDS_PER_MILLISECOND, NANOSECONDS_PER_MICROSECOND,
    NANOSECONDS_PER_MILLISECOND,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsupportedValuePolicy {
    Debug,
    Display,
}

pub fn display_value_from_any_value(
    value: &AnyValue<'_>,
    unsupported_policy: UnsupportedValuePolicy,
) -> DisplayValue {
    match value {
        AnyValue::Null => DisplayValue::Null,
        AnyValue::Boolean(value) => DisplayValue::Boolean(*value),
        AnyValue::String(value) => DisplayValue::Text((*value).to_string()),
        AnyValue::StringOwned(value) => DisplayValue::Text(value.as_str().to_string()),
        AnyValue::UInt8(value) => DisplayValue::Unsigned(u128::from(*value)),
        AnyValue::UInt16(value) => DisplayValue::Unsigned(u128::from(*value)),
        AnyValue::UInt32(value) => DisplayValue::Unsigned(u128::from(*value)),
        AnyValue::UInt64(value) => DisplayValue::Unsigned(u128::from(*value)),
        AnyValue::UInt128(value) => DisplayValue::Unsigned(*value),
        AnyValue::Int8(value) => DisplayValue::Integer(i128::from(*value)),
        AnyValue::Int16(value) => DisplayValue::Integer(i128::from(*value)),
        AnyValue::Int32(value) => DisplayValue::Integer(i128::from(*value)),
        AnyValue::Int64(value) => DisplayValue::Integer(i128::from(*value)),
        AnyValue::Int128(value) => DisplayValue::Integer(*value),
        AnyValue::Float32(value) => DisplayValue::Float(f64::from(*value)),
        AnyValue::Float64(value) => DisplayValue::Float(*value),
        AnyValue::Date(value) => DisplayValue::DateDaysSinceUnixEpoch(*value),
        AnyValue::Datetime(value, unit, _) => {
            datetime_value(*value, *unit, value, unsupported_policy)
        }
        AnyValue::DatetimeOwned(value, unit, _) => {
            datetime_value(*value, *unit, value, unsupported_policy)
        }
        AnyValue::Duration(value, unit) => duration_value(*value, *unit, value, unsupported_policy),
        AnyValue::Time(value) => DisplayValue::TimeNanosSinceMidnight(*value),
        _ => unsupported_value(value, unsupported_policy),
    }
}

pub fn column_kind_from_dtype(dtype: &DataType) -> DisplayColumnKind {
    match dtype {
        DataType::String => DisplayColumnKind::Text,
        DataType::Int8
        | DataType::Int16
        | DataType::Int32
        | DataType::Int64
        | DataType::Int128
        | DataType::UInt8
        | DataType::UInt16
        | DataType::UInt32
        | DataType::UInt64
        | DataType::UInt128 => DisplayColumnKind::Integer,
        DataType::Float32 | DataType::Float64 => DisplayColumnKind::Decimal,
        DataType::Date => DisplayColumnKind::Date,
        DataType::Datetime(_, _) => DisplayColumnKind::DateTime,
        DataType::Duration(_) => DisplayColumnKind::Duration,
        DataType::Time => DisplayColumnKind::Time,
        DataType::Boolean => DisplayColumnKind::Boolean,
        DataType::Binary | DataType::BinaryOffset => DisplayColumnKind::Binary,
        DataType::List(_) => DisplayColumnKind::List,
        DataType::Array(_, _) => DisplayColumnKind::Array,
        DataType::Null => DisplayColumnKind::Null,
        _ => DisplayColumnKind::Unknown,
    }
}

fn datetime_value(
    value: i64,
    unit: TimeUnit,
    original: &i64,
    unsupported_policy: UnsupportedValuePolicy,
) -> DisplayValue {
    match datetime_micros(value, unit) {
        Some(microseconds) => DisplayValue::DatetimeMicrosSinceUnixEpoch(microseconds),
        None => unsupported_numeric(*original, unsupported_policy),
    }
}

fn duration_value(
    value: i64,
    unit: TimeUnit,
    original: &i64,
    unsupported_policy: UnsupportedValuePolicy,
) -> DisplayValue {
    match duration_nanos(value, unit) {
        Some(nanoseconds) => DisplayValue::DurationNanos(nanoseconds),
        None => unsupported_numeric(*original, unsupported_policy),
    }
}

fn datetime_micros(value: i64, unit: TimeUnit) -> Option<i64> {
    match unit {
        TimeUnit::Nanoseconds => Some(value / NANOSECONDS_PER_MICROSECOND),
        TimeUnit::Microseconds => Some(value),
        TimeUnit::Milliseconds => value.checked_mul(MICROSECONDS_PER_MILLISECOND),
    }
}

fn duration_nanos(value: i64, unit: TimeUnit) -> Option<i64> {
    match unit {
        TimeUnit::Nanoseconds => Some(value),
        TimeUnit::Microseconds => value.checked_mul(NANOSECONDS_PER_MICROSECOND),
        TimeUnit::Milliseconds => value.checked_mul(NANOSECONDS_PER_MILLISECOND),
    }
}

fn unsupported_numeric(value: i64, unsupported_policy: UnsupportedValuePolicy) -> DisplayValue {
    let rendered = match unsupported_policy {
        UnsupportedValuePolicy::Debug => format!("{value:?}"),
        UnsupportedValuePolicy::Display => value.to_string(),
    };
    DisplayValue::Unsupported(rendered)
}

fn unsupported_value(
    value: &AnyValue<'_>,
    unsupported_policy: UnsupportedValuePolicy,
) -> DisplayValue {
    let rendered = match unsupported_policy {
        UnsupportedValuePolicy::Debug => format!("{value:?}"),
        UnsupportedValuePolicy::Display => value.to_string(),
    };
    DisplayValue::Unsupported(rendered)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_TEXT: &str = "hello";
    const SAMPLE_DAY: i32 = 1;
    const SAMPLE_MILLIS: i64 = 1;
    const SAMPLE_MICROS: i64 = 1_000;
    const SAMPLE_NANOS: i64 = 1_000_000;

    #[test]
    fn converts_common_values_to_display_facts() {
        assert_eq!(
            display_value_from_any_value(
                &AnyValue::String(SAMPLE_TEXT),
                UnsupportedValuePolicy::Debug
            ),
            DisplayValue::Text(SAMPLE_TEXT.to_string())
        );
        assert_eq!(
            display_value_from_any_value(
                &AnyValue::Date(SAMPLE_DAY),
                UnsupportedValuePolicy::Debug
            ),
            DisplayValue::DateDaysSinceUnixEpoch(SAMPLE_DAY)
        );
        assert_eq!(
            display_value_from_any_value(
                &AnyValue::Datetime(SAMPLE_MILLIS, TimeUnit::Milliseconds, None),
                UnsupportedValuePolicy::Debug
            ),
            DisplayValue::DatetimeMicrosSinceUnixEpoch(SAMPLE_MICROS)
        );
        assert_eq!(
            display_value_from_any_value(
                &AnyValue::Duration(SAMPLE_MICROS, TimeUnit::Microseconds),
                UnsupportedValuePolicy::Debug
            ),
            DisplayValue::DurationNanos(SAMPLE_NANOS)
        );
    }

    #[test]
    fn overflowing_unit_conversion_degrades_to_fallback_fact() {
        let value = display_value_from_any_value(
            &AnyValue::Datetime(i64::MAX, TimeUnit::Milliseconds, None),
            UnsupportedValuePolicy::Display,
        );

        assert_eq!(value, DisplayValue::Unsupported(i64::MAX.to_string()));
    }
}
