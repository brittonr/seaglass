fn format_float_like_polars(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    // Native expands values from 1e-5 up to 1e-4 to decimal text; Rust's
    // shortest form switches to scientific notation there (1e-5).
    if value != 0.0 && value.abs() >= 1e-5 && value.abs() < 1e-4 {
        return format!("{value}");
    }
    let text = format!("{value:?}");
    if let Some((mantissa, exponent)) = text.split_once('e') {
        if !exponent.starts_with(['+', '-']) {
            return format!("{mantissa}e+{exponent}");
        }
    }
    text
}

fn evaluate_substring_values(
    input: AdapterValue,
    start: AdapterValue,
    length: Option<AdapterValue>,
) -> Result<AdapterValue> {
    match (input, start, length) {
        (AdapterValue::String(text), AdapterValue::Integer(start), length) => {
            let length = match length {
                None => None,
                Some(AdapterValue::Integer(length)) => Some(length),
                Some(AdapterValue::Null) => return Ok(AdapterValue::Null),
                Some(_) => return Err(ExpressionError::TypeMismatch(
                    "SUBSTRING length must be an integer".to_string(),
                )),
            };
            if length.is_some_and(|length| length <= 0) {
                return Ok(AdapterValue::String(String::new()));
            }
            // The absolute position is one-based from the requested end.
            // Checked subtraction/conversion also handles zero and i64::MIN.
            let Some(index) = start.unsigned_abs().checked_sub(1)
                .and_then(|index| usize::try_from(index).ok())
                .filter(|index| *index < text.len()) else {
                return Ok(AdapterValue::String(String::new()));
            };
            let begin = if start > 0 {
                text.char_indices().nth(index)
            } else {
                text.char_indices().rev().nth(index)
            };
            let Some((begin, _)) = begin else {
                return Ok(AdapterValue::String(String::new()));
            };
            let suffix = text.get(begin..).ok_or_else(|| ExpressionError::EvaluationError(
                "SUBSTRING character offset is not a UTF-8 boundary".to_string(),
            ))?;
            Ok(AdapterValue::String(match length {
                None => suffix.to_owned(),
                Some(length) => {
                    let end = suffix.char_indices()
                        .nth(usize::try_from(length - 1).unwrap_or(usize::MAX))
                        .map_or(suffix.len(), |(byte, character)| byte + character.len_utf8());
                    suffix[..end].to_owned()
                }
            }))
        }
        (AdapterValue::Null, AdapterValue::Integer(_) | AdapterValue::Null,
            None | Some(AdapterValue::Integer(_) | AdapterValue::Null))
        | (AdapterValue::String(_), AdapterValue::Null,
            None | Some(AdapterValue::Integer(_) | AdapterValue::Null)) => Ok(AdapterValue::Null),
        _ => Err(ExpressionError::TypeMismatch(
            "SUBSTRING requires a string, integer start and optional integer length".to_string(),
        )),
    }
}

/// Parse a date with the layouts the translator's `to_date` inference accepts:
/// year-first ISO, year-first slashed, and day-first slashed/dashed. A month-first
/// slashed value such as `03/25/2024` stays invalid, as it does in the translator.
fn parse_date_with_auto_layout(text: &str) -> Option<chrono::NaiveDate> {
    const YEAR_FIRST: [&str; 3] = ["%Y-%m-%d", "%Y/%m/%d", "%Y.%m.%d"];
    const DAY_FIRST: [&str; 3] = ["%d-%m-%Y", "%d/%m/%Y", "%d.%m.%Y"];
    // The translator picks year-first only when the first component is a four-digit year;
    // `01/02/24` and `24/01/02` both read day-first, so `%Y/%m/%d` must not win by order.
    let first_len = text
        .split(['/', '-', '.'])
        .next()
        .map_or(0, str::len);
    let layouts: [&[&str]; 2] = if first_len == 4 {
        [&YEAR_FIRST, &DAY_FIRST]
    } else {
        [&DAY_FIRST, &YEAR_FIRST]
    };
    layouts
        .iter()
        .flat_map(|layouts| layouts.iter())
        .find_map(|format| chrono::NaiveDate::parse_from_str(text, format).ok())
}

fn parse_time_with_fraction(text: &str) -> Option<chrono::NaiveTime> {
    ["%H:%M:%S", "%H:%M:%S%.f", "%H:%M"]
        .iter()
        .find_map(|format| chrono::NaiveTime::parse_from_str(text, format).ok())
}

/// Parse a timestamp with the layouts the translator's `to_datetime` inference accepts:
/// a date in any of the auto-inferred layouts, a space or `T` separator, and whole or
/// fractional seconds. A date without a time is midnight.
/// Drop a trailing `Z`, `+HH`, `-HH`, or `+HH:MM` offset, which a naive
/// timestamp cast keeps as wall time (matching the translator).
pub(super) fn timestamp_text_without_offset(text: &str) -> &str {
    let text = text.trim();
    if text.ends_with(['Z', 'z']) {
        return &text[..text.len() - 1];
    }
    let Some(position) = text.rfind(['+', '-']) else {
        return text;
    };
    // A time-only string such as `12:00:00+02` has a short prefix; a date's
    // dashes are not offsets because the prefix has no time separator.
    if position <= 10 && !text[..position].contains(':') {
        return text;
    }
    let suffix = &text[position + 1..];
    let two = |bytes: &[u8]| bytes.len() == 2 && bytes.iter().all(u8::is_ascii_digit);
    let bytes = suffix.as_bytes();
    let valid = two(bytes)
        || (bytes.len() == 5 && two(&bytes[..2]) && bytes[2] == b':' && two(&bytes[3..]));
    if valid {
        &text[..position]
    } else {
        text
    }
}

fn parse_datetime_with_auto_layout(text: &str) -> Option<chrono::NaiveDateTime> {
    use chrono::Timelike;
    let Some(index) = text.find(['T', ' ']) else {
        return parse_date_with_auto_layout(text).and_then(|date| date.and_hms_opt(0, 0, 0));
    };
    let date = parse_date_with_auto_layout(&text[..index])?;
    let time = parse_time_with_fraction(&text[index + 1..])?;
    let value = date.and_time(time);
    // Chrono represents `23:59:60` as a leap-second flag on the final nanosecond of the
    // second; the translator/Polars rolls it into the next day, so normalize to that value.
    // Use checked addition so a leap second at the representable maximum reports a parse
    // failure instead of panicking while normalizing.
    if time.nanosecond() >= 1_000_000_000 {
        return value.checked_add_signed(chrono::TimeDelta::seconds(1));
    }
    Some(value)
}

fn parse_adapter_datetime(text: &str) -> Option<chrono::NaiveDateTime> {
    parse_datetime_with_auto_layout(text).or_else(|| {
        chrono::DateTime::parse_from_rfc3339(text)
            .ok()
            .map(|value| value.naive_local())
    })
}

fn cast_to_float(value: AdapterValue, single_precision: bool) -> AdapterValue {
    let narrow = |value: f64| {
        if single_precision {
            f64::from(value as f32)
        } else {
            value
        }
    };
    let from_integer = |value: i64| {
        if single_precision { f64::from(value as f32) } else { value as f64 }
    };
    match value {
        AdapterValue::Integer(value) => AdapterValue::Float(from_integer(value)),
        AdapterValue::Unsigned(value) => AdapterValue::Float(if single_precision { f64::from(value as f32) } else { value as f64 }),
        AdapterValue::Unsigned128(value) => AdapterValue::Float(if single_precision { f64::from(value as f32) } else { value as f64 }),
        AdapterValue::Float(value) => AdapterValue::Float(narrow(value)),
        AdapterValue::Boolean(value) => AdapterValue::Float(if value { 1.0 } else { 0.0 }),
        AdapterValue::Date(text) => parse_date_with_auto_layout(&text)
            .map(|date| AdapterValue::Float(from_integer(days_since_epoch(date))))
            .unwrap_or(AdapterValue::Null),
        AdapterValue::DateTime(text) => parse_adapter_datetime(&text)
            .map(|value| {
                AdapterValue::Float(from_integer(value.and_utc().timestamp_micros()))
            })
            .unwrap_or(AdapterValue::Null),
        AdapterValue::Time(text) => parse_validation_time(&text)
            .map(|time| {
                use chrono::Timelike;
                let nanos = i64::from(time.num_seconds_from_midnight()) * 1_000_000_000 + i64::from(time.nanosecond());
                AdapterValue::Float(from_integer(nanos))
            })
            .unwrap_or(AdapterValue::Null),
        AdapterValue::String(value) => {
            let text = value.trim();
            let number = if single_precision {
                text.parse::<f32>().map(f64::from)
            } else {
                text.parse::<f64>()
            };
            number.map(AdapterValue::Float).unwrap_or(AdapterValue::Null)
        }
        AdapterValue::Null | AdapterValue::Struct(_) | AdapterValue::List(_) => AdapterValue::Null,
    }
}

fn days_since_epoch(date: chrono::NaiveDate) -> i64 {
    date.signed_duration_since(
        chrono::NaiveDate::from_ymd_opt(1970, 1, 1).expect("1970-01-01 is a valid date"),
    )
    .num_days()
}

/// Parse integer-cast text exactly, including decimal/scientific rounding, like native SQL.
fn parse_integer_text(text: &str) -> Option<i64> {
    let text = text.trim();
    if let Ok(value) = text.parse::<i64>() {
        return Some(value);
    }
    crate::adapters::parse_integer_text(text).and_then(|value| i64::try_from(value).ok())
}

fn unsigned_integer_cast_value(value: u128, data_type: &sqlparser::ast::DataType) -> AdapterValue {
    i64::try_from(value)
        .map(|value| signed_integer_cast_value(value, data_type))
        .unwrap_or(AdapterValue::Null)
}

fn signed_integer_cast_value(value: i64, data_type: &sqlparser::ast::DataType) -> AdapterValue {
    use sqlparser::ast::DataType;
    let in_range = match data_type {
        DataType::TinyInt(_) => i8::try_from(value).is_ok(),
        DataType::SmallInt(_) => i32::try_from(value).is_ok(),
        DataType::Int(_) | DataType::Integer(_) | DataType::BigInt(_) => true,
        _ => false,
    };
    if in_range { AdapterValue::Integer(value) } else { AdapterValue::Null }
}

fn is_ubigint_cast_target(data_type: &sqlparser::ast::DataType) -> bool {
    use sqlparser::ast::DataType;
    matches!(data_type, DataType::UnsignedBigInt(_))
        || matches!(data_type, DataType::Custom(name, modifiers)
            if modifiers.is_empty() && name.0.len() == 1
                && name.0.first().is_some_and(|name| name.value.eq_ignore_ascii_case("UBIGINT")))
}

/// Native numeric truncation and exact rounded text, with NULL for range failures.
fn cast_to_ubigint(value: AdapterValue) -> Result<AdapterValue> {
    let number = match value {
        AdapterValue::Integer(value) => u64::try_from(value).ok(),
        AdapterValue::Unsigned(value) => Some(value),
        AdapterValue::Unsigned128(value) => u64::try_from(value).ok(),
        AdapterValue::Float(value) => {
            // Truncate before checking the range: native casts -0.5 to zero.
            let truncated = value.trunc();
            // u64::MAX rounds up to 2^64 as f64: the exclusive conversion limit.
            if (0.0..u64::MAX as f64).contains(&truncated) {
                Some(truncated as u64)
            } else {
                None
            }
        }
        AdapterValue::Boolean(value) => Some(u64::from(value)),
        AdapterValue::String(value) => crate::adapters::parse_integer_text(&value)
            .and_then(|value| u64::try_from(value).ok()),
        value @ (AdapterValue::Date(_) | AdapterValue::DateTime(_) | AdapterValue::Time(_)) => {
            match cast_adapter_value(value, &sqlparser::ast::DataType::BigInt(None))? {
                AdapterValue::Integer(value) => u64::try_from(value).ok(),
                _ => None,
            }
        }
        AdapterValue::Null => None,
        AdapterValue::List(_) | AdapterValue::Struct(_) => return Err(ExpressionError::UnsupportedOperation(
            "CAST from a collection to UBIGINT is not supported".to_string(),
        )),
    };
    Ok(number.map_or(AdapterValue::Null, AdapterValue::Unsigned))
}

fn cast_adapter_value(
    value: AdapterValue,
    data_type: &sqlparser::ast::DataType,
) -> Result<AdapterValue> {
    use sqlparser::ast::DataType;
    match data_type {
        DataType::Int(_)
        | DataType::Integer(_)
        | DataType::BigInt(_)
        | DataType::SmallInt(_)
        | DataType::TinyInt(_) => match value {
            AdapterValue::Integer(value) => Ok(signed_integer_cast_value(value, data_type)),
            AdapterValue::Unsigned(value) => Ok(unsigned_integer_cast_value(u128::from(value), data_type)),
            AdapterValue::Unsigned128(value) => Ok(unsigned_integer_cast_value(value, data_type)),
            AdapterValue::Float(value)
                if value.is_finite()
                    && value >= i64::MIN as f64
                    && value < i64::MAX as f64 =>
            {
                Ok(signed_integer_cast_value(value.trunc() as i64, data_type))
            }
            AdapterValue::Boolean(value) => Ok(AdapterValue::Integer(i64::from(value))),
            AdapterValue::Date(text) => Ok(parse_date_with_auto_layout(&text)
                .map(|date| signed_integer_cast_value(days_since_epoch(date), data_type))
                .unwrap_or(AdapterValue::Null)),
            AdapterValue::DateTime(text) => Ok(parse_adapter_datetime(&text)
                .map(|value| signed_integer_cast_value(value.and_utc().timestamp_micros(), data_type))
                .unwrap_or(AdapterValue::Null)),
            AdapterValue::Time(text) => Ok(parse_validation_time(&text)
                .map(|time| {
                    use chrono::Timelike;
                    signed_integer_cast_value(
                        i64::from(time.num_seconds_from_midnight()) * 1_000_000_000 + i64::from(time.nanosecond()),
                        data_type,
                    )
                })
                .unwrap_or(AdapterValue::Null)),
            AdapterValue::String(value) => Ok(parse_integer_text(&value)
                .map(|value| signed_integer_cast_value(value, data_type))
                .unwrap_or(AdapterValue::Null)),
            _ => Ok(AdapterValue::Null),
        },
        target if is_ubigint_cast_target(target) => cast_to_ubigint(value),
        DataType::Float(_) | DataType::Real => Ok(cast_to_float(value, true)),
        DataType::Double | DataType::DoublePrecision => Ok(cast_to_float(value, false)),
        DataType::Date => match value {
            AdapterValue::Null => Ok(AdapterValue::Null),
            AdapterValue::Date(text) => parse_date_with_auto_layout(&text)
                .map(|date| AdapterValue::Date(date.format("%Y-%m-%d").to_string()))
                .ok_or_else(|| {
                    ExpressionError::EvaluationError("Invalid date format: one or more values do not match the requested Date or Datetime format".to_string())
                }),
            AdapterValue::DateTime(text) => parse_adapter_datetime(&text)
                .map(|value| AdapterValue::Date(value.date().format("%Y-%m-%d").to_string()))
                .ok_or_else(|| {
                    ExpressionError::EvaluationError("Invalid date format: one or more values do not match the requested Date or Datetime format".to_string())
                }),
            // A complete ISO timestamp casts to its date, as in the SQL translator.
            AdapterValue::String(text) => {
                let text = timestamp_text_without_offset(&text);
                parse_date_with_auto_layout(crate::adapters::iso_timestamp_date(text).unwrap_or(text))
                    .map(|date| AdapterValue::Date(date.format("%Y-%m-%d").to_string()))
                    .ok_or_else(|| {
                        ExpressionError::EvaluationError("Invalid date format: one or more values do not match the requested Date or Datetime format".to_string())
                    })
            }
            _ => Err(ExpressionError::TypeMismatch(
                "CAST to DATE requires a date, datetime, or text value".to_string(),
            )),
        },
        DataType::Datetime(_) | DataType::Timestamp(_, _) => match value {
            AdapterValue::Null => Ok(AdapterValue::Null),
            AdapterValue::DateTime(text) => parse_adapter_datetime(&text)
                .map(|value| {
                    AdapterValue::DateTime(value.format("%Y-%m-%d %H:%M:%S%.6f").to_string())
                })
                .ok_or_else(|| {
                    ExpressionError::EvaluationError("Invalid date format: one or more values do not match the requested Date or Datetime format".to_string())
                }),
            AdapterValue::Date(text) => chrono::NaiveDate::parse_from_str(&text, "%Y-%m-%d")
                .map(|date| {
                    date.and_hms_opt(0, 0, 0)
                        .map(|value| {
                            AdapterValue::DateTime(
                                value.format("%Y-%m-%d %H:%M:%S%.6f").to_string(),
                            )
                        })
                        .unwrap_or(AdapterValue::Null)
                })
                .map_err(|_| {
                    ExpressionError::EvaluationError("Invalid date format: one or more values do not match the requested Date or Datetime format".to_string())
                }),
            AdapterValue::String(text) => {
                let text = timestamp_text_without_offset(&text);
                parse_datetime_with_auto_layout(text)
                    .map(|value| {
                        AdapterValue::DateTime(value.format("%Y-%m-%d %H:%M:%S%.6f").to_string())
                    })
                    .ok_or_else(|| {
                        ExpressionError::EvaluationError("Invalid date format: one or more values do not match the requested Date or Datetime format".to_string())
                    })
            }
            _ => Err(ExpressionError::TypeMismatch(
                "CAST to DATETIME requires a date, datetime, or text value".to_string(),
            )),
        },
        DataType::Time(_, _) => match value {
            AdapterValue::Null => Ok(AdapterValue::Null),
            AdapterValue::Time(text) => Ok(AdapterValue::Time(text)),
            AdapterValue::String(text) => {
                let text = timestamp_text_without_offset(&text);
                parse_validation_time(text)
                    .or_else(|| parse_datetime_with_auto_layout(text).map(|value| value.time()))
                    .map(|time| AdapterValue::Time(validation_time_text(time)))
                    .ok_or_else(|| ExpressionError::EvaluationError("Invalid date format: one or more values do not match the requested Date or Datetime format".to_string()))
            }
            AdapterValue::DateTime(text) => parse_adapter_datetime(&text)
                .map(|value| AdapterValue::Time(validation_time_text(value.time())))
                .ok_or_else(|| ExpressionError::EvaluationError("Invalid date format: one or more values do not match the requested Date or Datetime format".to_string())),
            _ => Err(ExpressionError::TypeMismatch(
                "CAST to TIME requires a time, datetime, or text value".to_string(),
            )),
        },
        DataType::Boolean | DataType::Bool => match value {
            AdapterValue::Null => Ok(AdapterValue::Null),
            AdapterValue::Boolean(value) => Ok(AdapterValue::Boolean(value)),
            AdapterValue::Integer(value) => Ok(AdapterValue::Boolean(value != 0)),
            AdapterValue::Unsigned(value) => Ok(AdapterValue::Boolean(value != 0)),
            AdapterValue::Unsigned128(value) => Ok(AdapterValue::Boolean(value != 0)),
            AdapterValue::Float(value) => Ok(AdapterValue::Boolean(value != 0.0)),
            AdapterValue::String(text) => {
                let text = text.trim();
                Ok(if ["true", "yes", "1", "y", "t"].iter().any(|word| text.eq_ignore_ascii_case(word)) {
                    AdapterValue::Boolean(true)
                } else if ["false", "no", "0", "n", "f"].iter().any(|word| text.eq_ignore_ascii_case(word)) {
                    AdapterValue::Boolean(false)
                } else {
                    AdapterValue::Null
                })
            },
            _ => Err(ExpressionError::UnsupportedOperation(
                "CAST to BOOLEAN is not supported from this value in validation".to_string(),
            )),
        },
        DataType::Blob(_) => match value {
            AdapterValue::String(text) => Ok(AdapterValue::String(text)),
            AdapterValue::Null => Ok(AdapterValue::Null),
            _ => Err(ExpressionError::TypeMismatch(
                "CAST to BLOB requires a text value".to_string(),
            )),
        },
        DataType::Varchar(_)
        | DataType::Char(_)
        | DataType::Text
        | DataType::String(_) => Ok(AdapterValue::String(crate::character_cast::apply_character_cast_bounds(match value {
            AdapterValue::Boolean(value) => value.to_string(),
            AdapterValue::Integer(value) => value.to_string(),
            AdapterValue::Unsigned(value) => value.to_string(),
            AdapterValue::Unsigned128(value) => value.to_string(),
            AdapterValue::Float(value) => format_float_like_polars(value),
            AdapterValue::String(value) => value,
            AdapterValue::Date(value) => parse_date_with_auto_layout(&value)
                .map(|date| date.format("%Y-%m-%d").to_string())
                .ok_or_else(|| {
                    ExpressionError::EvaluationError(format!(
                        "CAST to VARCHAR failed for '{value}'"
                    ))
                })?,
            AdapterValue::Time(value) => parse_validation_time(&value)
                .map(validation_time_text)
                .ok_or_else(|| ExpressionError::EvaluationError(format!("CAST to VARCHAR failed for '{value}'")))?,
            AdapterValue::Struct(values) => adapter_struct_text(&values),
            AdapterValue::DateTime(value) => parse_adapter_datetime(&value)
                .map(|value| value.format("%Y-%m-%d %H:%M:%S%.6f").to_string())
                .ok_or_else(|| {
                    ExpressionError::EvaluationError(format!(
                        "CAST to VARCHAR failed for '{value}'"
                    ))
                })?,
            AdapterValue::List(_) => adapter_list_text(&value)?,
            AdapterValue::Null => {
                crate::character_cast::character_cast_bounds(data_type)?;
                return Ok(AdapterValue::Null);
            }
        }, data_type)?)),
        DataType::Array(sqlparser::ast::ArrayElemTypeDef::SquareBracket(inner))
        | DataType::Array(sqlparser::ast::ArrayElemTypeDef::AngleBracket(inner)) => {
            // Validate the element target even for NULL or empty arrays.
            cast_adapter_value(AdapterValue::Null, inner)?;
            match value {
                AdapterValue::Null => Ok(AdapterValue::Null),
                AdapterValue::List(values) => {
                    let mut output = Vec::with_capacity(values.len());
                    let unsigned_elements = is_ubigint_cast_target(inner);
                    for value in values {
                        if unsigned_elements {
                            // Native list casts parse element text directly, without scalar rounding/trim.
                            if let AdapterValue::String(text) = value {
                                output.push(text.parse::<u64>().ok().map_or(AdapterValue::Null, AdapterValue::Unsigned));
                                continue;
                            }
                        }
                        output.push(cast_adapter_value(value, inner)?);
                    }
                    Ok(AdapterValue::List(output))
                }
                _ => Err(ExpressionError::TypeMismatch(
                    "CAST to an array requires a list value".to_string(),
                )),
            }
        },
        other => Err(ExpressionError::UnsupportedOperation(format!(
            "CAST to {other:?} is not supported in validation"
        ))),
    }
}

fn evaluate_rounding_expr(
    expr: &sqlparser::ast::Expr,
    field: &sqlparser::ast::DateTimeField,
    row_data: &HashMap<String, AdapterValue>,
    context: Option<&ValidationContext>,
    depth: u32,
    floor: bool,
) -> Result<AdapterValue> {
    if !matches!(field, sqlparser::ast::DateTimeField::NoDateTime) {
        return Err(ExpressionError::UnsupportedOperation(
            "date/time rounding variants are not supported in validation".to_string(),
        ));
    }
    let value = ValidationEvaluator::evaluate_with_context_at_depth(
        expr, row_data, context, depth,
    )?;
    match value {
        AdapterValue::Integer(value) => Ok(AdapterValue::Integer(value)),
        AdapterValue::Unsigned(value) => Ok(AdapterValue::Unsigned(value)),
        AdapterValue::Unsigned128(value) => Ok(AdapterValue::Unsigned128(value)),
        AdapterValue::Float(value) => Ok(AdapterValue::Float(if floor {
            value.floor()
        } else {
            value.ceil()
        })),
        AdapterValue::Boolean(value) => Ok(AdapterValue::Float(if value { 1.0 } else { 0.0 })),
        AdapterValue::String(text) => Ok(text
            .trim()
            .parse::<f64>()
            .map(|value| if floor { value.floor() } else { value.ceil() })
            .map(AdapterValue::Float)
            .unwrap_or(AdapterValue::Null)),
        AdapterValue::Null => Ok(AdapterValue::Null),
        _ => Err(ExpressionError::TypeMismatch(
            "FLOOR/CEIL requires numeric argument".to_string(),
        )),
    }
}

impl ValidationEvaluator {
    pub fn evaluate(
        expr: &sqlparser::ast::Expr,
        row_data: &HashMap<String, AdapterValue>,
    ) -> Result<AdapterValue> {
        Self::evaluate_with_context(expr, row_data, None)
    }

    /// Evaluate an expression against row data with optional context for aggregates/windows
    ///
    /// # Arguments
    /// * `expr` - The expression to evaluate
    /// * `row_data` - Column values for the current row
    /// * `context` - Optional context containing pre-computed aggregate and window values
    ///
    /// # Example
    /// ```ignore
    /// let mut ctx = ValidationContext::new();
    /// ctx.set_aggregate("AVG(salary)", AdapterValue::Float(75000.0));
    /// ctx.set_current_row(0);
    ///
    /// let result = ValidationEvaluator::evaluate_with_context(
    ///     &expr,
    ///     &row_data,
    ///     Some(&ctx)
    /// )?;
    /// ```
    pub fn evaluate_with_context(
        expr: &sqlparser::ast::Expr,
        row_data: &HashMap<String, AdapterValue>,
        context: Option<&ValidationContext>,
    ) -> Result<AdapterValue> {
        Self::evaluate_with_context_at_depth(expr, row_data, context, 0)
    }

    fn evaluate_with_context_at_depth(
        expr: &sqlparser::ast::Expr,
        row_data: &HashMap<String, AdapterValue>,
        context: Option<&ValidationContext>,
        depth: u32,
    ) -> Result<AdapterValue> {
        let next_depth = Self::validate_eval_frame(depth, row_data, context)?;

        match expr {
            sqlparser::ast::Expr::Identifier(ident) => Self::evaluate_identifier(ident, row_data),
            sqlparser::ast::Expr::CompoundIdentifier(parts) => {
                Self::evaluate_compound_identifier(parts, row_data)
            }
            sqlparser::ast::Expr::TypedString { data_type, value } => match data_type {
                sqlparser::ast::DataType::Date => {
                    Ok(AdapterValue::Date(value.trim().to_string()))
                }
                sqlparser::ast::DataType::Datetime(_)
                | sqlparser::ast::DataType::Timestamp(_, _) => {
                    Ok(AdapterValue::DateTime(value.trim().to_string()))
                }
                sqlparser::ast::DataType::Time(_, _) => {
                    let time = parse_validation_time(value).ok_or_else(|| {
                        ExpressionError::EvaluationError("Invalid date format: one or more values do not match the requested Date or Datetime format".to_string())
                    })?;
                    Ok(AdapterValue::Time(validation_time_text(time)))
                }
                sqlparser::ast::DataType::Varchar(_)
                | sqlparser::ast::DataType::Char(_)
                | sqlparser::ast::DataType::Text
                | sqlparser::ast::DataType::String(_) => {
                    cast_adapter_value(AdapterValue::String(value.clone()), data_type)
                }
                _ => cast_adapter_value(
                    AdapterValue::String(value.trim().to_string()),
                    data_type,
                ),
            },
            sqlparser::ast::Expr::Value(val) => crate::adapters::sqlparser_value_to_adapter(val),
            sqlparser::ast::Expr::UnaryOp { op, expr } => {
                let frame = EvalFrame {
                    row_data,
                    context,
                    depth: next_depth,
                };
                Self::evaluate_nested_unary(op, expr, &frame)
            }
            sqlparser::ast::Expr::BinaryOp { left, op, right } => {
                if matches!(
                    op,
                    sqlparser::ast::BinaryOperator::Plus | sqlparser::ast::BinaryOperator::Minus
                ) {
                    if let sqlparser::ast::Expr::Interval(interval) = right.as_ref() {
                        let Some(parts) = validation_interval(interval) else {
                            return Err(ExpressionError::UnsupportedOperation(
                                "compound INTERVAL arithmetic is not supported in validation; use DATEADD('unit', count, value)"
                                    .to_string(),
                            ));
                        };
                        let mut value = Self::evaluate_with_context_at_depth(left, row_data, context, next_depth)?;
                        if value == AdapterValue::Null {
                            return Ok(AdapterValue::Null);
                        }
                        for (unit, count) in parts {
                            let count = if *op == sqlparser::ast::BinaryOperator::Minus {
                                count.checked_neg().ok_or_else(|| ExpressionError::EvaluationError("INTERVAL subtraction overflowed".to_string()))?
                            } else {
                                count
                            };
                            value = dateadd_interval_values(&unit, count, value)?;
                        }
                        return Ok(value);
                    }
                    if *op == sqlparser::ast::BinaryOperator::Plus {
                        if let sqlparser::ast::Expr::Interval(interval) = left.as_ref() {
                            let Some(parts) = validation_interval(interval) else {
                                return Err(ExpressionError::UnsupportedOperation(
                                    "compound INTERVAL arithmetic is not supported in validation; use DATEADD('unit', count, value)"
                                        .to_string(),
                                ));
                            };
                            let mut value = Self::evaluate_with_context_at_depth(right, row_data, context, next_depth)?;
                            if value == AdapterValue::Null {
                                return Ok(AdapterValue::Null);
                            }
                            for (unit, count) in parts {
                                value = dateadd_interval_values(&unit, count, value)?;
                            }
                            return Ok(value);
                        }
                    }
                }
                // Same exact folding as the translator: `0.06 + 0.01` is 0.07.
                if let Some(folded) = crate::decimal_fold::fold_decimal_literals(expr) {
                    let literal = sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(folded, false));
                    return Self::evaluate_with_context_at_depth(&literal, row_data, context, next_depth);
                }
                if let (sqlparser::ast::Expr::Tuple(lefts), sqlparser::ast::Expr::Tuple(rights)) =
                    (left.as_ref(), right.as_ref())
                {
                    use sqlparser::ast::BinaryOperator as RowOp;
                    if matches!(op, RowOp::Eq | RowOp::NotEq | RowOp::Lt | RowOp::LtEq | RowOp::Gt | RowOp::GtEq) {
                        if lefts.len() != rights.len() || lefts.is_empty() {
                            return Err(ExpressionError::UnsupportedOperation(format!(
                                "row values compared with {op} must have the same number of fields, got {} and {}",
                                lefts.len(),
                                rights.len()
                            )));
                        }
                        let mut left_values = Vec::with_capacity(lefts.len());
                        for field in lefts {
                            left_values.push(Self::evaluate_with_context_at_depth(field, row_data, context, next_depth)?);
                        }
                        let mut right_values = Vec::with_capacity(rights.len());
                        for field in rights {
                            right_values.push(Self::evaluate_with_context_at_depth(field, row_data, context, next_depth)?);
                        }
                        let ordering = row_value_ordering(&left_values, &right_values)?;
                        let matched = match op {
                            RowOp::Eq => ordering.is_eq(),
                            RowOp::NotEq => !ordering.is_eq(),
                            RowOp::Lt => ordering.is_lt(),
                            RowOp::LtEq => ordering.is_le(),
                            RowOp::Gt => ordering.is_gt(),
                            RowOp::GtEq => ordering.is_ge(),
                            _ => unreachable!("row operator checked above"),
                        };
                        return Ok(AdapterValue::Boolean(matched));
                    }
                }
                if let Some(expanded) = crate::row_values::row_value_comparison(left, op, right)? {
                    return Self::evaluate_with_context_at_depth(&expanded, row_data, context, next_depth);
                }
                let frame = EvalFrame {
                    row_data,
                    context,
                    depth: next_depth,
                };
                Self::evaluate_nested_binary(left, op, right, &frame)
            }
            sqlparser::ast::Expr::Function(func) => {
                Self::evaluate_function(func, row_data, context, next_depth)
            }
            // `s REGEXP p` matches like `s ~ p`.
            sqlparser::ast::Expr::RLike { negated, expr: operand, pattern, .. } => {
                let op = if *negated {
                    sqlparser::ast::BinaryOperator::PGRegexNotMatch
                } else {
                    sqlparser::ast::BinaryOperator::PGRegexMatch
                };
                let frame = EvalFrame { row_data, context, depth: next_depth };
                Self::evaluate_nested_binary(operand, &op, pattern, &frame)
            }
            _ => Self::evaluate_complex_expr(expr, row_data, context, next_depth),
        }
    }

    fn evaluate_complex_expr(
        expr: &sqlparser::ast::Expr,
        row_data: &HashMap<String, AdapterValue>,
        context: Option<&ValidationContext>,
        next_depth: u32,
    ) -> Result<AdapterValue> {
        let frame = EvalFrame {
            row_data,
            context,
            depth: next_depth,
        };
        match expr {
            sqlparser::ast::Expr::IsNull(inner) | sqlparser::ast::Expr::IsUnknown(inner) => {
                Self::evaluate_null_predicate(inner, row_data, context, next_depth, true)
            }
            sqlparser::ast::Expr::IsNotNull(inner) | sqlparser::ast::Expr::IsNotUnknown(inner) => {
                Self::evaluate_null_predicate(inner, row_data, context, next_depth, false)
            }
            sqlparser::ast::Expr::IsTrue(inner) => {
                Self::evaluate_truth_predicate(inner, true, false, &frame)
            }
            sqlparser::ast::Expr::IsNotTrue(inner) => {
                Self::evaluate_truth_predicate(inner, true, true, &frame)
            }
            sqlparser::ast::Expr::IsFalse(inner) => {
                Self::evaluate_truth_predicate(inner, false, false, &frame)
            }
            sqlparser::ast::Expr::IsNotFalse(inner) => {
                Self::evaluate_truth_predicate(inner, false, true, &frame)
            }
            sqlparser::ast::Expr::IsDistinctFrom(left, right) => {
                Self::evaluate_distinct_predicate(left, right, false, &frame)
            }
            sqlparser::ast::Expr::IsNotDistinctFrom(left, right) => {
                Self::evaluate_distinct_predicate(left, right, true, &frame)
            }
            sqlparser::ast::Expr::InList {
                expr,
                list,
                negated,
            } => Self::evaluate_in_list_expr(expr, list, *negated, &frame),
            sqlparser::ast::Expr::Between {
                expr,
                negated,
                low,
                high,
            } => Self::evaluate_between_expr(expr, low, high, *negated, &frame),
            sqlparser::ast::Expr::Case {
                operand,
                conditions,
                results,
                else_result,
            } => Self::evaluate_case_expr(
                operand.as_deref(),
                conditions,
                results,
                else_result.as_deref(),
                &frame,
            ),
            sqlparser::ast::Expr::Nested(inner) => {
                Self::evaluate_with_context_at_depth(inner, row_data, context, next_depth)
            }
            sqlparser::ast::Expr::Tuple(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(Self::evaluate_with_context_at_depth(
                        item, row_data, context, next_depth,
                    )?);
                }
                Ok(AdapterValue::List(values))
            }
            sqlparser::ast::Expr::Array(array) => {
                let mut values = Vec::with_capacity(array.elem.len());
                for element in &array.elem {
                    values.push(Self::evaluate_with_context_at_depth(
                        element,
                        row_data,
                        context,
                        next_depth,
                    )?);
                }
                Ok(AdapterValue::List(values))
            }
            sqlparser::ast::Expr::ArrayIndex { obj, indexes } => {
                let mut value = Self::evaluate_with_context_at_depth(obj, row_data, context, next_depth)?;
                for index in indexes {
                    let (start, end) = if let sqlparser::ast::Expr::JsonAccess { left, operator: sqlparser::ast::JsonOperator::Colon, right } = index {
                        let start = Self::evaluate_with_context_at_depth(left, row_data, context, next_depth)?;
                        let end = Self::evaluate_with_context_at_depth(right, row_data, context, next_depth)?;
                        (int64_bound_value(&start, || ExpressionError::TypeMismatch("list index must be an integer".to_string()))?,
                            Some(int64_bound_value(&end, || ExpressionError::TypeMismatch("list index must be an integer".to_string()))?))
                    } else {
                        let index = Self::evaluate_with_context_at_depth(index, row_data, context, next_depth)?;
                        (int64_bound_value(&index, || ExpressionError::TypeMismatch("list index must be an integer".to_string()))?, None)
                    };
                    let values = match value {
                        AdapterValue::List(values) => values,
                        AdapterValue::Null => continue,
                        _ => return Err(ExpressionError::TypeMismatch(
                            "list subscript requires a list value".to_string(),
                        )),
                    };
                    let Some(start) = start else {
                        value = AdapterValue::Null;
                        continue;
                    };
                    if let Some(end) = end {
                        let Some(end) = end else {
                            value = AdapterValue::Null;
                            continue;
                        };
                        let length = values.len();
                        let start = if start < 0 {
                            length.saturating_sub(usize::try_from(start.unsigned_abs()).unwrap_or(usize::MAX))
                        } else {
                            usize::try_from(start.max(1)).unwrap_or(usize::MAX).saturating_sub(1).min(length)
                        };
                        let end = if end < 0 {
                            // The end is inclusive: -1 maps to the exclusive list length.
                            length.saturating_sub(usize::try_from(end.unsigned_abs() - 1).unwrap_or(usize::MAX))
                        } else {
                            usize::try_from(end).unwrap_or(usize::MAX).min(length)
                        };
                        value = AdapterValue::List(if start < end { values[start..end].to_vec() } else { Vec::new() });
                        continue;
                    }
                    let index = match start.cmp(&0) {
                        std::cmp::Ordering::Less => i64::try_from(values.len()).ok().and_then(|length| length.checked_add(start)),
                        std::cmp::Ordering::Greater => start.checked_sub(1),
                        std::cmp::Ordering::Equal => None,
                    };
                    let Some(index) = index.and_then(|index| usize::try_from(index).ok()) else {
                        value = AdapterValue::Null;
                        continue;
                    };
                    value = values.get(index).cloned().unwrap_or(AdapterValue::Null);
                }
                Ok(value)
            }
            sqlparser::ast::Expr::Like {
                negated,
                expr,
                pattern,
                escape_char,
            } => Self::evaluate_like_expr(expr, pattern, *negated, *escape_char, false, &frame),
            sqlparser::ast::Expr::ILike {
                negated,
                expr,
                pattern,
                escape_char,
            } => Self::evaluate_like_expr(expr, pattern, *negated, *escape_char, true, &frame),
            sqlparser::ast::Expr::SimilarTo {
                negated,
                expr,
                pattern,
                escape_char,
            } => Self::evaluate_similar_to_expr(expr, pattern, *negated, *escape_char, &frame),
            sqlparser::ast::Expr::Cast { expr, data_type, format } => {
                if format.is_some() {
                    return Err(ExpressionError::UnsupportedOperation(
                        "CAST ... FORMAT is not supported; use the ParseDate transformation with a format".to_string(),
                    ));
                }
                let value = Self::evaluate_with_context_at_depth(
                    expr,
                    row_data,
                    context,
                    next_depth,
                )?;
                cast_adapter_value(value, data_type)
            }
            // TRY_CAST yields NULL where CAST would fail, as native SQL does.
            sqlparser::ast::Expr::TryCast { expr, data_type, format } => {
                if format.is_some() {
                    return Err(ExpressionError::UnsupportedOperation(
                        "TRY_CAST ... FORMAT is not supported; use ParseDate with a format"
                            .to_string(),
                    ));
                }
                let value = Self::evaluate_with_context_at_depth(expr, row_data, context, next_depth)?;
                match cast_adapter_value(value, data_type) {
                    Ok(value) => Ok(value),
                    // Unsupported cast operations are not value conversion failures.
                    Err(ExpressionError::UnsupportedOperation(message)) => {
                        Err(ExpressionError::UnsupportedOperation(message))
                    }
                    Err(_) => Ok(AdapterValue::Null),
                }
            }
            // POSITION(needle IN text): 1-based character position, 0 when absent.
            sqlparser::ast::Expr::Position { expr, r#in } => {
                let needle = Self::evaluate_with_context_at_depth(expr, row_data, context, next_depth)?;
                let text = Self::evaluate_with_context_at_depth(r#in, row_data, context, next_depth)?;
                evaluate_position_values(&text, &needle, "POSITION")
            }
            sqlparser::ast::Expr::Floor { expr, field } => evaluate_rounding_expr(
                expr,
                field,
                row_data,
                context,
                next_depth,
                true,
            ),
            sqlparser::ast::Expr::Ceil { expr, field } => evaluate_rounding_expr(
                expr,
                field,
                row_data,
                context,
                next_depth,
                false,
            ),
            sqlparser::ast::Expr::Extract { field, expr } => {
                let value = Self::evaluate_with_context_at_depth(expr, row_data, context, next_depth)?;
                date_component(value, temporal_field_name(&field.to_string())?)
            }
            sqlparser::ast::Expr::Substring {
                expr,
                substring_from,
                substring_for,
                ..
            } => {
                let input = Self::evaluate_with_context_at_depth(
                    expr,
                    row_data,
                    context,
                    next_depth,
                )?;
                let start = match substring_from {
                    Some(from) => Self::evaluate_with_context_at_depth(
                        from,
                        row_data,
                        context,
                        next_depth,
                    )?,
                    None => AdapterValue::Integer(1),
                };
                let length = match substring_for {
                    Some(length) => Some(Self::evaluate_with_context_at_depth(
                        length,
                        row_data,
                        context,
                        next_depth,
                    )?),
                    None => None,
                };
                evaluate_substring_values(input, start, length)
            }
            sqlparser::ast::Expr::Overlay {
                expr,
                overlay_what,
                overlay_from,
                overlay_for,
            } => {
                let input = Self::evaluate_with_context_at_depth(
                    expr,
                    row_data,
                    context,
                    next_depth,
                )?;
                let replacement = Self::evaluate_with_context_at_depth(
                    overlay_what,
                    row_data,
                    context,
                    next_depth,
                )?;
                let start = Self::evaluate_with_context_at_depth(
                    overlay_from,
                    row_data,
                    context,
                    next_depth,
                )?;
                let length = match overlay_for {
                    Some(length) => Some(Self::evaluate_with_context_at_depth(
                        length,
                        row_data,
                        context,
                        next_depth,
                    )?),
                    None => None,
                };
                let start = overlay_bound_value(&start, 1, "OVERLAY start must be positive")?;
                let length = length.as_ref().map(|length| {
                    overlay_bound_value(length, 0, "OVERLAY length must be non-negative")
                }).transpose()?;
                let Some(start) = start else {
                    return Ok(AdapterValue::Null);
                };
                let length = match length {
                    Some(Some(length)) => Some(length),
                    Some(None) => return Ok(AdapterValue::Null),
                    None => None,
                };
                if matches!(input, AdapterValue::Null)
                    || matches!(replacement, AdapterValue::Null)
                {
                    return Ok(AdapterValue::Null);
                }
                let AdapterValue::String(text) = input else {
                    return Err(ExpressionError::TypeMismatch(
                        "OVERLAY requires a string input".to_string(),
                    ));
                };
                let AdapterValue::String(replacement) = replacement else {
                    return Err(ExpressionError::TypeMismatch(
                        "OVERLAY replacement must be a string".to_string(),
                    ));
                };
                let removed = length.unwrap_or_else(|| {
                    i64::try_from(replacement.chars().count()).unwrap_or(i64::MAX)
                });
                let start = usize::try_from(start - 1).unwrap_or(usize::MAX);
                let mut boundaries = text.char_indices();
                let prefix_end = boundaries.nth(start).map_or(text.len(), |(byte, _)| byte);
                let suffix_start = if removed == 0 {
                    prefix_end
                } else {
                    boundaries.nth(usize::try_from(removed - 1).unwrap_or(usize::MAX))
                        .map_or(text.len(), |(byte, _)| byte)
                };
                let mut result = String::with_capacity(
                    prefix_end + replacement.len() + (text.len() - suffix_start),
                );
                result.push_str(&text[..prefix_end]);
                result.push_str(&replacement);
                result.push_str(&text[suffix_start..]);
                Ok(AdapterValue::String(result))
            }
            sqlparser::ast::Expr::Trim {
                expr,
                trim_where,
                trim_what,
                trim_characters,
            } => {
                let what = if let Some(what) = trim_what {
                    Some(what.as_ref())
                } else if let Some(characters) = trim_characters {
                    match characters.as_slice() {
                        [only] => Some(only),
                        _ => return Err(ExpressionError::UnsupportedOperation(
                            "TRIM accepts one custom character set".to_string(),
                        )),
                    }
                } else {
                    None
                };
                let custom = what.is_some();
                let value = Self::evaluate_with_context_at_depth(
                    expr,
                    row_data,
                    context,
                    next_depth,
                )?;
                let characters = if let Some(what) = what {
                    match Self::evaluate_with_context_at_depth(
                        what,
                        row_data,
                        context,
                        next_depth,
                    )? {
                        AdapterValue::String(text) => Some(text),
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "TRIM characters must be a string".to_string(),
                            ))
                        }
                    }
                } else {
                    None
                };
                match value {
                    AdapterValue::String(text) => {
                        use sqlparser::ast::TrimWhereField;
                        let matches = |character: char| match &characters {
                            Some(characters) if custom => characters.contains(character),
                            _ => character == ' ',
                        };
                        let trimmed = match trim_where {
                            None | Some(TrimWhereField::Both) => text.trim_matches(matches),
                            Some(TrimWhereField::Leading) => text.trim_start_matches(matches),
                            Some(TrimWhereField::Trailing) => text.trim_end_matches(matches),
                        };
                        Ok(AdapterValue::String(trimmed.to_string()))
                    }
                    AdapterValue::Null => Ok(AdapterValue::Null),
                    AdapterValue::Boolean(_)
                    | AdapterValue::Integer(_)
                    | AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_)
                    | AdapterValue::Float(_)
                    | AdapterValue::Date(_)
                    | AdapterValue::DateTime(_)
                    | AdapterValue::Time(_)
                    | AdapterValue::Struct(_)
                    | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
                        "TRIM requires string argument".to_string(),
                    )),
                }
            }
            sqlparser::ast::Expr::JsonAccess { left, operator, right } => {
                let call = validation_json_chain(left, operator, right)?;
                Self::evaluate_with_context_at_depth(&call, row_data, context, next_depth)
            }
            sqlparser::ast::Expr::Interval(interval) => {
                // The parser can wrap `INTERVAL '1 day' + DATE ...` inside the
                // Interval value; apply the amount to the right-hand temporal value.
                if let sqlparser::ast::Expr::BinaryOp {
                    left,
                    op: sqlparser::ast::BinaryOperator::Plus,
                    right,
                } = interval.value.as_ref()
                {
                    let mut amount = interval.clone();
                    amount.value = left.clone();
                    if let Some(parts) = validation_interval(&amount) {
                        let mut value = Self::evaluate_with_context_at_depth(
                            right, row_data, context, next_depth,
                        )?;
                        if matches!(value, AdapterValue::Null) {
                            return Ok(AdapterValue::Null);
                        }
                        for (unit, count) in parts {
                            value = dateadd_interval_values(&unit, count, value)?;
                        }
                        return Ok(value);
                    }
                }
                Err(ExpressionError::UnsupportedOperation(format!(
                    "{interval} is not a value on its own; add it to or subtract it from a date or timestamp"
                )))
            }
            sqlparser::ast::Expr::ArrayAgg(_) => {
                let key = expr.to_string();
                match context {
                    Some(ctx) => ctx.get_aggregate(&key).cloned().ok_or_else(|| {
                        ExpressionError::FeatureNotSupported(format!(
                            "Aggregate '{key}' not found in validation context. \
                             Pre-compute aggregates using ValidationContext::set_aggregate()"
                        ))
                    }),
                    None => Err(ExpressionError::FeatureNotSupported(format!(
                        "Aggregate expressions require a ValidationContext. \
                         Use evaluate_with_context() with pre-computed aggregate for '{key}'"
                    ))),
                }
            }
            _ => Err(ExpressionError::UnsupportedOperation(format!(
                "Expression type not supported in validation: {expr:?}"
            ))),
        }
    }


}

/// DuckDB row ordering: compare fields left to right, treating NULL as larger
/// than every value and equal to another NULL (so `(1, NULL) > (1, 2)`).
fn row_value_ordering(left: &[AdapterValue], right: &[AdapterValue]) -> Result<std::cmp::Ordering> {
    use std::cmp::Ordering;
    for (left, right) in left.iter().zip(right.iter()) {
        match (left, right) {
            (AdapterValue::Null, AdapterValue::Null) => continue,
            (AdapterValue::Null, _) => return Ok(Ordering::Greater),
            (_, AdapterValue::Null) => return Ok(Ordering::Less),
            _ => {}
        }
        if ValidationEvaluator::values_equal(left, right)? {
            continue;
        }
        return Ok(if ValidationEvaluator::value_lt(left, right)? {
            Ordering::Less
        } else {
            Ordering::Greater
        });
    }
    Ok(Ordering::Equal)
}

/// Coerce an OVERLAY bound to a signed integer, refusing values below `minimum`.
fn overlay_bound_value(value: &AdapterValue, minimum: i64, error: &str) -> Result<Option<i64>> {
    let Some(bound) = int64_bound_value(value, || ExpressionError::TypeMismatch("OVERLAY bound must be an integer".to_string()))? else {
        return Ok(None);
    };
    if bound < minimum {
        return Err(ExpressionError::UnsupportedOperation(error.to_string()));
    }
    Ok(Some(bound))
}

/// Coerce a scalar SQL bound using non-strict Int64 cast semantics.
/// Construct the caller-specific type error only for an unsupported value.
fn int64_bound_value(value: &AdapterValue, type_error: impl FnOnce() -> ExpressionError) -> Result<Option<i64>> {
    match value {
        AdapterValue::Integer(index) => Ok(Some(*index)),
        AdapterValue::Unsigned(index) => Ok(i64::try_from(*index).ok()),
        AdapterValue::Unsigned128(index) => Ok(i64::try_from(*index).ok()),
        AdapterValue::Float(index)
            if index.is_finite() && *index >= i64::MIN as f64 && *index < i64::MAX as f64 =>
        {
            Ok(Some(*index as i64))
        }
        AdapterValue::String(index) => Ok(index.parse::<i64>().ok()),
        AdapterValue::Boolean(index) => Ok(Some(i64::from(*index))),
        AdapterValue::Date(text) => Ok(parse_date_with_auto_layout(text).map(days_since_epoch)),
        AdapterValue::DateTime(text) => Ok(parse_adapter_datetime(text)
            .map(|value| value.and_utc().timestamp_micros())),
        AdapterValue::Time(text) => Ok(parse_validation_time(text).map(|time| {
            use chrono::Timelike;
            i64::from(time.num_seconds_from_midnight()) * 1_000_000_000
                + i64::from(time.nanosecond())
        })),
        AdapterValue::Null | AdapterValue::Float(_) => Ok(None),
        _ => Err(type_error()),
    }
}
