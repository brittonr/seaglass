// Temporal parsing, formatting, and scalar conversion helpers for validation evaluation.

const NANOS_PER_SEC: i64 = 1_000_000_000;
const NANOS_PER_MILLI: u32 = 1_000_000;
const NANOS_PER_MICRO: u32 = 1_000;
const MICROS_PER_SEC_F64: f64 = 1_000_000.0;
const MICROS_PER_MILLI: i64 = 1_000;
const MONTHS_PER_YEAR: i64 = 12;

fn parse_validation_time(text: &str) -> Option<chrono::NaiveTime> {
    let trimmed = text.trim();
    chrono::NaiveTime::parse_from_str(trimmed, "%H:%M:%S%.f")
        .or_else(|_| chrono::NaiveTime::parse_from_str(trimmed, "%H:%M:%S"))
        .ok()
}

/// Polars-style TIME text: no fraction, or exactly 3/6/9 fractional digits.
fn polars_time_text(time: chrono::NaiveTime) -> String {
    let nanos = chrono::Timelike::nanosecond(&time);
    if nanos == 0 {
        time.format("%H:%M:%S").to_string()
    } else if nanos % NANOS_PER_MILLI == 0 {
        time.format("%H:%M:%S%.3f").to_string()
    } else if nanos % NANOS_PER_MICRO == 0 {
        time.format("%H:%M:%S%.6f").to_string()
    } else {
        time.format("%H:%M:%S%.9f").to_string()
    }
}

fn validation_time_text(time: chrono::NaiveTime) -> String {
    polars_time_text(time)
}

fn parse_validation_date(text: &str) -> Option<chrono::NaiveDate> {
    parse_date_with_auto_layout(text)
        .or_else(|| parse_validation_datetime(text).map(|value| value.date()))
}

fn parse_validation_datetime(text: &str) -> Option<chrono::NaiveDateTime> {
    parse_datetime_with_auto_layout(text).or_else(|| {
        chrono::DateTime::parse_from_rfc3339(text)
            .ok()
            .map(|value| value.naive_local())
    })
}

/// Convert validation STRFTIME patterns: `%f` uses six digits, `%z` is `+00`, `%Z` is empty.
fn validation_strftime_pattern(pattern: &str) -> String {
    let mut output = String::with_capacity(pattern.len());
    let mut chars = pattern.chars();
    let max_steps = pattern.len().saturating_add(1);
    let mut step_count: usize = 0;
    for _ in 0..max_steps {
        let Some(character) = chars.next() else {
            break;
        };
        step_count = step_count.saturating_add(1);
        debug_assert!(step_count <= max_steps);
        if character != '%' {
            output.push(character);
            continue;
        }
        match chars.next() {
            Some('%') => output.push_str("%%"),
            Some('f') => output.push_str("%6f"),
            Some('z') => output.push_str("+00"),
            Some('Z') => {}
            Some('x') => output.push_str("%Y-%m-%d"),
            Some('c') => output.push_str("%Y-%m-%d %H:%M:%S"),
            Some(other) => {
                output.push('%');
                output.push(other);
            }
            None => output.push('%'),
        }
    }
    debug_assert!(step_count <= max_steps);
    output
}

/// Spell a DATE/TIMESTAMP/TIME value the way native SQL's text cast does.
fn native_temporal_text(value: &AdapterValue) -> Option<Result<String>> {
    if let AdapterValue::Date(text) = value {
        debug_assert!(matches!(value, AdapterValue::Date(_)));
        return Some(
            parse_validation_date(text)
                .map(|date| date.format("%Y-%m-%d").to_string())
                .ok_or_else(|| {
                    ExpressionError::EvaluationError(format!(
                        "could not parse temporal value '{text}'"
                    ))
                }),
        );
    }
    if let AdapterValue::DateTime(text) = value {
        debug_assert!(matches!(value, AdapterValue::DateTime(_)));
        return Some(
            parse_validation_datetime(text)
                .map(|moment| moment.format("%Y-%m-%d %H:%M:%S%.6f").to_string())
                .ok_or_else(|| {
                    ExpressionError::EvaluationError(format!(
                        "could not parse temporal value '{text}'"
                    ))
                }),
        );
    }
    if let AdapterValue::Time(text) = value {
        debug_assert!(matches!(value, AdapterValue::Time(_)));
        return Some(
            parse_validation_time(text)
                .map(validation_time_text)
                .ok_or_else(|| {
                    ExpressionError::EvaluationError(format!(
                        "could not parse temporal value '{text}'"
                    ))
                }),
        );
    }
    None
}

/// Native integer casts read DATE/TIMESTAMP/TIME as epoch days/microseconds/nanoseconds.
fn native_temporal_integer(value: &AdapterValue) -> Option<Result<i64>> {
    if let AdapterValue::Date(text) = value {
        let epoch_date = chrono::DateTime::UNIX_EPOCH.date_naive();
        debug_assert_eq!(chrono::Datelike::year(&epoch_date), 1970);
        return Some(
            parse_validation_date(text)
                .map(|date| (date - epoch_date).num_days())
                .ok_or_else(|| {
                    ExpressionError::EvaluationError(format!(
                        "could not parse temporal value '{text}'"
                    ))
                }),
        );
    }
    if let AdapterValue::DateTime(text) = value {
        debug_assert!(matches!(value, AdapterValue::DateTime(_)));
        return Some(
            parse_validation_datetime(text)
                .map(|moment| moment.and_utc().timestamp_micros())
                .ok_or_else(|| {
                    ExpressionError::EvaluationError(format!(
                        "could not parse temporal value '{text}'"
                    ))
                }),
        );
    }
    if let AdapterValue::Time(text) = value {
        debug_assert!(matches!(value, AdapterValue::Time(_)));
        return Some(
            parse_validation_time(text)
                .map(naive_time_nanos_since_midnight)
                .ok_or_else(|| {
                    ExpressionError::EvaluationError(format!(
                        "could not parse temporal value '{text}'"
                    ))
                }),
        );
    }
    None
}

fn naive_time_nanos_since_midnight(time: chrono::NaiveTime) -> i64 {
    let secs = i64::from(chrono::Timelike::num_seconds_from_midnight(&time));
    let subsec_nanos = i64::from(chrono::Timelike::nanosecond(&time));
    secs.saturating_mul(NANOS_PER_SEC)
        .saturating_add(subsec_nanos)
}

/// Keep native Float64 coercion while sharing the exact borrowed temporal conversion.
fn native_temporal_number(value: &AdapterValue) -> Option<Result<f64>> {
    native_temporal_integer(value).map(|result| result.map(|value_i64| value_i64 as f64))
}

fn days_in_month(year: i32, month: u32) -> Option<u32> {
    let (next_year, next_month) = if month == 12 {
        (year.checked_add(1)?, 1)
    } else {
        (year, month.checked_add(1)?)
    };
    chrono::NaiveDate::from_ymd_opt(next_year, next_month, 1)?
        .pred_opt()
        .map(|date| chrono::Datelike::day(&date))
}

fn add_months(moment: chrono::NaiveDateTime, delta_months: i64) -> Option<chrono::NaiveDateTime> {
    let total_months = i64::from(chrono::Datelike::year(&moment))
        .checked_mul(MONTHS_PER_YEAR)?
        .checked_add(i64::from(chrono::Datelike::month0(&moment)))?
        .checked_add(delta_months)?;
    let year = i32::try_from(total_months.div_euclid(MONTHS_PER_YEAR)).ok()?;
    let month = u32::try_from(total_months.rem_euclid(MONTHS_PER_YEAR))
        .ok()?
        .checked_add(1)?;
    let day = chrono::Datelike::day(&moment).min(days_in_month(year, month)?);
    chrono::NaiveDate::from_ymd_opt(year, month, day).map(|date| date.and_time(moment.time()))
}

fn format_epoch_timestamp(epoch_secs: i64, subsec_nanos: u32) -> Option<String> {
    let value = chrono::DateTime::from_timestamp(epoch_secs, subsec_nanos)?;
    if subsec_nanos == 0 {
        return Some(value.format("%Y-%m-%d %H:%M:%S").to_string());
    }
    let mut text = value.format("%Y-%m-%d %H:%M:%S%.9f").to_string();
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    Some(text)
}

/// Numeric seconds from a MAKE_TIME seconds argument.
fn make_time_seconds(value: &AdapterValue) -> Option<f64> {
    if let AdapterValue::Integer(secs) = value {
        return Some(*secs as f64);
    }
    if let AdapterValue::Float(secs) = value {
        return secs.is_finite().then_some(*secs);
    }
    if let AdapterValue::Boolean(is_true) = value {
        return Some(f64::from(u8::from(*is_true)));
    }
    if let AdapterValue::String(text) = value {
        return text.trim().parse().ok();
    }
    None
}

fn dateadd_count(value: &AdapterValue) -> Option<i64> {
    if let AdapterValue::Integer(count) = value {
        return Some(*count);
    }
    if let AdapterValue::Unsigned(count) = value {
        return i64::try_from(*count).ok();
    }
    if let AdapterValue::Unsigned128(count) = value {
        return i64::try_from(*count).ok();
    }
    if let AdapterValue::Float(count) = value {
        let is_in_i64_range =
            count.is_finite() && *count >= i64::MIN as f64 && *count < -(i64::MIN as f64);
        debug_assert!(!is_in_i64_range || count.is_finite());
        return is_in_i64_range.then_some(count.trunc() as i64);
    }
    if let AdapterValue::Boolean(is_true) = value {
        return Some(i64::from(*is_true));
    }
    if let AdapterValue::String(text) = value {
        debug_assert!(matches!(value, AdapterValue::String(_)));
        return text.trim().parse().ok();
    }
    None
}

/// MAKE_DATE/MAKE_TIMESTAMP accept integer numbers and integer text, but not floats or Booleans.
fn make_component_count(value: &AdapterValue) -> Option<i64> {
    if let AdapterValue::Integer(count) = value {
        return Some(*count);
    }
    if let AdapterValue::String(text) = value {
        return text.trim().parse().ok();
    }
    None
}

fn epoch_result(value: chrono::DateTime<chrono::Utc>, function_name: &str) -> Result<AdapterValue> {
    Ok(match function_name {
        "EPOCH" => AdapterValue::Float(value.timestamp_micros() as f64 / MICROS_PER_SEC_F64),
        "EPOCH_MS" => AdapterValue::Integer(value.timestamp_micros() / MICROS_PER_MILLI),
        "EPOCH_US" => AdapterValue::Integer(value.timestamp_micros()),
        "EPOCH_NS" => AdapterValue::Integer(value.timestamp_nanos_opt().ok_or_else(|| {
            ExpressionError::EvaluationError(
                "EPOCH_NS nanosecond epoch is outside the signed 64-bit integer range".to_string(),
            )
        })?),
        _ => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "{function_name} is not an epoch conversion"
            )))
        }
    })
}
