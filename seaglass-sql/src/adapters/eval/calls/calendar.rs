// Pure date boundary, LAST_DAY, DATE_TRUNC, and STRFTIME helpers.

fn validation_date_boundary(name: &str, value: AdapterValue) -> Result<AdapterValue> {
    let (date, opt_time) = if let AdapterValue::Null = value {
        return Ok(AdapterValue::Null);
    } else if let AdapterValue::Date(text) = value {
        let parsed = parse_validation_date(&text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!("{name} could not parse date '{text}'"))
        })?;
        (parsed, None)
    } else if let AdapterValue::DateTime(text) = value {
        let moment = parse_validation_datetime(&text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!("{name} could not parse datetime '{text}'"))
        })?;
        (moment.date(), Some(moment.time()))
    } else {
        return Err(ExpressionError::TypeMismatch(format!(
            "{name} requires a date or datetime argument"
        )));
    };
    let (boundary_date, should_preserve_time) = compute_boundary_date(name, date)?;
    debug_assert_ne!(name.len(), 0);
    if opt_time.is_none() {
        return Ok(AdapterValue::Date(
            boundary_date.format("%Y-%m-%d").to_string(),
        ));
    }
    let chosen_time = if should_preserve_time {
        opt_time.unwrap_or(chrono::NaiveTime::MIN)
    } else {
        chrono::NaiveTime::MIN
    };
    let moment = boundary_date.and_time(chosen_time).and_utc();
    debug_assert!(opt_time.is_some());
    let text = format_epoch_timestamp(moment.timestamp(), moment.timestamp_subsec_nanos())
        .ok_or_else(|| ExpressionError::EvaluationError(format!("{name} is out of range")))?;
    Ok(AdapterValue::DateTime(text))
}

fn compute_boundary_date(name: &str, date: chrono::NaiveDate) -> Result<(chrono::NaiveDate, bool)> {
    let year = chrono::Datelike::year(&date);
    let month = chrono::Datelike::month(&date);
    let days_from_mon = u64::from(chrono::Datelike::weekday(&date).num_days_from_monday());
    let (resolved, should_preserve_time) = match name {
        "MONTH_START" => (chrono::NaiveDate::from_ymd_opt(year, month, 1), true),
        "MONTH_END" => {
            let next_month_start = if month == 12 {
                year.checked_add(1)
                    .and_then(|next_y| chrono::NaiveDate::from_ymd_opt(next_y, 1, 1))
            } else {
                chrono::NaiveDate::from_ymd_opt(year, month.saturating_add(1), 1)
            };
            (next_month_start.and_then(|first| first.pred_opt()), true)
        }
        "WEEK_START" => (
            date.checked_sub_days(chrono::Days::new(days_from_mon)),
            false,
        ),
        "WEEK_END" => {
            let week_start = date.checked_sub_days(chrono::Days::new(days_from_mon));
            (
                week_start.and_then(|start| start.checked_add_days(chrono::Days::new(6))),
                false,
            )
        }
        "YEAR_START" => (chrono::NaiveDate::from_ymd_opt(year, 1, 1), false),
        "YEAR_END" => (chrono::NaiveDate::from_ymd_opt(year, 12, 31), false),
        "QUARTER_START" => {
            let q_start_month = (month.saturating_sub(1) / 3)
                .saturating_mul(3)
                .saturating_add(1);
            (
                chrono::NaiveDate::from_ymd_opt(year, q_start_month, 1),
                false,
            )
        }
        "QUARTER_END" => {
            let q_next_month = (month.saturating_sub(1) / 3)
                .saturating_mul(3)
                .saturating_add(4);
            let next_start = if q_next_month > 12 {
                year.checked_add(1)
                    .and_then(|next_y| chrono::NaiveDate::from_ymd_opt(next_y, 1, 1))
            } else {
                chrono::NaiveDate::from_ymd_opt(year, q_next_month, 1)
            };
            (next_start.and_then(|first| first.pred_opt()), false)
        }
        _ => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "{name} is not a date boundary helper"
            )))
        }
    };
    let boundary = resolved
        .ok_or_else(|| ExpressionError::EvaluationError(format!("{name} is out of range")))?;
    debug_assert_ne!(name.len(), 0);
    debug_assert!((1..=12).contains(&month));
    Ok((boundary, should_preserve_time))
}

fn calendar_function(
    name: &str,
    temporal: &AdapterValue,
    other: Option<&AdapterValue>,
) -> Result<AdapterValue> {
    let truncation_unit = if name == "DATE_TRUNC" {
        let Some(AdapterValue::String(unit)) = other else {
            return Err(ExpressionError::TypeMismatch(
                "DATE_TRUNC requires a text unit".to_string(),
            ));
        };
        Some(crate::engine::translator::date_trunc_unit(&unit.to_ascii_lowercase())?.canonical)
    } else {
        None
    };
    if matches!(temporal, AdapterValue::Null) || matches!(other, Some(AdapterValue::Null)) {
        return Ok(AdapterValue::Null);
    }
    let (moment, is_date) = parse_calendar_temporal(name, temporal)?;
    let date = moment.date();
    debug_assert_ne!(name.len(), 0);
    match name {
        "LAST_DAY" => {
            let year = chrono::Datelike::year(&date);
            let month = chrono::Datelike::month(&date);
            let next_start = if month == 12 {
                year.checked_add(1)
                    .and_then(|next_y| chrono::NaiveDate::from_ymd_opt(next_y, 1, 1))
            } else {
                chrono::NaiveDate::from_ymd_opt(year, month.saturating_add(1), 1)
            };
            let last = next_start
                .and_then(|first| first.pred_opt())
                .ok_or_else(|| {
                    ExpressionError::EvaluationError(
                        "LAST_DAY is out of the date range".to_string(),
                    )
                })?;
            Ok(AdapterValue::Date(last.format("%Y-%m-%d").to_string()))
        }
        "DAYNAME" => Ok(AdapterValue::String(date.format("%A").to_string())),
        "MONTHNAME" => Ok(AdapterValue::String(date.format("%B").to_string())),
        "ERA" => Ok(AdapterValue::Integer(i64::from(
            chrono::Datelike::year(&date) > 0,
        ))),
        "DATE_TRUNC" => {
            let unit = truncation_unit.ok_or_else(|| {
                ExpressionError::EvaluationError("DATE_TRUNC unit was not validated".to_string())
            })?;
            apply_calendar_date_trunc(name, unit, moment, is_date)
        }
        _ => {
            let Some(AdapterValue::String(raw_pattern)) = other else {
                return Err(ExpressionError::TypeMismatch(format!(
                    "{name} requires a text argument"
                )));
            };
            let pattern = validation_strftime_pattern(raw_pattern);
            let mut formatted = String::new();
            std::fmt::Write::write_fmt(&mut formatted, format_args!("{}", moment.format(&pattern)))
                .map_err(|_| {
                    ExpressionError::EvaluationError(format!(
                        "{name} format '{pattern}' is not valid"
                    ))
                })?;
            Ok(AdapterValue::String(formatted))
        }
    }
}

fn parse_calendar_temporal(
    name: &str,
    temporal: &AdapterValue,
) -> Result<(chrono::NaiveDateTime, bool)> {
    debug_assert_ne!(name.len(), 0);
    if let AdapterValue::Date(text) = temporal {
        let date = parse_validation_date(text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!("{name} could not parse date '{text}'"))
        })?;
        debug_assert_eq!(date.and_time(chrono::NaiveTime::MIN).date(), date);
        return Ok((date.and_time(chrono::NaiveTime::MIN), true));
    }
    if let AdapterValue::DateTime(text) = temporal {
        let moment = parse_validation_datetime(text).ok_or_else(|| {
            ExpressionError::EvaluationError(format!("{name} could not parse datetime '{text}'"))
        })?;
        debug_assert_ne!(text.len(), 0);
        return Ok((moment, false));
    }
    if let AdapterValue::Time(text) = temporal {
        if matches!(name, "STRFTIME" | "DATE_FORMAT" | "TIME_FORMAT" | "TO_CHAR") {
            let time = parse_validation_time(text).ok_or_else(|| {
                ExpressionError::EvaluationError(format!("{name} could not parse time '{text}'"))
            })?;
            let epoch = chrono::DateTime::UNIX_EPOCH.date_naive();
            debug_assert_eq!(chrono::Datelike::year(&epoch), 1970);
            return Ok((epoch.and_time(time), false));
        }
    }
    Err(ExpressionError::TypeMismatch(format!(
        "{name} requires a date or datetime argument"
    )))
}

fn apply_calendar_date_trunc(
    name: &str,
    unit: &str,
    moment: chrono::NaiveDateTime,
    is_date: bool,
) -> Result<AdapterValue> {
    let date = moment.date();
    let year = chrono::Datelike::year(&date);
    let month = chrono::Datelike::month(&date);
    let out_of_range =
        || ExpressionError::EvaluationError("DATE_TRUNC is out of the date range".to_string());
    let span_start = |span_years: i32| -> Result<chrono::NaiveDateTime> {
        let aligned_year = year.saturating_sub(year.rem_euclid(span_years));
        chrono::NaiveDate::from_ymd_opt(aligned_year, 1, 1)
            .map(|d| d.and_time(chrono::NaiveTime::MIN))
            .ok_or_else(out_of_range)
    };
    let truncated = if let Some(subday) = truncate_subday_time(unit, moment) {
        date.and_time(subday)
    } else {
        match unit {
            "millennium" => span_start(1000)?,
            "century" => span_start(100)?,
            "decade" => span_start(10)?,
            "year" => chrono::NaiveDate::from_ymd_opt(year, 1, 1)
                .map(|d| d.and_time(chrono::NaiveTime::MIN))
                .ok_or_else(out_of_range)?,
            "quarter" => {
                let q_month = (chrono::Datelike::month0(&date) / 3)
                    .saturating_mul(3)
                    .saturating_add(1);
                chrono::NaiveDate::from_ymd_opt(year, q_month, 1)
                    .map(|d| d.and_time(chrono::NaiveTime::MIN))
                    .ok_or_else(out_of_range)?
            }
            "month" => chrono::NaiveDate::from_ymd_opt(year, month, 1)
                .map(|d| d.and_time(chrono::NaiveTime::MIN))
                .ok_or_else(out_of_range)?,
            "week" => {
                let days_from_mon =
                    u64::from(chrono::Datelike::weekday(&date).num_days_from_monday());
                date.checked_sub_days(chrono::Days::new(days_from_mon))
                    .map(|d| d.and_time(chrono::NaiveTime::MIN))
                    .ok_or_else(out_of_range)?
            }
            _ => {
                return Err(ExpressionError::UnsupportedOperation(format!(
                    "DATE_TRUNC unit '{unit}' is not supported (expected millennium, century, decade, year, quarter, month, week, day, hour, minute, second, millisecond, or microsecond)"
                )))
            }
        }
    };
    debug_assert_ne!(unit.len(), 0);
    debug_assert_ne!(name.len(), 0);
    if is_date && name != "DATE_TRUNC" && name != "DATETRUNC" {
        return Ok(AdapterValue::Date(
            truncated.date().format("%Y-%m-%d").to_string(),
        ));
    }
    let fmt = if chrono::Timelike::nanosecond(&truncated) == 0 {
        "%Y-%m-%d %H:%M:%S"
    } else {
        "%Y-%m-%d %H:%M:%S%.f"
    };
    Ok(AdapterValue::DateTime(truncated.format(fmt).to_string()))
}
