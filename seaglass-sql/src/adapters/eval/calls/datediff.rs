// Pure DATEDIFF and DATEADD evaluation helpers.

const MICROS_PER_DAY: i64 = 86_400_000_000;
const MICROS_PER_HOUR: i64 = 3_600_000_000;
const MICROS_PER_MINUTE: i64 = 60_000_000;
const MICROS_PER_SECOND: i64 = 1_000_000;
const MICROS_PER_MILLISECOND: i64 = 1_000;
const NANOS_PER_DAY_I128: i128 = 86_400_000_000_000;
const NANOS_PER_SECOND_I128: i128 = 1_000_000_000;
const NANOS_PER_MICRO_I128: i128 = 1_000;
const DAYS_PER_WEEK: i64 = 7;

fn canonical_datediff_unit(raw_unit: &str) -> Result<(&'static str, Option<i64>)> {
    let lowered = raw_unit.to_ascii_lowercase();
    let normalized = match lowered.as_str() {
        "ms" | "msec" => "millisecond",
        "us" | "usec" => "microsecond",
        "sec" | "s" => "second",
        "min" => "minute",
        "hr" | "h" => "hour",
        "yr" | "y" => "year",
        "mon" | "m" => "month",
        "d" => "day",
        "w" => "week",
        other => other.strip_suffix('s').unwrap_or(other),
    };
    let resolved = match normalized {
        "hour" => ("hour", Some(MICROS_PER_HOUR)),
        "minute" => ("minute", Some(MICROS_PER_MINUTE)),
        "second" => ("second", Some(MICROS_PER_SECOND)),
        "millisecond" => ("millisecond", Some(MICROS_PER_MILLISECOND)),
        "microsecond" => ("microsecond", Some(1)),
        "day" => ("day", None),
        "nanosecond" => ("nanosecond", None),
        "week" => ("week", None),
        "month" => ("month", None),
        "quarter" => ("quarter", None),
        "year" => ("year", None),
        other => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "DATEDIFF unit '{other}' is not supported (expected day, week, hour, minute, second, millisecond, microsecond, nanosecond, month, quarter, or year)"
            )))
        }
    };
    debug_assert_ne!(resolved.0.len(), 0);
    debug_assert!(resolved.1.is_none_or(|unit_micros| unit_micros > 0));
    Ok(resolved)
}

fn datediff_operand_datetime(value: &AdapterValue) -> Result<Option<chrono::NaiveDateTime>> {
    if let AdapterValue::Null = value {
        return Ok(None);
    }
    if let AdapterValue::Date(text) = value {
        let parsed = parse_validation_date(text)
            .map(|date| date.and_time(chrono::NaiveTime::MIN))
            .ok_or_else(|| {
                ExpressionError::EvaluationError(format!("DATEDIFF could not parse date '{text}'"))
            })?;
        debug_assert_eq!(parsed.time(), chrono::NaiveTime::MIN);
        return Ok(Some(parsed));
    }
    if let AdapterValue::DateTime(text) = value {
        let parsed = parse_validation_datetime(text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!("DATEDIFF could not parse datetime '{text}'"))
        })?;
        debug_assert_ne!(text.len(), 0);
        return Ok(Some(parsed));
    }
    Err(ExpressionError::TypeMismatch(
        "DATEDIFF requires date or datetime arguments".to_string(),
    ))
}

fn moment_epoch_micros(moment: chrono::NaiveDateTime) -> Result<i64> {
    let subsec_micros = i64::from(chrono::Timelike::nanosecond(&moment) / 1_000);
    moment
        .and_utc()
        .timestamp()
        .checked_mul(MICROS_PER_SECOND)
        .and_then(|secs_micros| secs_micros.checked_add(subsec_micros))
        .ok_or_else(|| ExpressionError::EvaluationError("DATEDIFF result overflowed".to_string()))
}

fn moment_epoch_nanos(moment: chrono::NaiveDateTime) -> Result<i64> {
    let subsec_nanos = i64::from(chrono::Timelike::nanosecond(&moment));
    moment
        .and_utc()
        .timestamp()
        .checked_mul(1_000_000_000)
        .and_then(|secs_nanos| secs_nanos.checked_add(subsec_nanos))
        .ok_or_else(|| ExpressionError::EvaluationError("DATEDIFF result overflowed".to_string()))
}

/// DATEDIFF between two evaluated temporal values, mirroring the native translator.
fn datediff_values(unit: &str, start: &AdapterValue, end: &AdapterValue) -> Result<AdapterValue> {
    let (start_opt, end_opt) = (
        datediff_operand_datetime(start)?,
        datediff_operand_datetime(end)?,
    );
    let (canonical_unit, per_micro_opt) = canonical_datediff_unit(unit)?;
    debug_assert_ne!(canonical_unit.len(), 0);
    let (Some(start_moment), Some(end_moment)) = (start_opt, end_opt) else {
        return Ok(AdapterValue::Null);
    };
    let start_micros = moment_epoch_micros(start_moment)?;
    let end_micros = moment_epoch_micros(end_moment)?;
    let diff_value = if let Some(per_micro) = per_micro_opt {
        debug_assert!(per_micro > 0);
        end_micros
            .div_euclid(per_micro)
            .saturating_sub(start_micros.div_euclid(per_micro))
    } else {
        datediff_calendar_or_day(
            canonical_unit,
            start_moment,
            end_moment,
            end_micros.saturating_sub(start_micros),
        )?
    };
    Ok(AdapterValue::Integer(diff_value))
}

fn datediff_calendar_or_day(
    canonical_unit: &str,
    start_moment: chrono::NaiveDateTime,
    end_moment: chrono::NaiveDateTime,
    elapsed_micros: i64,
) -> Result<i64> {
    debug_assert_ne!(canonical_unit.len(), 0);
    debug_assert!(DAYS_PER_WEEK > 0);
    let calendar_index = |moment: chrono::NaiveDateTime, per_year: i64, part: i64| -> i64 {
        i64::from(chrono::Datelike::year(&moment))
            .saturating_mul(per_year)
            .saturating_add(part)
    };
    match canonical_unit {
        "day" => Ok(elapsed_micros / MICROS_PER_DAY),
        "nanosecond" => {
            Ok(moment_epoch_nanos(end_moment)?.saturating_sub(moment_epoch_nanos(start_moment)?))
        }
        "week" => {
            let monday_start = start_moment.date()
                - chrono::Days::new(u64::from(
                    chrono::Datelike::weekday(&start_moment).num_days_from_monday(),
                ));
            let monday_end = end_moment.date()
                - chrono::Days::new(u64::from(
                    chrono::Datelike::weekday(&end_moment).num_days_from_monday(),
                ));
            Ok((monday_end - monday_start).num_days() / DAYS_PER_WEEK)
        }
        "month" => {
            let end_idx = calendar_index(
                end_moment,
                12,
                i64::from(chrono::Datelike::month(&end_moment)),
            );
            let start_idx = calendar_index(
                start_moment,
                12,
                i64::from(chrono::Datelike::month(&start_moment)),
            );
            Ok(end_idx.saturating_sub(start_idx))
        }
        "quarter" => {
            let end_q = i64::from((chrono::Datelike::month0(&end_moment) / 3).saturating_add(1));
            let start_q =
                i64::from((chrono::Datelike::month0(&start_moment) / 3).saturating_add(1));
            Ok(
                calendar_index(end_moment, 4, end_q).saturating_sub(calendar_index(
                    start_moment,
                    4,
                    start_q,
                )),
            )
        }
        _ => Ok(i64::from(chrono::Datelike::year(&end_moment))
            .saturating_sub(i64::from(chrono::Datelike::year(&start_moment)))),
    }
}
