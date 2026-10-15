//! Deterministic display policy over explicit facts.

use chrono::NaiveDate;

pub const DEFAULT_PRECISION: usize = 3;
pub const MAX_PRECISION: usize = 15;
pub const DEFAULT_MAX_STRING_LENGTH: usize = 50;
pub const DEFAULT_NULL_REPRESENTATION: &str = "null";
pub const DEFAULT_DATE_FORMAT: &str = "%Y-%m-%d";
pub const DEFAULT_DATETIME_FORMAT: &str = "%Y-%m-%d %H:%M:%S";
pub const MICROSECONDS_PER_MILLISECOND: i64 = 1_000;
pub const MICROSECONDS_PER_SECOND: i64 = 1_000_000;
pub const NANOSECONDS_PER_MICROSECOND: i64 = 1_000;
pub const NANOSECONDS_PER_MILLISECOND: i64 = 1_000_000;
pub const NANOSECONDS_PER_SECOND: i64 = 1_000_000_000;
pub const NANOSECONDS_PER_MINUTE: i64 = 60 * NANOSECONDS_PER_SECOND;
pub const NANOSECONDS_PER_HOUR: i64 = 60 * NANOSECONDS_PER_MINUTE;
pub const HOURS_PER_DAY: i64 = 24;
pub const NANOSECONDS_PER_DAY: i64 = HOURS_PER_DAY * NANOSECONDS_PER_HOUR;

const UNIX_EPOCH_YEAR: i32 = 1970;
const UNIX_EPOCH_MONTH: u32 = 1;
const UNIX_EPOCH_DAY: u32 = 1;
const COMPACT_WHOLE_FLOAT_THRESHOLD: f64 = 10_000_000_000.0;
const TABLE_SCIENTIFIC_UPPER_BOUND: f64 = 999_999.0;
const TABLE_SCIENTIFIC_LOWER_BOUND: f64 = 0.000_001;
const TABLE_FLOAT_SHORT_WIDTH: usize = 9;
const TABLE_WHOLE_FLOAT_PRECISION: usize = 1;
const TABLE_SCIENTIFIC_PRECISION: usize = 4;
const TIME_FIELD_WIDTH: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayFormatConfig {
    pub precision: usize,
    pub null_representation: String,
    pub date_format: String,
    pub datetime_format: String,
    pub truncate_strings: bool,
    pub max_string_length: usize,
}

impl Default for DisplayFormatConfig {
    fn default() -> Self {
        Self {
            precision: DEFAULT_PRECISION,
            null_representation: DEFAULT_NULL_REPRESENTATION.to_string(),
            date_format: DEFAULT_DATE_FORMAT.to_string(),
            datetime_format: DEFAULT_DATETIME_FORMAT.to_string(),
            truncate_strings: true,
            max_string_length: DEFAULT_MAX_STRING_LENGTH,
        }
    }
}

impl DisplayFormatConfig {
    pub fn validate(&self) -> Result<(), DisplayFormatError> {
        if self.precision > MAX_PRECISION {
            return Err(DisplayFormatError::PrecisionOutOfRange {
                precision: self.precision,
                max_precision: MAX_PRECISION,
            });
        }

        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DisplayValue {
    Null,
    Boolean(bool),
    Text(String),
    Integer(i128),
    Unsigned(u128),
    Float(f64),
    DateDaysSinceUnixEpoch(i32),
    DatetimeMicrosSinceUnixEpoch(i64),
    TimeNanosSinceMidnight(i64),
    DurationNanos(i64),
    Unsupported(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueFormatStyle {
    Formatter,
    DisplayCell,
    CachedTableCell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayColumnKind {
    Text,
    Integer,
    Decimal,
    Date,
    DateTime,
    Duration,
    Time,
    Boolean,
    Binary,
    List,
    Array,
    Null,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DisplayFormatError {
    #[error("precision {precision} exceeds maximum {max_precision}")]
    PrecisionOutOfRange {
        precision: usize,
        max_precision: usize,
    },
    #[error("date offset {days} cannot be represented")]
    DateOutOfRange { days: i32 },
    #[error("timestamp {microseconds} microseconds cannot be represented")]
    DatetimeOutOfRange { microseconds: i64 },
    #[error("time-of-day {nanoseconds} nanoseconds is outside one day")]
    InvalidTimeOfDay { nanoseconds: i64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliceFallback {
    EmptyPageSize,
    PageStartOverflow,
    PageEndOverflow,
    PagePastEnd,
    ReversedRows,
    ReversedColumns,
    RowStartPastEnd,
    ColumnStartPastEnd,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageSlicePlan {
    pub start_row: usize,
    pub end_row: usize,
    pub fallbacks: Vec<SliceFallback>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewportSlicePlan {
    pub start_row: usize,
    pub end_row: usize,
    pub start_col: usize,
    pub end_col: usize,
    pub fallbacks: Vec<SliceFallback>,
}

pub fn column_kind_label(kind: DisplayColumnKind) -> &'static str {
    match kind {
        DisplayColumnKind::Text => "Text",
        DisplayColumnKind::Integer => "Integer",
        DisplayColumnKind::Decimal => "Decimal",
        DisplayColumnKind::Date => "Date",
        DisplayColumnKind::DateTime => "DateTime",
        DisplayColumnKind::Duration => "Duration",
        DisplayColumnKind::Time => "Time",
        DisplayColumnKind::Boolean => "Boolean",
        DisplayColumnKind::Binary => "Binary",
        DisplayColumnKind::List => "List",
        DisplayColumnKind::Array => "Array",
        DisplayColumnKind::Null => "Null",
        DisplayColumnKind::Unknown => "Unknown",
    }
}

pub fn format_value(
    value: &DisplayValue,
    config: &DisplayFormatConfig,
    style: ValueFormatStyle,
) -> Result<String, DisplayFormatError> {
    match value {
        DisplayValue::Null => Ok(config.null_representation.clone()),
        DisplayValue::Boolean(value) => Ok(value.to_string()),
        DisplayValue::Text(value) => Ok(format_text(value, config, style)),
        DisplayValue::Integer(value) => Ok(value.to_string()),
        DisplayValue::Unsigned(value) => Ok(value.to_string()),
        DisplayValue::Float(value) => format_float(*value, config, style),
        DisplayValue::DateDaysSinceUnixEpoch(days) => format_date(*days, config),
        DisplayValue::DatetimeMicrosSinceUnixEpoch(microseconds) => {
            format_datetime(*microseconds, config)
        }
        DisplayValue::TimeNanosSinceMidnight(nanoseconds) => format_time(*nanoseconds),
        DisplayValue::DurationNanos(nanoseconds) => Ok(format_duration(*nanoseconds)),
        DisplayValue::Unsupported(value) => Ok(value.clone()),
    }
}

pub fn format_value_lossy(
    value: &DisplayValue,
    config: &DisplayFormatConfig,
    style: ValueFormatStyle,
) -> String {
    match format_value(value, config, style) {
        Ok(formatted) => formatted,
        Err(_) => fallback_value(value),
    }
}

pub fn plan_page_slice(total_rows: usize, page: usize, page_size: usize) -> PageSlicePlan {
    let mut fallbacks = Vec::new();
    if page_size == 0 {
        fallbacks.push(SliceFallback::EmptyPageSize);
        return PageSlicePlan {
            start_row: 0,
            end_row: 0,
            fallbacks,
        };
    }

    let Some(start_row) = page.checked_mul(page_size) else {
        fallbacks.push(SliceFallback::PageStartOverflow);
        return PageSlicePlan {
            start_row: total_rows,
            end_row: total_rows,
            fallbacks,
        };
    };

    if start_row > total_rows {
        fallbacks.push(SliceFallback::PagePastEnd);
        return PageSlicePlan {
            start_row: total_rows,
            end_row: total_rows,
            fallbacks,
        };
    }

    let end_row = match start_row.checked_add(page_size) {
        Some(end) => end.min(total_rows),
        None => {
            fallbacks.push(SliceFallback::PageEndOverflow);
            total_rows
        }
    };

    PageSlicePlan {
        start_row,
        end_row,
        fallbacks,
    }
}

pub fn plan_viewport_slice(
    total_rows: usize,
    total_cols: usize,
    start_row: usize,
    end_row: usize,
    start_col: usize,
    end_col: usize,
) -> ViewportSlicePlan {
    let mut fallbacks = Vec::new();
    let actual_end_row = end_row.min(total_rows);
    let actual_end_col = end_col.min(total_cols);

    let planned_start_row = if start_row > actual_end_row {
        fallbacks.push(SliceFallback::ReversedRows);
        actual_end_row
    } else if start_row > total_rows {
        fallbacks.push(SliceFallback::RowStartPastEnd);
        total_rows
    } else {
        start_row
    };

    let planned_start_col = if start_col > actual_end_col {
        fallbacks.push(SliceFallback::ReversedColumns);
        actual_end_col
    } else if start_col > total_cols {
        fallbacks.push(SliceFallback::ColumnStartPastEnd);
        total_cols
    } else {
        start_col
    };

    ViewportSlicePlan {
        start_row: planned_start_row,
        end_row: actual_end_row,
        start_col: planned_start_col,
        end_col: actual_end_col,
        fallbacks,
    }
}

fn format_text(value: &str, config: &DisplayFormatConfig, style: ValueFormatStyle) -> String {
    match style {
        ValueFormatStyle::Formatter => value.to_string(),
        ValueFormatStyle::DisplayCell => truncate_text_if_needed(value, config),
        ValueFormatStyle::CachedTableCell => format!("\"{value}\""),
    }
}

fn truncate_text_if_needed(value: &str, config: &DisplayFormatConfig) -> String {
    if !config.truncate_strings {
        return value.to_string();
    }

    if value.chars().count() <= config.max_string_length {
        return value.to_string();
    }

    let prefix: String = value.chars().take(config.max_string_length).collect();
    format!("{prefix}...")
}

fn format_float(
    value: f64,
    config: &DisplayFormatConfig,
    style: ValueFormatStyle,
) -> Result<String, DisplayFormatError> {
    config.validate()?;

    let formatted = match style {
        ValueFormatStyle::Formatter => format_compact_float(value, config.precision),
        ValueFormatStyle::DisplayCell => format_fixed_float(value, config.precision),
        ValueFormatStyle::CachedTableCell => format_table_float(value),
    };

    Ok(formatted)
}

fn format_compact_float(value: f64, precision: usize) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }

    if value.is_infinite() {
        if value.is_sign_positive() {
            return "Inf".to_string();
        }

        return "-Inf".to_string();
    }

    if value.fract() == 0.0 && value.abs() < COMPACT_WHOLE_FLOAT_THRESHOLD {
        return format!("{value:.0}");
    }

    format!("{value:.precision$}")
}

fn format_fixed_float(value: f64, precision: usize) -> String {
    format!("{value:.precision$}")
}

fn format_table_float(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < TABLE_SCIENTIFIC_UPPER_BOUND {
        return format!("{value:.TABLE_WHOLE_FLOAT_PRECISION$}");
    }

    let default_format = value.to_string();
    if default_format.len() <= TABLE_FLOAT_SHORT_WIDTH {
        return default_format;
    }

    let magnitude = value.abs();
    if !(TABLE_SCIENTIFIC_LOWER_BOUND..=TABLE_SCIENTIFIC_UPPER_BOUND).contains(&magnitude) {
        return format!("{value:.TABLE_SCIENTIFIC_PRECISION$e}");
    }

    default_format
}

fn format_date(days: i32, config: &DisplayFormatConfig) -> Result<String, DisplayFormatError> {
    let Some(epoch) = NaiveDate::from_ymd_opt(UNIX_EPOCH_YEAR, UNIX_EPOCH_MONTH, UNIX_EPOCH_DAY)
    else {
        return Err(DisplayFormatError::DateOutOfRange { days });
    };

    let Some(date) = epoch.checked_add_signed(chrono::Duration::days(i64::from(days))) else {
        return Err(DisplayFormatError::DateOutOfRange { days });
    };

    Ok(date.format(&config.date_format).to_string())
}

fn format_datetime(
    microseconds: i64,
    config: &DisplayFormatConfig,
) -> Result<String, DisplayFormatError> {
    let seconds = microseconds / MICROSECONDS_PER_SECOND;
    let subsecond_micros = microseconds % MICROSECONDS_PER_SECOND;
    let Some(nanoseconds) = subsecond_micros.checked_mul(NANOSECONDS_PER_MICROSECOND) else {
        return Err(DisplayFormatError::DatetimeOutOfRange { microseconds });
    };
    let Ok(nanoseconds) = u32::try_from(nanoseconds) else {
        return Err(DisplayFormatError::DatetimeOutOfRange { microseconds });
    };

    let Some(datetime) = chrono::DateTime::from_timestamp(seconds, nanoseconds) else {
        return Err(DisplayFormatError::DatetimeOutOfRange { microseconds });
    };

    Ok(datetime
        .naive_utc()
        .format(&config.datetime_format)
        .to_string())
}

fn format_time(nanoseconds: i64) -> Result<String, DisplayFormatError> {
    if !(0..NANOSECONDS_PER_DAY).contains(&nanoseconds) {
        return Err(DisplayFormatError::InvalidTimeOfDay { nanoseconds });
    }

    let hours = nanoseconds / NANOSECONDS_PER_HOUR;
    let minutes = (nanoseconds % NANOSECONDS_PER_HOUR) / NANOSECONDS_PER_MINUTE;
    let seconds = (nanoseconds % NANOSECONDS_PER_MINUTE) / NANOSECONDS_PER_SECOND;

    Ok(format!(
        "{hours:0width$}:{minutes:0width$}:{seconds:0width$}",
        width = TIME_FIELD_WIDTH
    ))
}

fn format_duration(nanoseconds: i64) -> String {
    format!("{nanoseconds} ns")
}

fn fallback_value(value: &DisplayValue) -> String {
    match value {
        DisplayValue::Null => DEFAULT_NULL_REPRESENTATION.to_string(),
        DisplayValue::Boolean(value) => value.to_string(),
        DisplayValue::Text(value) => value.clone(),
        DisplayValue::Integer(value) => value.to_string(),
        DisplayValue::Unsigned(value) => value.to_string(),
        DisplayValue::Float(value) => value.to_string(),
        DisplayValue::DateDaysSinceUnixEpoch(days) => format!("{days} days"),
        DisplayValue::DatetimeMicrosSinceUnixEpoch(microseconds) => format!("{microseconds} μs"),
        DisplayValue::TimeNanosSinceMidnight(nanoseconds) => format_duration(*nanoseconds),
        DisplayValue::DurationNanos(nanoseconds) => format_duration(*nanoseconds),
        DisplayValue::Unsupported(value) => value.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_INT: i128 = -42;
    const SAMPLE_UINT: u128 = 42;
    const SAMPLE_FRACTION: f64 = 3.141_59;
    const SAMPLE_WHOLE_FLOAT: f64 = 42.0;
    const SAMPLE_DATE_DAY: i32 = 365;
    const SAMPLE_TIME: i64 = NANOSECONDS_PER_HOUR + (30 * NANOSECONDS_PER_MINUTE);
    const TOO_MUCH_PRECISION: usize = MAX_PRECISION + 1;
    const TOTAL_ROWS: usize = 5;
    const TOTAL_COLS: usize = 3;
    const PAGE_SIZE: usize = 2;
    const PAST_END_PAGE: usize = 10;
    const START_AFTER_END: usize = 4;
    const END_BEFORE_START: usize = 2;

    #[test]
    fn formatter_style_formats_common_values() {
        let config = DisplayFormatConfig::default();

        assert_eq!(
            format_value(&DisplayValue::Null, &config, ValueFormatStyle::Formatter),
            Ok("null".to_string())
        );
        assert_eq!(
            format_value(
                &DisplayValue::Boolean(true),
                &config,
                ValueFormatStyle::Formatter
            ),
            Ok("true".to_string())
        );
        assert_eq!(
            format_value(
                &DisplayValue::Text("hello".to_string()),
                &config,
                ValueFormatStyle::Formatter
            ),
            Ok("hello".to_string())
        );
        assert_eq!(
            format_value(
                &DisplayValue::Integer(SAMPLE_INT),
                &config,
                ValueFormatStyle::Formatter
            ),
            Ok("-42".to_string())
        );
        assert_eq!(
            format_value(
                &DisplayValue::Unsigned(SAMPLE_UINT),
                &config,
                ValueFormatStyle::Formatter
            ),
            Ok("42".to_string())
        );
        assert_eq!(
            format_value(
                &DisplayValue::Float(SAMPLE_WHOLE_FLOAT),
                &config,
                ValueFormatStyle::Formatter
            ),
            Ok("42".to_string())
        );
        assert_eq!(
            format_value(
                &DisplayValue::Float(SAMPLE_FRACTION),
                &config,
                ValueFormatStyle::Formatter
            ),
            Ok("3.142".to_string())
        );
    }

    #[test]
    fn temporal_values_use_named_units() {
        let config = DisplayFormatConfig::default();

        assert_eq!(
            format_value(
                &DisplayValue::DateDaysSinceUnixEpoch(SAMPLE_DATE_DAY),
                &config,
                ValueFormatStyle::Formatter
            ),
            Ok("1971-01-01".to_string())
        );
        assert_eq!(
            format_value(
                &DisplayValue::DatetimeMicrosSinceUnixEpoch(0),
                &config,
                ValueFormatStyle::Formatter
            ),
            Ok("1970-01-01 00:00:00".to_string())
        );
        assert_eq!(
            format_value(
                &DisplayValue::TimeNanosSinceMidnight(SAMPLE_TIME),
                &config,
                ValueFormatStyle::Formatter
            ),
            Ok("01:30:00".to_string())
        );
    }

    #[test]
    fn invalid_precision_returns_typed_error() {
        let config = DisplayFormatConfig {
            precision: TOO_MUCH_PRECISION,
            ..DisplayFormatConfig::default()
        };

        assert_eq!(
            format_value(
                &DisplayValue::Float(SAMPLE_FRACTION),
                &config,
                ValueFormatStyle::Formatter
            ),
            Err(DisplayFormatError::PrecisionOutOfRange {
                precision: TOO_MUCH_PRECISION,
                max_precision: MAX_PRECISION,
            })
        );
    }

    #[test]
    fn invalid_temporal_values_have_lossy_fallbacks() {
        let config = DisplayFormatConfig::default();
        let negative_subsecond = DisplayValue::DatetimeMicrosSinceUnixEpoch(-1);
        let negative_time = DisplayValue::TimeNanosSinceMidnight(-1);

        assert!(format_value(&negative_subsecond, &config, ValueFormatStyle::Formatter).is_err());
        assert_eq!(
            format_value_lossy(&negative_subsecond, &config, ValueFormatStyle::Formatter),
            "-1 μs"
        );
        assert!(format_value(&negative_time, &config, ValueFormatStyle::Formatter).is_err());
        assert_eq!(
            format_value_lossy(&negative_time, &config, ValueFormatStyle::Formatter),
            "-1 ns"
        );
    }

    #[test]
    fn unsupported_values_degrade_to_named_fallback() {
        let config = DisplayFormatConfig::default();
        let unsupported = DisplayValue::Unsupported("unsupported value".to_string());

        assert_eq!(
            format_value(&unsupported, &config, ValueFormatStyle::Formatter),
            Ok("unsupported value".to_string())
        );
    }

    #[test]
    fn table_slice_plans_record_invalid_bounds() {
        let empty_page = plan_page_slice(TOTAL_ROWS, 0, 0);
        let past_end = plan_page_slice(TOTAL_ROWS, PAST_END_PAGE, PAGE_SIZE);
        let reversed = plan_viewport_slice(
            TOTAL_ROWS,
            TOTAL_COLS,
            START_AFTER_END,
            END_BEFORE_START,
            START_AFTER_END,
            END_BEFORE_START,
        );

        assert_eq!(empty_page.fallbacks, vec![SliceFallback::EmptyPageSize]);
        assert_eq!(past_end.fallbacks, vec![SliceFallback::PagePastEnd]);
        assert_eq!(
            reversed.fallbacks,
            vec![SliceFallback::ReversedRows, SliceFallback::ReversedColumns]
        );
    }
}
