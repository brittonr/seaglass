// Pure DATE_PART/EXTRACT component extraction and SQL interval parsing helpers.

const JULIAN_UNIX_EPOCH_DAYS: f64 = 2_440_588.0;
const MICROS_PER_DAY_F64: f64 = 86_400_000_000.0;
const NANOS_PER_SEC_F64: f64 = 1_000_000_000.0;
const MAX_LEAP_SECOND_NANOS: u32 = 2_000_000_000;

fn time_date_component(text: &str, function_name: &str) -> Result<AdapterValue> {
    debug_assert_ne!(function_name.len(), 0);
    let time = parse_validation_time(text).ok_or_else(|| {
        ExpressionError::EvaluationError(format!("{function_name} could not parse time '{text}'"))
    })?;
    let secs = i64::from(chrono::Timelike::num_seconds_from_midnight(&time));
    let nanos = i64::from(chrono::Timelike::nanosecond(&time));
    let second_part = i64::from(chrono::Timelike::second(&time));
    debug_assert!(nanos >= 0);
    Ok(match function_name {
        "HOUR" => AdapterValue::Integer(i64::from(chrono::Timelike::hour(&time))),
        "MINUTE" => AdapterValue::Integer(i64::from(chrono::Timelike::minute(&time))),
        "SECOND" => AdapterValue::Integer(second_part),
        "MILLISECOND" => AdapterValue::Integer(
            second_part
                .saturating_mul(1_000)
                .saturating_add(nanos / 1_000_000),
        ),
        "MICROSECOND" => AdapterValue::Integer(
            second_part
                .saturating_mul(1_000_000)
                .saturating_add(nanos / 1_000),
        ),
        "NANOSECOND" => {
            return Err(ExpressionError::UnsupportedOperation(
                "DATE_PART part 'nanosecond' is not supported".to_string(),
            ))
        }
        "EPOCH" => AdapterValue::Float(secs as f64 + nanos as f64 / NANOS_PER_SEC_F64),
        "EPOCH_MS" => {
            AdapterValue::Integer(secs.saturating_mul(1_000).saturating_add(nanos / 1_000_000))
        }
        "EPOCH_US" => {
            AdapterValue::Integer(secs.saturating_mul(1_000_000).saturating_add(nanos / 1_000))
        }
        "EPOCH_NS" => {
            AdapterValue::Integer(secs.saturating_mul(1_000_000_000).saturating_add(nanos))
        }
        _ => {
            return Err(ExpressionError::TypeMismatch(format!(
                "{function_name} requires a date or datetime argument"
            )))
        }
    })
}

fn date_only_component(
    date: chrono::NaiveDate,
    text: &str,
    function_name: &str,
) -> Result<AdapterValue> {
    debug_assert_ne!(function_name.len(), 0);
    if function_name == "JULIAN" {
        let unix_epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).ok_or_else(|| {
            ExpressionError::EvaluationError("UNIX epoch date unavailable".to_string())
        })?;
        let elapsed_days = date.signed_duration_since(unix_epoch).num_days() as f64;
        return Ok(AdapterValue::Float(JULIAN_UNIX_EPOCH_DAYS + elapsed_days));
    }
    if matches!(
        function_name,
        "EPOCH" | "EPOCH_MS" | "EPOCH_US" | "EPOCH_NS"
    ) {
        let midnight = date.and_hms_opt(0, 0, 0).ok_or_else(|| {
            ExpressionError::EvaluationError(format!(
                "{function_name} could not build midnight for date '{text}'"
            ))
        })?;
        return epoch_result(midnight.and_utc(), function_name);
    }
    let year_i64 = i64::from(chrono::Datelike::year(&date));
    debug_assert_ne!(function_name, "JULIAN");
    let value = match function_name {
        "YEAR" => year_i64,
        "ISOYEAR" => i64::from(chrono::Datelike::iso_week(&date).year()),
        "CENTURY" => year_i64.saturating_sub(1) / 100 + 1,
        "DECADE" => year_i64 / 10,
        "MILLENNIUM" => year_i64.saturating_sub(1) / 1_000 + 1,
        "MONTH" => i64::from(chrono::Datelike::month(&date)),
        "DAY" => i64::from(chrono::Datelike::day(&date)),
        "DAYOFYEAR" => i64::from(chrono::Datelike::ordinal(&date)),
        "WEEK" => i64::from(chrono::Datelike::iso_week(&date).week()),
        "QUARTER" => i64::from((chrono::Datelike::month0(&date) / 3).saturating_add(1)),
        "DOW" | "DAYOFWEEK" | "WEEKDAY" => {
            i64::from(chrono::Datelike::weekday(&date).num_days_from_sunday())
        }
        "ISODOW" => i64::from(chrono::Datelike::weekday(&date).number_from_monday()),
        _ => {
            return Err(ExpressionError::TypeMismatch(format!(
                "{function_name} requires a datetime argument"
            )))
        }
    };
    Ok(AdapterValue::Integer(value))
}

fn datetime_component(moment: chrono::NaiveDateTime, function_name: &str) -> Result<AdapterValue> {
    debug_assert_ne!(function_name.len(), 0);
    if function_name == "JULIAN" {
        let subsec_micros = i64::from(chrono::Timelike::nanosecond(&moment) / 1_000);
        let total_micros = moment
            .and_utc()
            .timestamp()
            .saturating_mul(1_000_000)
            .saturating_add(subsec_micros);
        return Ok(AdapterValue::Float(
            JULIAN_UNIX_EPOCH_DAYS + total_micros as f64 / MICROS_PER_DAY_F64,
        ));
    }
    if matches!(
        function_name,
        "EPOCH" | "EPOCH_MS" | "EPOCH_US" | "EPOCH_NS"
    ) {
        return epoch_result(moment.and_utc(), function_name);
    }
    let year_i64 = i64::from(chrono::Datelike::year(&moment));
    let sec_i64 = i64::from(chrono::Timelike::second(&moment));
    let subsec_nanos = chrono::Timelike::nanosecond(&moment);
    debug_assert!(subsec_nanos < MAX_LEAP_SECOND_NANOS);
    let value = match function_name {
        "YEAR" => year_i64,
        "ISOYEAR" => i64::from(chrono::Datelike::iso_week(&moment).year()),
        "CENTURY" => year_i64.saturating_sub(1) / 100 + 1,
        "DECADE" => year_i64 / 10,
        "MILLENNIUM" => year_i64.saturating_sub(1) / 1_000 + 1,
        "MONTH" => i64::from(chrono::Datelike::month(&moment)),
        "DAY" => i64::from(chrono::Datelike::day(&moment)),
        "DAYOFYEAR" => i64::from(chrono::Datelike::ordinal(&moment)),
        "WEEK" => i64::from(chrono::Datelike::iso_week(&moment).week()),
        "QUARTER" => i64::from((chrono::Datelike::month0(&moment) / 3).saturating_add(1)),
        "DOW" | "DAYOFWEEK" | "WEEKDAY" => {
            i64::from(chrono::Datelike::weekday(&moment).num_days_from_sunday())
        }
        "ISODOW" => i64::from(chrono::Datelike::weekday(&moment).number_from_monday()),
        "HOUR" => i64::from(chrono::Timelike::hour(&moment)),
        "MINUTE" => i64::from(chrono::Timelike::minute(&moment)),
        "SECOND" => sec_i64,
        "MILLISECOND" => sec_i64
            .saturating_mul(1_000)
            .saturating_add(i64::from(subsec_nanos / 1_000_000)),
        "MICROSECOND" => sec_i64
            .saturating_mul(1_000_000)
            .saturating_add(i64::from(subsec_nanos / 1_000)),
        "NANOSECOND" => sec_i64
            .saturating_mul(1_000_000_000)
            .saturating_add(i64::from(subsec_nanos)),
        _ => {
            return Err(ExpressionError::TypeMismatch(format!(
                "{function_name} requires a date or datetime argument"
            )))
        }
    };
    Ok(AdapterValue::Integer(value))
}

fn date_component(value: AdapterValue, function_name: &str) -> Result<AdapterValue> {
    debug_assert_ne!(function_name.len(), 0);
    if let AdapterValue::Time(text) = value {
        return time_date_component(&text, function_name);
    }
    if let AdapterValue::Date(text) = value {
        let date = parse_validation_date(&text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!(
                "{function_name} could not parse date '{text}'"
            ))
        })?;
        return date_only_component(date, &text, function_name);
    }
    if let AdapterValue::DateTime(text) = value {
        let moment = parse_validation_datetime(&text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!(
                "{function_name} could not parse datetime '{text}'"
            ))
        })?;
        return datetime_component(moment, function_name);
    }
    if let AdapterValue::Null = value {
        return Ok(AdapterValue::Null);
    }
    debug_assert!(!matches!(
        value,
        AdapterValue::Date(_) | AdapterValue::DateTime(_) | AdapterValue::Time(_)
    ));
    Err(ExpressionError::TypeMismatch(format!(
        "{function_name} requires a date or datetime argument"
    )))
}

/// Map an EXTRACT/DATE_PART field name to the supported scalar component.
fn temporal_field_name(field: &str) -> Result<&'static str> {
    match field.trim().to_ascii_uppercase().as_str() {
        "YEAR" | "YR" | "Y" => Ok("YEAR"),
        "ISOYEAR" => Ok("ISOYEAR"),
        "CENTURY" => Ok("CENTURY"),
        "DECADE" => Ok("DECADE"),
        "MILLENNIUM" | "MILLENNIA" => Ok("MILLENNIUM"),
        "EPOCH" => Ok("EPOCH"),
        "MONTH" | "MON" => Ok("MONTH"),
        "DAY" | "DAYOFMONTH" | "D" => Ok("DAY"),
        "DOY" | "DAYOFYEAR" => Ok("DAYOFYEAR"),
        "ISODOW" | "ISOWEEKDAY" => Ok("ISODOW"),
        "WEEKDAY" => Ok("WEEKDAY"),
        "HOUR" | "HR" | "H" => Ok("HOUR"),
        "MINUTE" | "MIN" | "M" => Ok("MINUTE"),
        "SECOND" | "SEC" | "S" => Ok("SECOND"),
        "MILLISECOND" | "MILLISECONDS" | "MSEC" | "MS" => Ok("MILLISECOND"),
        "MICROSECOND" | "MICROSECONDS" | "USEC" | "US" => Ok("MICROSECOND"),
        "WEEK" | "WEEKOFYEAR" | "W" => Ok("WEEK"),
        "QUARTER" => Ok("QUARTER"),
        "DOW" => Ok("DOW"),
        "DAYOFWEEK" => Ok("DAYOFWEEK"),
        other => Err(ExpressionError::UnsupportedOperation(format!(
            "DATE_PART part '{}' is not supported",
            other.to_ascii_lowercase()
        ))),
    }
}
