// Pure TIME_BUCKET, date boundary, LAST_DAY, DATE_TRUNC, and STRFTIME helpers.

const DEFAULT_BUCKET_ORIGIN_MONTHS: i64 = 360;
const DEFAULT_BUCKET_ORIGIN_MICROS: i64 = 10_959 * 86_400_000_000;

fn accumulate_time_bucket_width(parts: &[(String, i64)]) -> Result<(i64, i64)> {
    let mut total_months: i64 = 0;
    let mut total_micros: i64 = 0;
    let overflow =
        || ExpressionError::UnsupportedOperation("TIME_BUCKET width is too large".to_string());
    for (unit, amount) in parts {
        match unit.as_str() {
            "year" => {
                total_months = total_months
                    .checked_add(amount.checked_mul(12).ok_or_else(overflow)?)
                    .ok_or_else(overflow)?;
            }
            "month" => {
                total_months = total_months.checked_add(*amount).ok_or_else(overflow)?;
            }
            "week" => {
                let week_micros = amount
                    .checked_mul(7 * 86_400_000_000)
                    .ok_or_else(overflow)?;
                total_micros = total_micros.checked_add(week_micros).ok_or_else(overflow)?;
            }
            "day" => {
                let day_micros = amount.checked_mul(86_400_000_000).ok_or_else(overflow)?;
                total_micros = total_micros.checked_add(day_micros).ok_or_else(overflow)?;
            }
            "hour" => {
                let hour_micros = amount.checked_mul(3_600_000_000).ok_or_else(overflow)?;
                total_micros = total_micros.checked_add(hour_micros).ok_or_else(overflow)?;
            }
            "minute" => {
                let min_micros = amount.checked_mul(60_000_000).ok_or_else(overflow)?;
                total_micros = total_micros.checked_add(min_micros).ok_or_else(overflow)?;
            }
            "second" => {
                let sec_micros = amount.checked_mul(1_000_000).ok_or_else(overflow)?;
                total_micros = total_micros.checked_add(sec_micros).ok_or_else(overflow)?;
            }
            _ => {
                return Err(ExpressionError::UnsupportedOperation(format!(
                    "TIME_BUCKET width unit '{unit}' is not supported"
                )));
            }
        }
    }
    if total_months > 0 && total_micros > 0 {
        return Err(ExpressionError::UnsupportedOperation(
            "TIME_BUCKET month widths cannot have day or time components".to_string(),
        ));
    }
    if total_months <= 0 && total_micros <= 0 {
        return Err(ExpressionError::UnsupportedOperation(
            "TIME_BUCKET period must be greater than 0".to_string(),
        ));
    }
    debug_assert!(total_months > 0 || total_micros > 0);
    debug_assert!(!(total_months > 0 && total_micros > 0));
    Ok((total_months, total_micros))
}

fn parse_bucket_origin(origin: Option<AdapterValue>) -> Result<Option<chrono::NaiveDateTime>> {
    match origin {
        None | Some(AdapterValue::Null) => Ok(None),
        Some(AdapterValue::Date(text)) => {
            let date = parse_validation_date(&text).ok_or_else(|| {
                ExpressionError::EvaluationError(format!(
                    "TIME_BUCKET could not parse origin '{text}'"
                ))
            })?;
            Ok(Some(date.and_time(chrono::NaiveTime::MIN)))
        }
        Some(AdapterValue::DateTime(text)) => {
            let moment = parse_validation_datetime(&text).ok_or_else(|| {
                ExpressionError::EvaluationError(format!(
                    "TIME_BUCKET could not parse origin '{text}'"
                ))
            })?;
            Ok(Some(moment))
        }
        Some(_) => Err(ExpressionError::TypeMismatch(
            "TIME_BUCKET origin must be a DATE or TIMESTAMP".to_string(),
        )),
    }
}

fn validation_time_bucket(
    parts: &[(String, i64)],
    value: AdapterValue,
    origin: Option<AdapterValue>,
) -> Result<AdapterValue> {
    let (months_width, micros_width) = accumulate_time_bucket_width(parts)?;
    let (moment, is_date) = if let AdapterValue::Null = value {
        return Ok(AdapterValue::Null);
    } else if let AdapterValue::Date(text) = value {
        let date = parse_validation_date(&text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!("TIME_BUCKET could not parse date '{text}'"))
        })?;
        (date.and_time(chrono::NaiveTime::MIN), true)
    } else if let AdapterValue::DateTime(text) = value {
        let parsed = parse_validation_datetime(&text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!(
                "TIME_BUCKET could not parse datetime '{text}'"
            ))
        })?;
        (parsed, false)
    } else {
        return Err(ExpressionError::TypeMismatch(
            "TIME_BUCKET requires a DATE or TIMESTAMP input".to_string(),
        ));
    };
    let origin_moment = parse_bucket_origin(origin)?;
    if months_width > 0 {
        return bucket_by_months(moment, origin_moment, months_width, is_date);
    }
    debug_assert!(micros_width > 0);
    let origin_micros = origin_moment.map_or(DEFAULT_BUCKET_ORIGIN_MICROS, |orig| {
        orig.and_utc().timestamp_micros()
    });
    let value_micros = moment.and_utc().timestamp_micros();
    let bucket_micros = value_micros
        .saturating_sub(origin_micros)
        .div_euclid(micros_width)
        .saturating_mul(micros_width)
        .saturating_add(origin_micros);
    let shifted = chrono::TimeZone::timestamp_micros(&chrono::Utc, bucket_micros)
        .single()
        .map(|dt| dt.naive_utc())
        .ok_or_else(|| {
            ExpressionError::EvaluationError("TIME_BUCKET is out of range".to_string())
        })?;
    debug_assert!(micros_width > 0);
    if is_date {
        Ok(AdapterValue::Date(
            shifted.date().format("%Y-%m-%d").to_string(),
        ))
    } else {
        Ok(AdapterValue::DateTime(
            shifted.format("%Y-%m-%d %H:%M:%S%.6f").to_string(),
        ))
    }
}

fn bucket_by_months(
    moment: chrono::NaiveDateTime,
    origin_moment: Option<chrono::NaiveDateTime>,
    months_width: i64,
    is_date: bool,
) -> Result<AdapterValue> {
    debug_assert!(months_width > 0);
    let to_epoch_months = |dt: chrono::NaiveDateTime| -> i64 {
        i64::from(chrono::Datelike::year(&dt).saturating_sub(1970))
            .saturating_mul(12)
            .saturating_add(i64::from(chrono::Datelike::month(&dt)).saturating_sub(1))
    };
    let origin_months = origin_moment.map_or(DEFAULT_BUCKET_ORIGIN_MONTHS, to_epoch_months);
    let value_months = to_epoch_months(moment);
    let bucket_months = value_months
        .saturating_sub(origin_months)
        .div_euclid(months_width)
        .saturating_mul(months_width)
        .saturating_add(origin_months);
    let year_i64 = 1970_i64.saturating_add(bucket_months.div_euclid(12));
    let month_u32 = u32::try_from(bucket_months.rem_euclid(12).saturating_add(1))
        .map_err(|_| ExpressionError::EvaluationError("TIME_BUCKET is out of range".to_string()))?;
    let year_i32 = i32::try_from(year_i64)
        .map_err(|_| ExpressionError::EvaluationError("TIME_BUCKET is out of range".to_string()))?;
    debug_assert!((1..=12).contains(&month_u32));
    let date = chrono::NaiveDate::from_ymd_opt(year_i32, month_u32, 1).ok_or_else(|| {
        ExpressionError::EvaluationError("TIME_BUCKET is out of range".to_string())
    })?;
    if is_date {
        Ok(AdapterValue::Date(date.format("%Y-%m-%d").to_string()))
    } else {
        Ok(AdapterValue::DateTime(
            date.format("%Y-%m-%d 00:00:00").to_string(),
        ))
    }
}
