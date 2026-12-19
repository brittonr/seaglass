// Pure DATEADD evaluation helpers.

const SECS_PER_DAY_U32: u32 = 86_400;

fn canonical_dateadd_unit(unit: &str) -> Result<&'static str> {
    match unit.to_ascii_lowercase().as_str() {
        "d" | "day" | "days" => Ok("day"),
        "w" | "week" | "weeks" => Ok("week"),
        "h" | "hr" | "hour" | "hours" => Ok("hour"),
        "min" | "minute" | "minutes" => Ok("minute"),
        "s" | "sec" | "second" | "seconds" => Ok("second"),
        "ms" | "msec" | "millisecond" | "milliseconds" => Ok("millisecond"),
        "us" | "usec" | "microsecond" | "microseconds" => Ok("microsecond"),
        "ns" | "nanosecond" | "nanoseconds" => Ok("nanosecond"),
        "m" | "mon" | "month" | "months" => Ok("month"),
        "q" | "quarter" | "quarters" => Ok("quarter"),
        "y" | "yr" | "year" | "years" => Ok("year"),
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "DATEADD unit '{unit}' is not supported (expected day, week, hour, minute, second, millisecond, microsecond, nanosecond, month, quarter, or year)"
        ))),
    }
}

fn dateadd_time_value(unit: &str, count: i64, text: &str) -> Result<AdapterValue> {
    debug_assert_ne!(unit.len(), 0);
    let time = parse_validation_time(text).ok_or_else(|| {
        ExpressionError::EvaluationError(format!("DATEADD could not parse time '{text}'"))
    })?;
    let delta_micros = match unit {
        "hour" => count.checked_mul(MICROS_PER_HOUR),
        "minute" => count.checked_mul(MICROS_PER_MINUTE),
        "second" => count.checked_mul(MICROS_PER_SECOND),
        "millisecond" => count.checked_mul(MICROS_PER_MILLISECOND),
        "microsecond" => Some(count),
        "nanosecond" => Some(count.div_euclid(1_000)),
        _ => None,
    };
    let Some(delta_micros) = delta_micros else {
        return Ok(AdapterValue::Time(validation_time_text(time)));
    };
    let base_nanos = i128::from(chrono::Timelike::num_seconds_from_midnight(&time))
        .saturating_mul(NANOS_PER_SECOND_I128)
        .saturating_add(i128::from(chrono::Timelike::nanosecond(&time)));
    let shifted_nanos = base_nanos
        .saturating_add(i128::from(delta_micros).saturating_mul(NANOS_PER_MICRO_I128))
        .rem_euclid(NANOS_PER_DAY_I128);
    let whole_secs = u32::try_from(shifted_nanos / NANOS_PER_SECOND_I128).map_err(|_| {
        ExpressionError::EvaluationError("DATEADD time result is out of range".to_string())
    })?;
    let frac_nanos = u32::try_from(shifted_nanos % NANOS_PER_SECOND_I128).map_err(|_| {
        ExpressionError::EvaluationError("DATEADD time result is out of range".to_string())
    })?;
    debug_assert!(whole_secs < SECS_PER_DAY_U32);
    let shifted_time =
        chrono::NaiveTime::from_num_seconds_from_midnight_opt(whole_secs, frac_nanos).ok_or_else(
            || ExpressionError::EvaluationError("DATEADD time result is out of range".to_string()),
        )?;
    Ok(AdapterValue::Time(validation_time_text(shifted_time)))
}

fn dateadd_values(unit: &str, count: i64, value: AdapterValue) -> Result<AdapterValue> {
    let canonical_unit = canonical_dateadd_unit(unit)?;
    debug_assert_ne!(canonical_unit.len(), 0);
    if let AdapterValue::Time(text) = value {
        return dateadd_time_value(canonical_unit, count, &text);
    }
    if matches!(value, AdapterValue::Null) {
        return Ok(AdapterValue::Null);
    }
    let (moment, is_date) = if let AdapterValue::Date(text) = value {
        let date = parse_validation_date(&text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!("DATEADD could not parse date '{text}'"))
        })?;
        (date.and_time(chrono::NaiveTime::MIN), true)
    } else if let AdapterValue::DateTime(text) = value {
        let parsed = parse_validation_datetime(&text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!("DATEADD could not parse datetime '{text}'"))
        })?;
        (parsed, false)
    } else {
        return Err(ExpressionError::TypeMismatch(
            "DATEADD requires a date or datetime argument".to_string(),
        ));
    };
    let is_date_unit = matches!(
        canonical_unit,
        "day" | "week" | "month" | "quarter" | "year"
    );
    let shifted = apply_dateadd_moment(canonical_unit, count, moment)?;
    debug_assert_ne!(canonical_unit.len(), 0);
    if is_date && is_date_unit {
        return Ok(AdapterValue::Date(
            shifted.date().format("%Y-%m-%d").to_string(),
        ));
    }
    let trunc_nanos = (chrono::Timelike::nanosecond(&shifted) / 1_000).saturating_mul(1_000);
    let rounded = chrono::Timelike::with_nanosecond(&shifted, trunc_nanos).ok_or_else(|| {
        ExpressionError::EvaluationError("DATEADD result is out of range".to_string())
    })?;
    let text = format_epoch_timestamp(
        rounded.and_utc().timestamp(),
        chrono::Timelike::nanosecond(&rounded),
    )
    .ok_or_else(|| {
        ExpressionError::EvaluationError("DATEADD result is out of range".to_string())
    })?;
    Ok(AdapterValue::DateTime(text))
}

fn apply_dateadd_moment(
    canonical_unit: &str,
    count: i64,
    moment: chrono::NaiveDateTime,
) -> Result<chrono::NaiveDateTime> {
    debug_assert_ne!(canonical_unit.len(), 0);
    let shifted = match canonical_unit {
        "day" => chrono::Duration::try_days(count).and_then(|dur| moment.checked_add_signed(dur)),
        "week" => chrono::Duration::try_weeks(count).and_then(|dur| moment.checked_add_signed(dur)),
        "hour" => chrono::Duration::try_hours(count).and_then(|dur| moment.checked_add_signed(dur)),
        "minute" => {
            chrono::Duration::try_minutes(count).and_then(|dur| moment.checked_add_signed(dur))
        }
        "second" => {
            chrono::Duration::try_seconds(count).and_then(|dur| moment.checked_add_signed(dur))
        }
        "millisecond" => {
            chrono::Duration::try_milliseconds(count).and_then(|dur| moment.checked_add_signed(dur))
        }
        "microsecond" => moment.checked_add_signed(chrono::Duration::microseconds(count)),
        "nanosecond" => {
            let rounded_nanos = (count / 1_000).saturating_mul(1_000);
            moment.checked_add_signed(chrono::Duration::nanoseconds(rounded_nanos))
        }
        "month" => add_months(moment, count),
        "quarter" => count
            .checked_mul(3)
            .and_then(|months| add_months(moment, months)),
        _ => count
            .checked_mul(12)
            .and_then(|months| add_months(moment, months)),
    };
    debug_assert!(shifted.is_none() || shifted != Some(moment) || count == 0);
    shifted.ok_or_else(|| ExpressionError::EvaluationError("DATEADD result overflowed".to_string()))
}

fn dateadd_interval_values(unit: &str, count: i64, value: AdapterValue) -> Result<AdapterValue> {
    match dateadd_values(unit, count, value)? {
        AdapterValue::Date(text) => Ok(AdapterValue::DateTime(format!("{text} 00:00:00"))),
        other => Ok(other),
    }
}

fn truncate_subday_time(unit: &str, moment: chrono::NaiveDateTime) -> Option<chrono::NaiveTime> {
    let hour = chrono::Timelike::hour(&moment);
    let minute = chrono::Timelike::minute(&moment);
    let second = chrono::Timelike::second(&moment);
    let nanos = chrono::Timelike::nanosecond(&moment);
    debug_assert_ne!(unit.len(), 0);
    debug_assert!(hour < 24);
    match unit {
        "day" => Some(chrono::NaiveTime::MIN),
        "hour" => {
            Some(chrono::NaiveTime::from_hms_opt(hour, 0, 0).unwrap_or(chrono::NaiveTime::MIN))
        }
        "minute" => {
            Some(chrono::NaiveTime::from_hms_opt(hour, minute, 0).unwrap_or(chrono::NaiveTime::MIN))
        }
        "second" => Some(
            chrono::NaiveTime::from_hms_opt(hour, minute, second).unwrap_or(chrono::NaiveTime::MIN),
        ),
        "millisecond" => Some(
            chrono::NaiveTime::from_hms_nano_opt(
                hour,
                minute,
                second,
                (nanos / 1_000_000).saturating_mul(1_000_000),
            )
            .unwrap_or(chrono::NaiveTime::MIN),
        ),
        "microsecond" => Some(
            chrono::NaiveTime::from_hms_nano_opt(
                hour,
                minute,
                second,
                (nanos / 1_000).saturating_mul(1_000),
            )
            .unwrap_or(chrono::NaiveTime::MIN),
        ),
        _ => None,
    }
}
