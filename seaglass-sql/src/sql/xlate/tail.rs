/// Polars requires concrete callback output types, even for pass-through literal inputs.
pub(crate) fn materialized_output_field(field: &Field) -> polars::prelude::PolarsResult<Field> {
    Ok(Field::new(field.name().clone(), field.dtype().clone().materialize_unknown(false)?))
}

fn is_narrow_integer(dtype: &DataType) -> bool {
    matches!(
        dtype,
        DataType::Int8
            | DataType::Int16
            | DataType::Int32
            | DataType::Int64
            | DataType::UInt8
            | DataType::UInt16
            | DataType::UInt32
            | DataType::UInt64
    )
}

/// Widen narrow integer summands to Int128 so Polars' i64 sum cannot wrap.
fn widen_integer_sum(expr: Expr) -> Expr {
    expr.map(
        |column| {
            if is_narrow_integer(column.dtype()) {
                Ok(column.cast(&DataType::Int128)?)
            } else {
                Ok(column)
            }
        },
        |_, field| {
            let source = field.dtype().clone().materialize_unknown(false)?;
            let dtype = if is_narrow_integer(&source) {
                DataType::Int128
            } else {
                source
            };
            Ok(Field::new(field.name().clone(), dtype))
        },
    )
}

/// Narrow an Int128 sum back to SQL BIGINT, failing when the exact sum overflows.
fn narrow_sum_result(expr: Expr) -> Expr {
    expr.map(
        |column| {
            if column.dtype() != &DataType::Int128 {
                return Ok(column);
            }
            let name = column.name().clone();
            let values: Vec<Option<i64>> = column.as_materialized_series()
                .i128()?
                .iter()
                .map(|value| {
                    value
                        .map(|value| {
                            i64::try_from(value).map_err(|_| {
                                PolarsError::ComputeError(
                                    "SUM overflowed the 64-bit integer range".into(),
                                )
                            })
                        })
                        .transpose()
                })
                .collect::<polars::prelude::PolarsResult<Vec<_>>>()?;
            Ok(Series::new(name, values).into_column())
        },
        |_, field| {
            let source = field.dtype().clone().materialize_unknown(false)?;
            let dtype = if source == DataType::Int128 {
                DataType::Int64
            } else {
                source
            };
            Ok(Field::new(field.name().clone(), dtype))
        },
    )
}

/// Cast numeric text after trimming surrounding whitespace.
///
/// Polars' non-strict text-to-float cast reads `" 4.7 "` as `0.0`, so
/// `FLOOR(' 4.7 ')` returned 0 instead of 4. Parse string columns explicitly;
/// unparseable values stay null, matching the existing engine and evaluator.
fn cast_column_to_float_trimming_text(column: Column) -> polars::prelude::PolarsResult<Column> {
    if !column.dtype().is_string() {
        return column.cast(&DataType::Float64);
    }
    let name = column.name().clone();
    let values: Vec<Option<f64>> = column
        .str()?
        .iter()
        .map(|value| value.and_then(|text| text.trim().parse::<f64>().ok()))
        .collect();
    Ok(Series::new(name, values).into_column())
}

fn cast_to_float_trimming_text(expr: Expr) -> Expr {
    expr.map(
        |column| cast_column_to_float_trimming_text(column),
        |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
    )
}

/// Apply an `f64` rounding kernel while leaving integer expressions unchanged.
///
/// SQL's older truncation helper cast every operand through `Float64`, which changed
/// values above 2^53. Integer inputs are already whole, so return them as they are;
/// other inputs go through `cast_column_to_float_trimming_text` (numeric text becomes
/// floating point, as before, and unconvertible text becomes null).
fn round_preserving_integers(expr: Expr, kernel: fn(f64) -> f64) -> Expr {
    expr.map(
        move |column| {
            if column.dtype().is_integer() {
                return Ok(column);
            }
            let cast = cast_column_to_float_trimming_text(column)?;
            Ok(cast.f64()?.apply_values(kernel).into_column())
        },
        |_, field| {
            let source = field.dtype().clone().materialize_unknown(false)?;
            let dtype = if source.is_integer() {
                source
            } else {
                DataType::Float64
            };
            Ok(Field::new(field.name().clone(), dtype))
        },
    )
}

/// Absolute value that refuses the minimum signed integer instead of wrapping.
///
/// SQL `ABS` negated negative values, and Polars integer negation wraps the minimum
/// (`i64::MIN` stays negative). Detect that result and fail the column; unsigned and
/// floating inputs are left to the normal expression.
fn abs_preserving_signed_min(expr: Expr, checked: bool) -> Expr {
    let value = expr.clone().map(
        |column| {
            let out = match column.dtype() {
                DataType::Int8 => column.i8()?.apply_values(|value| value.wrapping_abs()).into_series().into_column(),
                DataType::Int16 => column.i16()?.apply_values(|value| value.wrapping_abs()).into_series().into_column(),
                DataType::Int32 => column.i32()?.apply_values(|value| value.wrapping_abs()).into_series().into_column(),
                DataType::Int64 => column.i64()?.apply_values(|value| value.wrapping_abs()).into_series().into_column(),
                DataType::Int128 => column.i128()?.apply_values(|value| value.wrapping_abs()).into_series().into_column(),
                DataType::Float32 => column.f32()?.apply_values(|value| value.abs()).into_series().into_column(),
                DataType::Float64 => column.f64()?.apply_values(|value| value.abs()).into_series().into_column(),
                dtype if dtype.is_unsigned_integer() => column,
                _ => {
                    return Err(PolarsError::ComputeError(
                        "ABS requires a numeric argument".into(),
                    ))
                }
            };
            Ok(out)
        },
        |_, field| materialized_output_field(field),
    );
    if !checked {
        return value;
    }
    value.map(
            move |column| {
                let overflowed = if column.dtype() == &DataType::Int128 {
                    column
                        .i128()?
                        .iter()
                        .flatten()
                        .any(|value| value < 0)
                } else if matches!(
                    column.dtype(),
                    DataType::Int8 | DataType::Int16 | DataType::Int32 | DataType::Int64
                ) {
                    let widened = column.cast(&DataType::Int64)?;
                    let values = widened.i64()?;
                    let overflowed = values.iter().flatten().any(|value| value < 0);
                    overflowed
                } else {
                    false
                };
                if overflowed {
                    return Err(PolarsError::ComputeError(
                        "ABS cannot represent the minimum signed integer; cast the value to Float64 first"
                            .into(),
                    ));
                }
                Ok(column)
            },
            |_, field| materialized_output_field(field),
        )
}

/// Literal signed minima still require checking; parentheses and unary plus preserve safety.
fn negation_is_safe_literal(expr: &sqlparser::ast::Expr) -> bool {
    match expr {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) => {
            !text.starts_with('-') || text.parse::<i64>().ok() != Some(i64::MIN)
        }
        sqlparser::ast::Expr::Value(_) => true,
        sqlparser::ast::Expr::Nested(inner) => negation_is_safe_literal(inner),
        sqlparser::ast::Expr::UnaryOp { op: sqlparser::ast::UnaryOperator::Plus, expr: inner } => negation_is_safe_literal(inner),
        sqlparser::ast::Expr::UnaryOp { op: sqlparser::ast::UnaryOperator::Minus, expr: inner } => {
            matches!(expression_numeric_literal_dtype(inner), Some(DataType::Float64))
                || crate::adapters::negated_integer_literal(inner, u32::MAX).is_some_and(|value| value != i64::MIN)
        }
        _ => false,
    }
}

/// Only safe-to-negate literal arguments may skip ABS's signed-minimum check.
fn first_function_argument_is_literal(func: &sqlparser::ast::Function) -> bool {
    func.args.first().is_some_and(|arg| {
        matches!(
            arg,
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))
                if negation_is_safe_literal(expr)
        )
    })
}

/// Polars casts invalid time-of-day values to NULL; reject them before casting
/// so input mistakes cannot become indistinguishable from missing values.
fn checked_clock_nanoseconds(expr: Expr) -> Expr {
    expr.map(
        |column| {
            if column.f64()?.iter().flatten().any(|value| {
                !(0.0..86_400_000_000_000_f64).contains(&value)
            }) {
                return Err(PolarsError::ComputeError(
                    "SEC_TO_TIME requires finite seconds whose rounded clock time is at least 0 and less than 86400 seconds"
                        .into(),
                ));
            }
            Ok(column)
        },
        |_, field| materialized_output_field(field),
    )
}

/// Refuse unary minus on a signed integer minimum before Polars wraps it.
fn reject_unrepresentable_negation(expr: Expr) -> Expr {
    expr.map(
        |column| {
            let overflowed = match column.dtype() {
                DataType::Int8 => column
                    .i8()?
                    .iter()
                    .flatten()
                    .any(|value| value == i8::MIN),
                DataType::Int16 => column
                    .i16()?
                    .iter()
                    .flatten()
                    .any(|value| value == i16::MIN),
                DataType::Int32 => column
                    .i32()?
                    .iter()
                    .flatten()
                    .any(|value| value == i32::MIN),
                DataType::Int64 => column
                    .i64()?
                    .iter()
                    .flatten()
                    .any(|value| value == i64::MIN),
                DataType::Int128 => column
                    .i128()?
                    .iter()
                    .flatten()
                    .any(|value| value == i128::MIN),
                _ => false,
            };
            if overflowed {
                return Err(PolarsError::ComputeError(
                    "unary minus cannot represent the minimum signed integer; cast the value to Float64 first"
                        .into(),
                ));
            }
            Ok(column)
        },
        |_, field| materialized_output_field(field),
    )
}

/// Check if function name is a date function
fn translate_function_is_date(name: &str) -> bool {
    matches!(
        name,
        "NOW"
            | "CURRENT_DATE"
            | "TODAY"
            | "CURRENT_TIME"
            | "CURRENT_TIMESTAMP"
            | "LOCALTIME"
            | "LOCALTIMESTAMP"
            | "DATE"
            | "TIME"
            | "TIME_TO_SEC"
            | "SEC_TO_TIME"
            | "TIMEZONE"
            | "TIMEZONE_HOUR"
            | "TIMEZONE_MINUTE"
            | "CENTURY"
            | "MILLENNIUM"
            | "DECADE"
            | "MAKE_DATE"
            | "MAKE_TIME"
            | "MAKE_TIMESTAMP"
            | "ERA"
            | "MONTHNAME"
            | "DAYNAME"
            | "YEAR"
            | "MONTH"
            | "DAY"
            | "DAYOFMONTH"
            | "HOUR"
            | "MINUTE"
            | "SECOND"
            | "MILLISECOND"
            | "MICROSECOND"
            | "NANOSECOND"
            | "QUARTER"
            | "WEEK"
            | "WEEKOFYEAR"
            | "ISOWEEK"
            | "ISOYEAR"
            | "ISODOW"
            | "DAYOFYEAR"
            | "DOY"
            | "WEEKDAY"
            | "DAYOFWEEK"
            | "DOW"
            | "LAST_DAY"
            | "MONTH_START"
            | "MONTH_END"
            | "WEEK_START"
            | "WEEK_END"
            | "YEAR_START"
            | "YEAR_END"
            | "QUARTER_START"
            | "QUARTER_END"
            | "UNIX_TIMESTAMP"
            | "EPOCH"
            | "EPOCH_MS"
            | "EPOCH_US"
            | "EPOCH_NS"
            | "JULIAN"
            | "MAKE_TIMESTAMP_MS"
            | "MAKE_TIMESTAMP_NS"
            | "FROM_UNIXTIME"
            | "TO_TIMESTAMP"
            | "DATE_TRUNC"
            | "DATE_PART"
            | "EXTRACT"
            | "DATE_ADD"
            | "DATE_SUB"
            | "DATE_DIFF"
            | "DATESUB"
            | "TIME_BUCKET"
            | "TRY_STRPTIME"
    )
}

/// Handle date function translation.
fn date_name_expr(part: Expr, names: &[(i64, &str)]) -> Expr {
    let mut result = lit(NULL).cast(DataType::String);
    for (value, name) in names.iter().rev() {
        result = when(part.clone().eq(lit(*value)))
            .then(lit(*name))
            .otherwise(result);
    }
    result
}

fn epoch_micros_expr(value: Expr, function: &str) -> Expr {
    let function = function.to_string();
    value.map(
        move |column| {
            let name = column.name().clone();
            let values: Vec<Option<i64>> = column
                .as_materialized_series()
                .iter()
                .map(|value| {
                    let micros = match value {
                        AnyValue::Null => None,
                        AnyValue::Date(days) => Some(i64::from(days) * 86_400_000_000),
                        AnyValue::Datetime(value, source, _) | AnyValue::DatetimeOwned(value, source, _) => {
                            Some(match source {
                                TimeUnit::Milliseconds => value.saturating_mul(1_000),
                                TimeUnit::Microseconds => value,
                                TimeUnit::Nanoseconds => value / 1_000,
                            })
                        }
                        AnyValue::Time(nanos) => Some(nanos / 1_000),
                        other => {
                            return Err(polars::error::PolarsError::ComputeError(
                                format!("{function} does not support {} values", other.dtype()).into(),
                            ))
                        }
                    };
                    Ok(micros)
                })
                .collect::<polars::error::PolarsResult<Vec<_>>>()?;
            Ok(Int64Chunked::from_iter_options(name, values.into_iter()).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
    )
}

fn epoch_nanos_expr(value: Expr, function: &str) -> Expr {
    let function = function.to_string();
    value.map(
        move |column| {
            if matches!(column.dtype(), DataType::Time | DataType::Datetime(TimeUnit::Nanoseconds, _)) {
                return column.cast(&DataType::Int64);
            }
            let name = column.name().clone();
            let overflow = || polars_err!(ComputeError: "{function} nanosecond epoch is outside the signed 64-bit integer range");
            let values: Vec<Option<i64>> = column
                .as_materialized_series()
                .iter()
                .map(|value| {
                    let nanos = match value {
                        AnyValue::Null => None,
                        AnyValue::Date(days) => Some(i64::from(days).checked_mul(86_400_000_000_000).ok_or_else(overflow)?),
                        AnyValue::Datetime(value, source, _) | AnyValue::DatetimeOwned(value, source, _) => {
                            Some(match source {
                                TimeUnit::Milliseconds => value.checked_mul(1_000_000).ok_or_else(overflow)?,
                                TimeUnit::Microseconds => value.checked_mul(1_000).ok_or_else(overflow)?,
                                TimeUnit::Nanoseconds => value,
                            })
                        }
                        AnyValue::Time(nanos) => Some(nanos),
                        other => {
                            return Err(polars::error::PolarsError::ComputeError(
                                format!("{function} does not support {} values", other.dtype()).into(),
                            ))
                        }
                    };
                    Ok(nanos)
                })
                .collect::<polars::error::PolarsResult<Vec<_>>>()?;
            Ok(Int64Chunked::from_iter_options(name, values.into_iter()).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
    )
}

fn translate_function_date(
    name: &str,
    args: &[Expr],
    now_utc: Option<&DateTimeUtc>,
    func: Option<&sqlparser::ast::Function>,
) -> Result<Expr> {
    match name {
        // Date constants
        "NOW" => {
            require_args(name, args, 0)?;
            let now_utc = now_utc.ok_or_else(|| {
                ExpressionError::EvaluationError(format!(
                    "{name} requires explicit timestamp context; use translate_at(...)"
                ))
            })?;
            Ok(lit(now_utc.naive_utc()))
        }
        "CURRENT_DATE" | "TODAY" => {
            require_args(name, args, 0)?;
            let now_utc = now_utc.ok_or_else(|| {
                ExpressionError::EvaluationError(format!(
                    "{name} requires explicit timestamp context; use translate_at(...)"
                ))
            })?;
            Ok(lit(now_utc.date_naive()).cast(DataType::Date))
        }

        // Date extraction functions
        "DATE" => {
            require_args(name, args, 1)?;
            Ok(parse_temporal_expr(args[0].clone(), DataType::Date, None))
        }
        "TIME" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().time())
        }
        "TIME_TO_SEC" => {
            require_args(name, args, 1)?;
            let whole_seconds = args[0].clone().dt().hour().cast(DataType::Int64) * lit(3600_i64)
                + args[0].clone().dt().minute().cast(DataType::Int64) * lit(60_i64)
                + args[0].clone().dt().second().cast(DataType::Int64);
            let fraction = args[0].clone().dt().nanosecond().cast(DataType::Float64)
                / lit(1_000_000_000_f64);
            Ok(whole_seconds.cast(DataType::Float64) + fraction)
        }
        "SEC_TO_TIME" => {
            require_args(name, args, 1)?;
            let nanoseconds = (args[0].clone().cast(DataType::Float64) * lit(1_000_000_000_f64))
                .round(0, RoundMode::HalfAwayFromZero);
            Ok(checked_clock_nanoseconds(nanoseconds)
                .cast(DataType::Int64)
                .cast(DataType::Time))
        }
        "TIMEZONE" => {
            require_args(name, args, 2)?;
            let func = func.ok_or_else(|| {
                ExpressionError::UnsupportedOperation("TIMEZONE needs a literal zone name".to_string())
            })?;
            let zone = sql_string_literal(func, 0, name)?;
            if zone.eq_ignore_ascii_case("utc")
                || zone.eq_ignore_ascii_case("gmt")
                || zone.eq_ignore_ascii_case("etc/utc")
            {
                let function = name.to_string();
                Ok(args[1].clone().map(
                    move |column| match column.dtype() {
                        DataType::Date | DataType::Datetime(_, _) => Ok(column),
                        other => Err(polars::error::PolarsError::ComputeError(
                            format!("{function} expects a date or timestamp, got {other}").into(),
                        )),
                    },
                    |_, field| Ok(field.clone()),
                ))
            } else {
                Err(ExpressionError::UnsupportedOperation(format!(
                    "TIMEZONE only supports UTC in this engine, got '{zone}'"
                )))
            }
        }
        "TIMEZONE_HOUR" | "TIMEZONE_MINUTE" => {
            require_args(name, args, 1)?;
            let function = name.to_string();
            Ok(args[0].clone().map(
                move |column| {
                    if !matches!(column.dtype(), DataType::Datetime(_, _)) {
                        return Err(polars::error::PolarsError::ComputeError(
                            format!("{function} expects a timestamp, got {}", column.dtype()).into(),
                        ));
                    }
                    let name = column.name().clone();
                    let values: Vec<Option<i64>> =
                        column.as_materialized_series().iter().map(|value| (!value.is_null()).then_some(0)).collect();
                    Ok(Int64Chunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Int64)),
            ))
        }
        "MAKE_TIME" => {
            require_args(name, args, 3)?;
            let hours = args[0].clone().strict_cast(DataType::Int64).cast(DataType::Float64);
            let minutes = args[1].clone().strict_cast(DataType::Int64).cast(DataType::Float64);
            let seconds = args[2].clone().strict_cast(DataType::Float64);
            let any_null = hours.clone().is_null().or(minutes.clone().is_null()).or(seconds.clone().is_null());
            let valid = any_null.or(hours
                .clone()
                .gt_eq(lit(0.0_f64))
                .and(hours.clone().lt_eq(lit(24.0_f64)))
                .and(minutes.clone().gt_eq(lit(0.0_f64)))
                .and(minutes.clone().lt_eq(lit(59.0_f64)))
                .and(seconds.clone().gt_eq(lit(0.0_f64)))
                .and(seconds.clone().lt(lit(61.0_f64))));
            let total = hours * lit(3_600_f64) + minutes * lit(60_f64) + seconds;
            let total = when(valid).then(total).otherwise(lit(f64::NAN));
            let nanoseconds = (total * lit(1_000_000_f64)).round(0, RoundMode::HalfAwayFromZero) * lit(1_000_f64);
            Ok(checked_clock_nanoseconds(nanoseconds).cast(DataType::Int64).cast(DataType::Time))
        }
        "MAKE_DATE" => {
            require_args(name, args, 3)?;
            let year = args[0]
                .clone()
                .cast(DataType::String)
                .str()
                .pad_start(lit(4_i64), '0');
            let month = args[1]
                .clone()
                .cast(DataType::String)
                .str()
                .pad_start(lit(2_i64), '0');
            let day = args[2]
                .clone()
                .cast(DataType::String)
                .str()
                .pad_start(lit(2_i64), '0');
            let text = polars_lazy::dsl::concat_str(
                [year, lit("-"), month, lit("-"), day],
                "",
                false,
            );
            // An explicit format makes an out-of-range date a parse failure for its text
            // instead of Polars' "could not find an appropriate format" inference error.
            Ok(parse_temporal_expr(text, DataType::Date, Some(SQL_DATE_PARSE_FORMAT)))
        }
        "ERA" => {
            require_args(name, args, 1)?;
            let year = args[0].clone().dt().year().cast(DataType::Int64);
            Ok(when(year.clone().is_null())
                .then(lit(NULL))
                .otherwise(when(year.gt(lit(0_i64))).then(lit(1_i64)).otherwise(lit(0_i64))))
        }
        "TIME_BUCKET" => {
            if args.len() != 2 && args.len() != 3 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 2,
                    actual: args.len(),
                });
            }
            let func = func.ok_or_else(|| ExpressionError::UnsupportedOperation("TIME_BUCKET needs its SQL function node".to_string()))?;
            let (months, micros) = time_bucket_width(func, name)?;
            let width_months = if months > 0 { Some(i32::try_from(months).map_err(|_| {
                ExpressionError::UnsupportedOperation("TIME_BUCKET width is too large".to_string())
            })?) } else { None };
            let width_micros = if micros > 0 { Some(micros) } else { None };
            let input = args[1].clone();
            match args.get(2) {
                Some(origin) => Ok(input.map_many(
                    move |columns| time_bucket_column(&columns[0], Some(&columns[1]), width_months, width_micros),
                    std::slice::from_ref(origin),
                    |_, fields| Ok(Field::new(fields[0].name().clone(), fields[0].dtype().clone())),
                )),
                None => Ok(input.map(
                    move |column| time_bucket_column(&column, None, width_months, width_micros),
                    |_, field| Ok(Field::new(field.name().clone(), field.dtype().clone())),
                )),
            }
        }
        "MAKE_TIMESTAMP" => {
            if args.len() == 1 {
                return Ok(args[0].clone().cast(DataType::Int64).cast(DataType::Datetime(TimeUnit::Microseconds, None)));
            }
            require_args(name, args, 6)?;
            let pad = |index: usize, width: i64| {
                args[index]
                    .clone()
                    .cast(DataType::String)
                    .str()
                    .pad_start(lit(width), '0')
            };
            let seconds = args[5].clone().cast(DataType::Float64);
            let minute = args[4].clone().cast(DataType::Int64);
            let hour = args[3].clone().cast(DataType::Int64);
            let whole_seconds = seconds.clone().floor().cast(DataType::Int64);
            let carried_minute = whole_seconds.clone().eq(lit(60_i64));
            let display_seconds = when(carried_minute.clone())
                .then(lit(0_i64))
                .otherwise(whole_seconds)
                .cast(DataType::String)
                .str()
                .pad_start(lit(2_i64), '0');
            let microseconds = ((seconds.clone() - seconds.clone().floor()) * lit(1_000_000_f64))
                .round(0, RoundMode::HalfAwayFromZero)
                .cast(DataType::Int64);
            let fraction = microseconds.cast(DataType::String).str().pad_start(lit(6_i64), '0');
            // DuckDB treats 24:00:00 as the next day's midnight but rejects any
            // other 24-hour clock time; format a sentinel hour so parsing fails.
            let invalid_24 = hour
                .clone()
                .eq(lit(24_i64))
                .and(minute.clone().neq(lit(0_i64)).or(seconds.clone().neq(lit(0.0_f64))));
            let display_hour = when(hour.clone().eq(lit(24_i64)))
                .then(when(invalid_24).then(lit(25_i64)).otherwise(lit(0_i64)))
                .otherwise(hour.clone());
            let display_hour = display_hour.cast(DataType::String).str().pad_start(lit(2_i64), '0');
            let text = polars_lazy::dsl::concat_str(
                [
                    pad(0, 4),
                    lit("-"),
                    pad(1, 2),
                    lit("-"),
                    pad(2, 2),
                    lit(" "),
                    display_hour,
                    lit(":"),
                    minute.cast(DataType::String).str().pad_start(lit(2_i64), '0'),
                    lit(":"),
                    display_seconds,
                    lit("."),
                    fraction,
                ],
                "",
                false,
            );
            let parsed = parse_temporal_expr(
                text,
                DataType::Datetime(TimeUnit::Microseconds, None),
                Some("%Y-%m-%d %H:%M:%S%.f"),
            );
            let parsed = when(hour.eq(lit(24_i64)))
                .then(parsed.clone().dt().offset_by(lit("1d")))
                .otherwise(parsed);
            Ok(when(carried_minute)
                .then(parsed.clone().dt().offset_by(lit("1m")))
                .otherwise(parsed))
        }
        "CENTURY" => {
            require_args(name, args, 1)?;
            let year = args[0].clone().dt().year().cast(DataType::Int64);
            Ok((year - lit(1_i64)) / lit(100_i64) + lit(1_i64))
        }
        "MILLENNIUM" => {
            require_args(name, args, 1)?;
            let year = args[0].clone().dt().year().cast(DataType::Int64);
            Ok((year - lit(1_i64)) / lit(1000_i64) + lit(1_i64))
        }
        "DECADE" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().year().cast(DataType::Int64) / lit(10_i64))
        }
        "MONTHNAME" => {
            require_args(name, args, 1)?;
            let month = args[0].clone().dt().month();
            Ok(date_name_expr(
                month,
                &[
                    (1, "January"),
                    (2, "February"),
                    (3, "March"),
                    (4, "April"),
                    (5, "May"),
                    (6, "June"),
                    (7, "July"),
                    (8, "August"),
                    (9, "September"),
                    (10, "October"),
                    (11, "November"),
                    (12, "December"),
                ],
            ))
        }
        "DAYNAME" => {
            require_args(name, args, 1)?;
            let weekday = args[0].clone().dt().weekday();
            Ok(date_name_expr(
                weekday,
                &[
                    (1, "Monday"),
                    (2, "Tuesday"),
                    (3, "Wednesday"),
                    (4, "Thursday"),
                    (5, "Friday"),
                    (6, "Saturday"),
                    (7, "Sunday"),
                ],
            ))
        }
        "YEAR" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().year())
        }
        "MONTH" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().month())
        }
        "DAY" | "DAYOFMONTH" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().day())
        }
        "HOUR" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().hour())
        }
        "MINUTE" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().minute())
        }
        "SECOND" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().second())
        }
        "MILLISECOND" => {
            require_args(name, args, 1)?;
            let seconds = args[0].clone().dt().second().cast(DataType::Int64);
            Ok(seconds * lit(1_000_i64) + args[0].clone().dt().millisecond().cast(DataType::Int64))
        }
        "MICROSECOND" => {
            require_args(name, args, 1)?;
            let seconds = args[0].clone().dt().second().cast(DataType::Int64);
            Ok(seconds * lit(1_000_000_i64) + args[0].clone().dt().microsecond().cast(DataType::Int64))
        }
        "NANOSECOND" => {
            require_args(name, args, 1)?;
            let seconds = args[0].clone().dt().second().cast(DataType::Int64);
            Ok(seconds * lit(1_000_000_000_i64) + args[0].clone().dt().nanosecond().cast(DataType::Int64))
        }
        "QUARTER" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().quarter())
        }
        "WEEK" | "WEEKOFYEAR" | "ISOWEEK" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().week())
        }
        "ISOYEAR" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().iso_year())
        }
        "DAYOFYEAR" | "DOY" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().ordinal_day())
        }
        "ISODOW" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().weekday())
        }
        "WEEKDAY" => {
            // DuckDB: Sunday = 0 .. Saturday = 6.
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().weekday().cast(DataType::Int64) % lit(7_i64))
        }
        "DOW" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().weekday().cast(DataType::Int64) % lit(7_i64))
        }
        "DAYOFWEEK" => {
            // DuckDB: Sunday = 0 .. Saturday = 6.
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().weekday().cast(DataType::Int64) % lit(7_i64))
        }
        // LAST_DAY is a DATE, as in MySQL and DuckDB; MONTH_END keeps a timestamp's time.
        "LAST_DAY" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().month_end().cast(DataType::Date))
        }
        "MONTH_END" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().month_end())
        }
        "MONTH_START" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().month_start())
        }
        "FROM_UNIXTIME" | "TO_TIMESTAMP" => {
            require_args(name, args, 1)?;
            // Seconds since the Unix epoch, with fractional seconds.
            let seconds = args[0].clone().strict_cast(DataType::Float64).map(
                |column| {
                    if column.f64()?.iter().flatten().any(|value| !value.is_finite()) {
                        return Err(polars::error::PolarsError::ComputeError(
                            "TO_TIMESTAMP epoch seconds must be finite".into(),
                        ));
                    }
                    Ok(column)
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
            );
            let microseconds = (seconds * lit(1_000_000_f64))
                .round(0, RoundMode::HalfAwayFromZero)
                .cast(DataType::Int64);
            Ok(microseconds.cast(DataType::Datetime(TimeUnit::Microseconds, None)))
        }
        // DuckDB's EPOCH_MS/US/NS: epoch counts for dates, timestamps, and TIME.
        "EPOCH_NS" => {
            require_args(name, args, 1)?;
            Ok(epoch_nanos_expr(args[0].clone(), name))
        }
        "EPOCH_MS" | "EPOCH_US" => {
            require_args(name, args, 1)?;
            let micros = epoch_micros_expr(args[0].clone(), name);
            Ok(match name {
                "EPOCH_MS" => micros / lit(1_000_i64),
                _ => micros,
            })
        }
        "JULIAN" => {
            require_args(name, args, 1)?;
            let function = name.to_string();
            Ok(args[0].clone().map(
                move |column| {
                    let name = column.name().clone();
                    let values: Vec<Option<f64>> = column
                        .as_materialized_series()
                        .iter()
                        .map(|value| {
                            let days = match value {
                                AnyValue::Null => return Ok(None),
                                AnyValue::Date(days) => f64::from(days),
                                AnyValue::Datetime(value, unit, _) | AnyValue::DatetimeOwned(value, unit, _) => {
                                    let micros = match unit {
                                        TimeUnit::Milliseconds => value.saturating_mul(1_000),
                                        TimeUnit::Microseconds => value,
                                        TimeUnit::Nanoseconds => value / 1_000,
                                    };
                                    micros as f64 / 86_400_000_000_f64
                                }
                                other => {
                                    return Err(polars::error::PolarsError::ComputeError(
                                        format!("{function} expects a date or timestamp, got {}", other.dtype()).into(),
                                    ))
                                }
                            };
                            Ok(Some(2_440_588.0 + days))
                        })
                        .collect::<polars::error::PolarsResult<Vec<_>>>()?;
                    Ok(Float64Chunked::from_iter_options(name, values.into_iter()).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::Float64)),
            ))
        }
        "MAKE_TIMESTAMP_MS" => {
            require_args(name, args, 1)?;
            Ok(args[0]
                .clone()
                .strict_cast(DataType::Int64)
                .cast(DataType::Datetime(TimeUnit::Milliseconds, None)))
        }
        "MAKE_TIMESTAMP_NS" => {
            require_args(name, args, 1)?;
            Ok(args[0]
                .clone()
                .strict_cast(DataType::Int64)
                .cast(DataType::Datetime(TimeUnit::Nanoseconds, None)))
        }
        "UNIX_TIMESTAMP" => {
            require_args(name, args, 1)?;
            Ok(epoch_micros_expr(args[0].clone(), name) / lit(1_000_000_i64))
        }
        "EPOCH" => {
            require_args(name, args, 1)?;
            Ok(epoch_micros_expr(args[0].clone(), name).cast(DataType::Float64) / lit(1_000_000_f64))
        }
        "QUARTER_START" | "QUARTER_END" => {
            require_args(name, args, 1)?;
            let start = args[0].clone().dt().truncate(lit("1q"));
            if name == "QUARTER_START" {
                Ok(start)
            } else {
                Ok(start
                    .dt()
                    .offset_by(lit("3mo"))
                    .dt()
                    .offset_by(lit("-1d")))
            }
        }
        "YEAR_START" | "YEAR_END" => {
            require_args(name, args, 1)?;
            let start = args[0].clone().dt().truncate(lit("1y"));
            if name == "YEAR_START" {
                Ok(start)
            } else {
                Ok(start
                    .dt()
                    .offset_by(lit("1y"))
                    .dt()
                    .offset_by(lit("-1d")))
            }
        }
        "WEEK_START" | "WEEK_END" => {
            require_args(name, args, 1)?;
            let start = args[0].clone().dt().truncate(lit("1w"));
            if name == "WEEK_START" {
                Ok(start)
            } else {
                let six_days = lit(6 * 24 * 60 * 60 * 1000)
                    .cast(DataType::Duration(TimeUnit::Milliseconds));
                Ok(start + six_days)
            }
        }

        "DATE_ADD" => {
            require_args(name, args, 2)?;
            let days = args[1]
                .clone()
                .cast(DataType::String)
                .str()
                .strip_chars(lit(NULL))
                .cast(DataType::Int64);
            let duration = lit(24 * 60 * 60 * 1000)
                .cast(DataType::Duration(TimeUnit::Milliseconds))
                * days;
            Ok(args[0].clone() + duration)
        }
        "DATE_SUB" => {
            require_args(name, args, 2)?;
            let days = args[1]
                .clone()
                .cast(DataType::String)
                .str()
                .strip_chars(lit(NULL))
                .cast(DataType::Int64);
            let duration = lit(24 * 60 * 60 * 1000)
                .cast(DataType::Duration(TimeUnit::Milliseconds))
                * days;
            Ok(args[0].clone() - duration)
        }
        "DATE_DIFF" => {
            require_args(name, args, 2)?;
            Ok((args[0].clone() - args[1].clone())
                .dt()
                .total_days(false))
        }
        "DATE_TRUNC" | "DATE_PART" | "EXTRACT" => {
            Err(unsupported_feature(UnsupportedFeature {
                function_name: name,
                detail: "this date/time helper is not implemented in the Polars-backed expression translator yet",
            }))
        }

        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}

/// Check if function name is a null-test helper.
fn translate_function_is_null_check(name: &str) -> bool {
    matches!(name, "IS_NULL" | "IS_NOT_NULL")
}

/// Handle the function spellings of IS NULL / IS NOT NULL.
fn translate_function_null_check(name: &str, args: &[Expr]) -> Result<Expr> {
    require_args(name, args, 1)?;
    let value = args[0].clone();
    Ok(if name == "IS_NULL" {
        value.is_null()
    } else {
        value.is_not_null()
    })
}

/// Check if function name is a conversion helper.
fn translate_function_is_conversion(name: &str) -> bool {
    matches!(
        name,
        "TO_INT"
            | "TO_FLOAT"
            | "TO_NUMBER"
            | "TO_STRING"
            | "TO_DATE"
            | "TO_DATETIME"
            | "TO_TIME"
            | "TO_BOOLEAN"
    )
}

/// Handle the explicit conversion helpers.
fn translate_function_conversion(name: &str, args: &[Expr]) -> Result<Expr> {
    require_args(name, args, 1)?;
    let value = args[0].clone();
    match name {
        "TO_INT" => Ok(trim_string_before_cast(scalar_conversion_source(value)).cast(DataType::Int64)),
        "TO_FLOAT" | "TO_NUMBER" => Ok(trim_string_before_cast(scalar_conversion_source(value)).cast(DataType::Float64)),
        "TO_STRING" => Ok(value.map(
            |column| {
                if column.dtype() == &DataType::Time {
                    return Ok(column.as_materialized_series().time()?.to_string("%H:%M:%S%.f").into_column());
                }
                column.cast(&DataType::String)
            },
            |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
        )),
        "TO_DATE" => Ok(parse_temporal_expr(value, DataType::Date, None)),
        "TO_DATETIME" => Ok(parse_temporal_expr(
            value,
            DataType::Datetime(TimeUnit::Microseconds, None),
            None,
        )),
        "TO_TIME" => Ok(parse_temporal_expr(value, DataType::Time, None)),
        "TO_BOOLEAN" => Ok(cast_to_boolean_with_text(scalar_conversion_source(value))),
        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}

/// Polars casts Struct fields recursively; numeric/Boolean helpers require scalar results.
fn scalar_conversion_source(expr: Expr) -> Expr {
    let validate = |dtype: &DataType| {
        if matches!(dtype, DataType::List(_) | DataType::Array(..) | DataType::Struct(_)) {
            Err(polars_err!(ComputeError: "numeric/Boolean conversion helpers do not accept collection inputs"))
        } else {
            Ok(())
        }
    };
    expr.map(
        move |column| {
            validate(column.dtype())?;
            Ok(column)
        },
        move |_, field| {
            validate(field.dtype())?;
            materialized_output_field(field)
        },
    )
}

/// Simplified validation patterns shared with the RegexValidate shortcuts.
const SQL_EMAIL_PATTERN: &str = r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$";
const SQL_URL_PATTERN: &str = r"^(https?|ftp)://[^\s/$.?#][^\s]*$";
const SQL_UUID_PATTERN: &str =
    r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$";
const SQL_US_PHONE_PATTERN: &str =
    r"^(\+1[-.\s]?)?\(?\d{3}\)?[-.\s]?\d{3}[-.\s]?\d{4}$";
const SQL_INTL_PHONE_PATTERN: &str = r"^\+[1-9]\d{1,14}$";

/// Check if function name is a whole-value validation helper.
fn translate_function_is_validation(name: &str) -> bool {
    matches!(
        name,
        "IS_EMAIL" | "IS_URL" | "IS_UUID" | "IS_PHONE" | "IS_NUMERIC" | "IS_ALPHA"
            | "IS_ALPHANUMERIC"
    )
}

/// Full-value validation check, false for null values.
fn translate_function_validation(name: &str, args: &[Expr]) -> Result<Expr> {
    require_args(name, args, 1)?;
    if name == "IS_NUMERIC" {
        return Ok(args[0].clone().map(
            |column| {
                if column.dtype().is_numeric() {
                    return Ok(column.is_not_null().into_column());
                }
                let name = column.name().clone();
                if column.dtype().is_string() {
                    let values = BooleanChunked::from_iter_values(name, column.str()?.iter().map(|value| {
                        value.is_some_and(|text| {
                            text.trim().parse::<f64>().is_ok_and(|number| number.is_finite())
                        })
                    }));
                    Ok(values.into_column())
                } else {
                    Ok(Column::new_scalar(name, Scalar::from(false), column.len()))
                }
            },
            |_, field| Ok(Field::new(field.name().clone(), DataType::Boolean)),
        ));
    }
    let text = validation_text_source(args[0].clone());
    if name == "IS_PHONE" {
        return Ok(text
            .clone()
            .str()
            .contains(lit(SQL_US_PHONE_PATTERN), true)
            .or(text.str().contains(lit(SQL_INTL_PHONE_PATTERN), true))
            .fill_null(lit(false)));
    }
    let text = text.str();
    let pattern = match name {
        "IS_EMAIL" => SQL_EMAIL_PATTERN,
        "IS_URL" => SQL_URL_PATTERN,
        "IS_UUID" => SQL_UUID_PATTERN,
        "IS_ALPHA" => r"^\p{L}+$",
        "IS_ALPHANUMERIC" => r"^[\p{L}\p{N}]+$",
        _ => return Err(ExpressionError::UnknownFunction(name.to_string())),
    };
    Ok(text.contains(lit(pattern), true).fill_null(lit(false)))
}

/// Restrict a validation helper to text values; other dtypes become null and
/// therefore answer false after the regex result is filled.
fn validation_text_source(expr: Expr) -> Expr {
    expr.map(
        |column| {
            let name = column.name().clone();
            if column.dtype().is_string() {
                return Ok(column);
            }
            Ok(Column::full_null(name, column.len(), &DataType::String))
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
    )
}

/// Check if function name is a regex helper.
fn translate_function_is_regex(name: &str) -> bool {
    matches!(
        name,
        "REGEX_REPLACE"
            | "REGEXP_REPLACE"
            | "REGEX_EXTRACT"
            | "REGEXP_EXTRACT"
            | "REGEXP_SUBSTR"
            | "REGEX_MATCH"
            | "REGEXP_MATCH"
            | "REGEXP_LIKE"
            | "RLIKE"
            | "REGEXP_MATCHES"
            | "REGEXP_INSTR"
    )
}

/// Handle regex replacement and single-match extraction.
fn translate_function_regex(
    func: &sqlparser::ast::Function,
    name: &str,
    args: &[Expr],
) -> Result<Expr> {
    match name {
        "REGEX_REPLACE" | "REGEXP_REPLACE" => {
            if args.len() == 4 {
                let pattern = regex_replace_flagged_pattern(func, name, args[1].clone())?;
                return Ok(sql_regex_replace(args[0].clone(), pattern, args[2].clone()));
            }
            require_args(name, args, 3)?;
            Ok(sql_regex_replace(args[0].clone(), args[1].clone(), args[2].clone()))
        }
        "REGEX_EXTRACT" | "REGEXP_EXTRACT" => {
            if args.len() < 2 || args.len() > 3 {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 3,
                    actual: args.len(),
                });
            }
            let group = if args.len() == 3 {
                usize::try_from(function_argument_i64(func, 2).ok_or_else(|| {
                    ExpressionError::UnsupportedOperation(format!(
                        "{name} capture group must be a literal non-negative integer"
                    ))
                })?)
                .map_err(|_| {
                    ExpressionError::UnsupportedOperation(format!(
                        "{name} capture group must be a literal non-negative integer"
                    ))
                })?
            } else {
                0
            };
            Ok(string_pattern_input(args[0].clone()).str().extract(args[1].clone(), group))
        }
        "REGEXP_SUBSTR" => {
            require_args(name, args, 2)?;
            Ok(string_pattern_input(args[0].clone()).str().extract(args[1].clone(), 0))
        }
        "REGEXP_INSTR" => {
            require_args(name, args, 2)?;
            Ok(expression_regex_position(string_pattern_input(args[0].clone()), args[1].clone()))
        }
        "REGEX_MATCH" | "REGEXP_MATCH" | "REGEXP_MATCHES" | "REGEXP_LIKE" | "RLIKE" => {
            require_args(name, args, 2)?;
            Ok(string_pattern_input(args[0].clone()).str().contains(args[1].clone(), true))
        }
        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}

/// Check if function name is a conditional function
fn translate_function_is_conditional(name: &str) -> bool {
    matches!(name, "COALESCE" | "NULLIF" | "IF" | "IFF" | "IIF" | "IFNULL" | "NVL" | "NVL2")
}

/// Handle conditional function translation
fn translate_function_conditional(name: &str, args: &[Expr]) -> Result<Expr> {
    match name {
        "COALESCE" => {
            if args.is_empty() {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: name.to_string(),
                    expected: 1,
                    actual: 0,
                });
            }
            let Some(last_arg) = args.last() else {
                return Err(ExpressionError::InvalidArgumentCount {
                    function: "COALESCE".to_string(),
                    expected: 1,
                    actual: 0,
                });
            };
            let mut result = last_arg.clone();
            for arg in args.iter().rev().skip(1) {
                result = when(arg.clone().is_not_null())
                    .then(arg.clone())
                    .otherwise(result);
            }
            Ok(result)
        }
        "NULLIF" => {
            // Both sides compare in a common type, decided at run time: a number beside
            // text reads the text as that number (strictly), otherwise the supertype;
            // the first argument is returned in that type, NULL where the two are equal.
            require_args(name, args, 2)?;
            Ok(polars_lazy::dsl::as_struct(vec![args[0].clone().alias("a"), args[1].clone().alias("b")]).map(
                |column| {
                    let name = column.name().clone();
                    let pair = column.struct_()?;
                    let (left, right) = (pair.field_by_name("a")?, pair.field_by_name("b")?);
                    let target = nullif_comparison_type(left.dtype(), right.dtype())?;
                    let cast = |value: Series| {
                        if target.is_unsigned_integer() {
                            value.cast_with_options(&target, polars_core::chunked_array::cast::CastOptions::Overflowing)
                        } else {
                            value.strict_cast(&target)
                        }
                    };
                    let left = cast(left)?;
                    let right = cast(right)?;
                    let equal = left.equal(&right)?.fill_null_with_values(false)?;
                    let keep = !&equal;
                    let nulls = Series::full_null(name.clone(), left.len(), &target);
                    Ok(left.zip_with(&keep, &nulls)?.with_name(name).into_column())
                },
                |_, field| {
                    let DataType::Struct(fields) = field.dtype() else { return Ok(field.clone()) };
                    let (Some(left), Some(right)) = (fields.first(), fields.get(1)) else { return Ok(field.clone()) };
                    // Literal operands are still unresolved here; give them concrete types.
                    let left = left.dtype().clone().materialize_unknown(false)?;
                    let right = right.dtype().clone().materialize_unknown(false)?;
                    Ok(Field::new(field.name().clone(), nullif_comparison_type(&left, &right)?))
                },
            ))
        }
        "IF" | "IFF" | "IIF" => {
            require_args(name, args, 3)?;
            // A literal NULL condition has Null dtype; `when` requires Boolean.
            let condition = args[0].clone().cast(DataType::Boolean);
            Ok(when(condition)
                .then(args[1].clone())
                .otherwise(args[2].clone()))
        }
        "NVL2" => {
            // NVL2(x, a, b): a when x is not NULL, otherwise b.
            require_args(name, args, 3)?;
            Ok(when(args[0].clone().is_not_null())
                .then(args[1].clone())
                .otherwise(args[2].clone()))
        }
        "IFNULL" | "NVL" => {
            require_args(name, args, 2)?;
            let value = args[0].clone();
            Ok(when(value.clone().is_not_null())
                .then(value)
                .otherwise(args[1].clone()))
        }
        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}

const SQL_DATE_PARSE_FORMAT: &str = "%Y-%m-%d";
const SQL_DATETIME_PARSE_FORMAT: &str = "%Y-%m-%d %H:%M:%S";
const SQL_TIME_PARSE_FORMAT: &str = "%H:%M:%S%.f";
const AMBIGUOUS_TIME_POLICY_RAISE: &str = "raise";

fn temporal_parse_options(format: Option<&str>, strict: bool) -> StrptimeOptions {
    StrptimeOptions {
        format: format.map(Into::into),
        strict,
        exact: true,
        cache: true,
    }
}

fn time_bucket_width(func: &sqlparser::ast::Function, name: &str) -> Result<(i64, i64)> {
    let Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
        sqlparser::ast::Expr::Interval(interval),
    ))) = func.args.first()
    else {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} bucket width must be a literal INTERVAL"
        )));
    };
    let duration = interval_duration(interval)?;
    let const_day = 86_400_000_000_i64;
    let mut months = 0_i64;
    let mut micros = 0_i64;
    let bytes = duration.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let start = index;
        while index < bytes.len() && (bytes[index] as char).is_ascii_digit() { index += 1; }
        let amount: i64 = duration[start..index].parse().map_err(|_| {
            ExpressionError::UnsupportedOperation("TIME_BUCKET width amount must be a whole number".to_string())
        })?;
        let unit_start = index;
        while index < bytes.len() && (bytes[index] as char).is_ascii_alphabetic() { index += 1; }
        let unit = &duration[unit_start..index];
        let (target, factor): (&mut i64, i64) = match unit {
            "y" => (&mut months, 12),
            "mo" => (&mut months, 1),
            "w" => (&mut micros, 7 * const_day),
            "d" => (&mut micros, const_day),
            "h" => (&mut micros, 3_600_000_000),
            "m" => (&mut micros, 60_000_000),
            "s" => (&mut micros, 1_000_000),
            _ => {
                return Err(ExpressionError::UnsupportedOperation(format!(
                    "TIME_BUCKET width unit '{unit}' is not supported"
                )))
            }
        };
        *target = target.checked_add(amount.checked_mul(factor).ok_or_else(|| {
            ExpressionError::UnsupportedOperation("TIME_BUCKET width is too large".to_string())
        })?).ok_or_else(|| ExpressionError::UnsupportedOperation("TIME_BUCKET width is too large".to_string()))?;
    }
    if months > 0 && micros > 0 {
        return Err(ExpressionError::UnsupportedOperation(
            "TIME_BUCKET month widths cannot have day or time components".to_string(),
        ));
    }
    if months <= 0 && micros <= 0 {
        return Err(ExpressionError::UnsupportedOperation("TIME_BUCKET period must be greater than 0".to_string()));
    }
    Ok((months, micros))
}

fn epoch_date() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap_or(chrono::NaiveDate::MIN)
}

fn days_to_date(days: i64) -> Option<chrono::NaiveDate> {
    epoch_date().checked_add_signed(chrono::TimeDelta::days(days))
}

fn months_since_1970(date: chrono::NaiveDate) -> i64 {
    use chrono::Datelike as _;
    i64::from(date.year() - 1970) * 12 + i64::from(date.month()) - 1
}

fn months_to_first_date(months: i64) -> Option<chrono::NaiveDate> {
    let year = 1970 + months.div_euclid(12);
    let month = u32::try_from(months.rem_euclid(12) + 1).ok()?;
    chrono::NaiveDate::from_ymd_opt(i32::try_from(year).ok()?, month, 1)
}

/// Floor `value` to a bucket of `width` anchored at `origin`, as DuckDB does.
fn floor_bucket(value: i64, width: i64, origin: i64) -> Option<i64> {
    let origin = origin % width;
    let value = value.checked_sub(origin)?;
    let mut result = (value / width).checked_mul(width)?;
    if value < 0 && value % width != 0 {
        result = result.checked_sub(width)?;
    }
    result.checked_add(origin)
}

fn time_bucket_column(
    column: &Column,
    origin: Option<&Column>,
    width_months: Option<i32>,
    width_micros: Option<i64>,
) -> PolarsResult<Column> {
    let const_day = 86_400_000_000_i64;
    let micros_at = |index: usize| -> PolarsResult<Option<i64>> {
        let Some(origin) = origin else { return Ok(Some(10_959 * const_day)); };
        let value = origin.get(if origin.len() == 1 { 0 } else { index })?;
        Ok(match value {
            AnyValue::Null => None,
            AnyValue::Date(days) => Some(i64::from(days) * const_day),
            AnyValue::Datetime(value, unit, _) | AnyValue::DatetimeOwned(value, unit, _) => Some(match unit {
                TimeUnit::Milliseconds => value.saturating_mul(1_000),
                TimeUnit::Microseconds => value,
                TimeUnit::Nanoseconds => value / 1_000,
            }),
            other => return Err(PolarsError::ComputeError(
                format!("TIME_BUCKET origin must be a DATE or TIMESTAMP, got {}", other.dtype()).into(),
            )),
        })
    };
    let months_at = |index: usize| -> PolarsResult<Option<i64>> {
        let Some(origin) = origin else { return Ok(Some(360)); };
        let value = origin.get(if origin.len() == 1 { 0 } else { index })?;
        Ok(match value {
            AnyValue::Null => None,
            AnyValue::Date(days) => days_to_date(i64::from(days)).map(months_since_1970),
            AnyValue::Datetime(value, unit, _) | AnyValue::DatetimeOwned(value, unit, _) => {
                let micros = match unit {
                    TimeUnit::Milliseconds => value.saturating_mul(1_000),
                    TimeUnit::Microseconds => value,
                    TimeUnit::Nanoseconds => value / 1_000,
                };
                chrono::DateTime::from_timestamp_micros(micros).map(|moment| months_since_1970(moment.date_naive()))
            }
            other => return Err(PolarsError::ComputeError(
                format!("TIME_BUCKET origin must be a DATE or TIMESTAMP, got {}", other.dtype()).into(),
            )),
        })
    };
    let name = column.name().clone();
    match column.dtype() {
        DataType::Date => {
            let physical = column.cast(&DataType::Int32)?;
            let mut values = Vec::with_capacity(column.len());
            for (index, value) in physical.i32()?.iter().enumerate() {
                let Some(days) = value else { values.push(None); continue; };
                let date = days_to_date(i64::from(days)).ok_or_else(|| polars_err!(ComputeError: "TIME_BUCKET date is out of range"))?;
                let bucketed = if let Some(width) = width_months {
                    let Some(origin) = months_at(index)? else { values.push(None); continue; };
                    floor_bucket(months_since_1970(date), i64::from(width), origin)
                        .and_then(months_to_first_date)
                        .ok_or_else(|| polars_err!(ComputeError: "TIME_BUCKET date is out of range"))?
                } else {
                    let Some(origin) = micros_at(index)? else { values.push(None); continue; };
                    floor_bucket(i64::from(days) * const_day, width_micros.unwrap_or(1), origin)
                        .and_then(|micros| chrono::DateTime::from_timestamp_micros(micros))
                        .map(|moment| moment.date_naive())
                        .ok_or_else(|| polars_err!(ComputeError: "TIME_BUCKET date is out of range"))?
                };
                let days = bucketed.signed_duration_since(epoch_date()).num_days();
                values.push(Some(i32::try_from(days).map_err(|_| polars_err!(ComputeError: "TIME_BUCKET date is out of range"))?));
            }
            Ok(Int32Chunked::from_iter_options(name, values.into_iter()).into_date().into_column())
        }
        DataType::Datetime(unit, _) => {
            let physical = column.cast(&DataType::Int64)?;
            let mut values = Vec::with_capacity(column.len());
            for (index, value) in physical.i64()?.iter().enumerate() {
                let Some(value) = value else { values.push(None); continue; };
                let micros = match unit {
                    TimeUnit::Milliseconds => value.saturating_mul(1_000),
                    TimeUnit::Microseconds => value,
                    TimeUnit::Nanoseconds => value / 1_000,
                };
                let bucketed = if let Some(width) = width_months {
                    let Some(origin) = months_at(index)? else { values.push(None); continue; };
                    let moment = chrono::DateTime::from_timestamp_micros(micros)
                        .ok_or_else(|| polars_err!(ComputeError: "TIME_BUCKET timestamp is out of range"))?;
                    let date = floor_bucket(months_since_1970(moment.date_naive()), i64::from(width), origin)
                        .and_then(months_to_first_date)
                        .ok_or_else(|| polars_err!(ComputeError: "TIME_BUCKET timestamp is out of range"))?;
                    date.and_hms_opt(0, 0, 0).ok_or_else(|| polars_err!(ComputeError: "TIME_BUCKET timestamp is out of range"))?
                        .and_utc().timestamp_micros()
                } else {
                    let Some(origin) = micros_at(index)? else { values.push(None); continue; };
                    floor_bucket(micros, width_micros.unwrap_or(1), origin)
                        .ok_or_else(|| polars_err!(ComputeError: "TIME_BUCKET timestamp is out of range"))?
                };
                let value = match unit {
                    TimeUnit::Milliseconds => bucketed / 1_000,
                    TimeUnit::Microseconds => bucketed,
                    TimeUnit::Nanoseconds => bucketed.saturating_mul(1_000),
                };
                values.push(Some(value));
            }
            Ok(Int64Chunked::from_iter_options(name, values.into_iter()).into_datetime(*unit, None).into_column())
        }
        DataType::Time => Err(polars_err!(ComputeError: "TIME_BUCKET requires a DATE or TIMESTAMP input")),
        DataType::Null => Ok(Column::new_scalar(name, Scalar::null(DataType::Null), column.len())),
        other => Err(polars_err!(ComputeError: "TIME_BUCKET requires a DATE or TIMESTAMP input, got {other}")),
    }
}

/// Integer casts keep native numeric truncation but read text with exact decimal
/// rounding, as DuckDB does (`CAST('42.5' AS INTEGER)` is 43).
fn cast_text_to_integer(expr: Expr, target: DataType) -> Expr {
    let unsigned = target.is_unsigned_integer();
    let (min, max): (i128, i128) = match target {
        DataType::Int8 => (i128::from(i8::MIN), i128::from(i8::MAX)),
        DataType::Int16 => (i128::from(i16::MIN), i128::from(i16::MAX)),
        DataType::Int32 => (i128::from(i32::MIN), i128::from(i32::MAX)),
        DataType::Int64 => (i128::from(i64::MIN), i128::from(i64::MAX)),
        DataType::UInt8 => (0, i128::from(u8::MAX)),
        DataType::UInt16 => (0, i128::from(u16::MAX)),
        DataType::UInt32 => (0, i128::from(u32::MAX)),
        DataType::UInt64 => (0, i128::from(u64::MAX)),
        _ => (i128::MIN, i128::MAX),
    };
    let field_target = target.clone();
    expr.map(
        move |column| {
            if !column.dtype().is_string() {
                return column.cast(&target);
            }
            let name = column.name().clone();
            let parsed = column
                .str()?
                .iter()
                .map(|value| value.and_then(crate::adapters::parse_integer_text));
            if unsigned {
                let values = parsed
                    .map(|value| value.filter(|value| (0..=max).contains(value)).and_then(|value| u64::try_from(value).ok()));
                Ok(UInt64Chunked::from_iter_options(name, values).cast(&target)?.into_column())
            } else {
                let values = parsed
                    .map(|value| value.filter(|value| (min..=max).contains(value)).and_then(|value| i64::try_from(value).ok()));
                Ok(Int64Chunked::from_iter_options(name, values).cast(&target)?.into_column())
            }
        },
        move |_, field| Ok(Field::new(field.name().clone(), field_target.clone())),
    )
}

fn parse_temporal_expr(expr: Expr, target: DataType, format: Option<&str>) -> Expr {
    parse_temporal_expr_with(expr, target, temporal_parse_options(format, true))
}

fn parse_temporal_expr_with(expr: Expr, target: DataType, options: StrptimeOptions) -> Expr {
    match target {
        DataType::Date => {
            let default_format = options.format.as_deref().is_none_or(|format| format == SQL_DATE_PARSE_FORMAT);
            expr
            .map(
                move |column| {
                    let column = if matches!(column.dtype(), DataType::Datetime(_, _)) {
                        column.cast(&DataType::Date)?
                    } else {
                        column
                    };
                    let text = column.cast(&DataType::String)?;
                    if !default_format {
                        return Ok(text);
                    }
                    // A complete ISO timestamp casts to its date, as in PostgreSQL and
                    // DuckDB (`'2024-02-29 13:45:00'` is 2024-02-29).
                    let dates = text.str()?.iter().map(|value| {
                        value.map(|value| {
                            let normalized = crate::adapters::normalize_timestamp_timezone(value);
                            match crate::adapters::iso_timestamp_date(&normalized) {
                                Some(date) => date.to_string(),
                                None => normalized,
                            }
                        })
                    });
                    Ok(StringChunked::from_iter_options(text.name().clone(), dates).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            )
            .str()
            .strip_chars(lit(NULL))
            .str()
            .to_date(options)
        }
        DataType::Time => cast_to_string_preserving_time(expr.map(
            |column| {
                if matches!(column.dtype(), DataType::Datetime(_, _)) {
                    column.cast(&DataType::Time)
                } else {
                    Ok(column)
                }
            },
            |_, field| {
                let source = field.dtype().clone().materialize_unknown(false)?;
                Ok(Field::new(field.name().clone(), if matches!(source, DataType::Datetime(_, _)) {
                    DataType::Time
                } else { source }))
            },
        ))
            .map(
                |column| {
                    let name = column.name().clone();
                    let values = column.str()?.iter().map(|value| {
                        value.map(crate::adapters::timestamp_time_text)
                    });
                    Ok(StringChunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            )
            .str()
            .strip_chars(lit(NULL))
            .str()
            .to_time(options),
        DataType::Datetime(time_unit, time_zone) => expr
            .cast(DataType::String)
            .map(
                |column| {
                    let name = column.name().clone();
                    let values = column.str()?.iter().map(|value| {
                        value.map(crate::adapters::normalize_timestamp_timezone)
                    });
                    Ok(StringChunked::from_iter_options(name, values).into_column())
                },
                |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
            )
            .str()
            .strip_chars(lit(NULL))
            .str()
            .to_datetime(
                Some(time_unit),
                time_zone,
                options,
                lit(AMBIGUOUS_TIME_POLICY_RAISE),
            ),
        other => expr.cast(other),
    }
}

/// Check if function name is a value-format check.
fn translate_function_is_type_check(name: &str) -> bool {
    matches!(name, "IS_DATE" | "IS_DATETIME" | "IS_BOOLEAN")
}

/// Handle value-format checks: does the value read as a date, datetime, or
/// boolean the way `ToDate`, `ToDateTime`, and `ToBoolean` read it by default?
/// A value that does not, or a null, answers false instead of failing the query
/// the way a strict `CAST` does.
fn translate_function_type_check(name: &str, args: &[Expr]) -> Result<Expr> {
    require_args(name, args, 1)?;
    let value = args[0].clone();
    match name {
        "IS_DATE" => Ok(parse_temporal_expr_with(
            value,
            DataType::Date,
            temporal_parse_options(Some(SQL_DATE_PARSE_FORMAT), false),
        )
        .is_not_null()),
        "IS_DATETIME" => {
            let base = parse_temporal_expr_with(
                value.clone(),
                DataType::Datetime(TimeUnit::Microseconds, None),
                temporal_parse_options(Some(SQL_DATETIME_PARSE_FORMAT), false),
            );
            let fractional = parse_temporal_expr_with(
                value,
                DataType::Datetime(TimeUnit::Microseconds, None),
                temporal_parse_options(Some("%Y-%m-%d %H:%M:%S%.f"), false),
            );
            Ok(base.is_not_null().or(fractional.is_not_null()))
        }
        "IS_BOOLEAN" => {
            let spellings = cast_to_boolean_with_text(value.clone().cast(DataType::String))
                .is_not_null();
            Ok(spellings.or(numeric_zero_or_one(value)).fill_null(lit(false)))
        }
        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}

/// Boolean true for numeric columns holding exactly 0 or 1, null elsewhere.
fn numeric_zero_or_one(expr: Expr) -> Expr {
    expr.map(
        |column| {
            let name = column.name().clone();
            if !column.dtype().is_numeric() {
                return Ok(Column::full_null(name, column.len(), &DataType::Boolean));
            }
            let numeric = column.cast(&DataType::Float64)?;
            let values = numeric.f64()?.iter()
                .map(|value| value.map(|value| value == 0.0 || value == 1.0));
            Ok(BooleanChunked::from_iter_options(name, values).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Boolean)),
    )
}

fn translate_try_cast(
    expr: &sqlparser::ast::Expr,
    data_type: &sqlparser::ast::DataType,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let polars_type = sql_type_to_polars(data_type)?;
    if matches!(polars_type, DataType::Date | DataType::Time | DataType::Datetime(_, _)) {
        let translated = translate_inner(expr, now_utc)?;
        let translated = if matches!(polars_type, DataType::Datetime(_, _)) {
            translated.cast(DataType::String).str().replace_all(
                lit(r"^(\s*\d{4}-\d{2}-\d{2})T"),
                lit("${1} "),
                false,
            ).str().replace_all(
                lit(r"^(\s*\d{4}-\d{2}-\d{2})\s*$"),
                lit("${1} 00:00:00"),
                false,
            )
        } else {
            translated
        };
        let format = match polars_type {
            DataType::Date => Some(SQL_DATE_PARSE_FORMAT),
            DataType::Time => Some(SQL_TIME_PARSE_FORMAT),
            _ => Some("%Y-%m-%d %H:%M:%S%.f"),
        };
        return Ok(parse_temporal_expr_with(
            translated,
            polars_type,
            temporal_parse_options(format, false),
        ));
    }
    translate_cast(expr, data_type, true, now_utc)
}

fn translate_cast(
    expr: &sqlparser::ast::Expr,
    data_type: &sqlparser::ast::DataType,
    try_cast: bool,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let polars_type = sql_type_to_polars(data_type)?;
    if let DataType::List(inner) = &polars_type {
        // `CAST([] AS INT[])`: the cast gives the empty literal its element type.
        if matches!(expr, sqlparser::ast::Expr::Array(array) if array.elem.is_empty()) {
            let empty = Series::new_empty(PlSmallStr::EMPTY, inner);
            return Ok(lit(empty.implode().map_err(|error| ExpressionError::EvaluationError(error.to_string()))?.into_series()).first());
        }
        // Element-wise cast for list sources. A scalar (including text like `[1,2]`,
        // which DuckDB parses) is not a list: wrapping it into a one-element list hid
        // the mistake, and TRY_CAST reports NULL instead.
        return Ok(cast_to_list_source(translate_inner(expr, now_utc)?, polars_type, try_cast));
    }
    let mut translated = translate_inner(expr, now_utc)?;
    if needs_trim_before_cast(&polars_type) {
        translated = match expr {
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)) => {
                lit(text.trim().to_string())
            }
            // A value literal is numeric, boolean, or null; it has no surrounding whitespace
            // and its expression has no output type for the map wrapper.
            sqlparser::ast::Expr::Value(_) => translated,
            // A computed text expression such as `COALESCE(' 5 ', '0')` is not a bare
            // column, but the cast still has to trim it; without this branch the whitespace
            // reached the integer cast and became null.
            _ => trim_string_before_cast(translated),
        };
    }
    if polars_type == DataType::Boolean {
        return Ok(cast_to_boolean_with_text(translated));
    }
    if matches!(polars_type, DataType::Decimal(..)) {
        return Ok(cast_boolean_to_decimal(translated, polars_type));
    }
    if polars_type == DataType::Binary {
        return Ok(translated.cast(DataType::Binary));
    }
    if polars_type == DataType::String {
        return cast_to_character_type(translated, data_type);
    }
    let numeric_literal = matches!(
        expr,
        sqlparser::ast::Expr::Value(
            sqlparser::ast::Value::Number(_, _)
                | sqlparser::ast::Value::Boolean(_)
        )
    );
    if polars_type.is_integer() && !numeric_literal {
        return Ok(cast_text_to_integer(translated, polars_type));
    }
    Ok(parse_temporal_expr(translated, polars_type, None))
}

/// Cast to a list only from a list/null source; TRY_CAST gives a typed NULL list for
/// anything else, while CAST names the source type and the `ARRAY[value]` spelling.
fn cast_to_list_source(expr: Expr, target: DataType, try_cast: bool) -> Expr {
    let field_target = target.clone();
    expr.map(
        move |column| match column.dtype() {
            DataType::List(_) | DataType::Array(..) | DataType::Null => column.cast(&target),
            _ if try_cast => Ok(Column::full_null(column.name().clone(), column.len(), &target)),
            dtype => Err(PolarsError::ComputeError(
                format!(
                    "cannot cast {dtype} to {target}: CAST to a list requires a list source (use ARRAY[value] for a one-element list)"
                )
                .into(),
            )),
        },
        move |_, field| Ok(Field::new(field.name().clone(), field_target.clone())),
    )
}

/// `CAST(bool AS DECIMAL)`: Polars refuses Boolean to Decimal, so true/false go through
/// Int64 first (true is 1, false is 0), as DuckDB reads them.
fn cast_boolean_to_decimal(expr: Expr, dtype: DataType) -> Expr {
    let target = dtype.clone();
    expr.map(
        move |column| {
            if column.dtype() == &DataType::Boolean {
                return column.cast(&DataType::Int64)?.cast(&target);
            }
            column.cast(&target)
        },
        move |_, field| Ok(Field::new(field.name().clone(), dtype.clone())),
    )
}

/// The generic Polars TIME cast formats only whole seconds, losing data on round trips.
fn cast_series_to_text(series: &Series) -> PolarsResult<StringChunked> {
    let text = series.cast(&DataType::String)?;
    let strings = text.str()?;
    if matches!(series.dtype(), DataType::Float32 | DataType::Float64) {
        let values: Vec<Option<String>> = strings
            .iter()
            .map(|value| value.map(|value| if value == "NaN" { "nan".to_string() } else { value.to_string() }))
            .collect();
        return Ok(StringChunked::from_iter_options(series.name().clone(), values.into_iter()));
    }
    Ok(strings.clone())
}

pub(crate) fn cast_to_string_preserving_time(expr: Expr) -> Expr {
    expr.map(
        |column| {
            if column.dtype() == &DataType::Time {
                return Ok(column.as_materialized_series().time()?.to_string("%H:%M:%S%.f").into_column());
            }
            if matches!(column.dtype(), DataType::List(_) | DataType::Array(..)) {
                return Ok(list_to_text(column.as_materialized_series())?.into_column());
            }
            Ok(cast_series_to_text(column.as_materialized_series())?.into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::String)),
    )
}

/// Serialize a list as a JSON array, with an empty list becoming NULL.
fn list_to_json(series: &Series) -> PolarsResult<StringChunked> {
    let lists = if let DataType::Array(inner, _) = series.dtype() {
        series.cast(&DataType::List(inner.clone()))?
    } else {
        series.clone()
    };
    let values = lists
        .list()?
        .amortized_iter()
        .map(|row| {
            let row = row.map(|element| element.as_ref().clone());
            row.map(|elements| -> PolarsResult<Option<String>> {
                if elements.is_empty() {
                    return Ok(None);
                }
                let items = elements
                    .iter()
                    .map(|value| json_from_any(value))
                    .collect::<PolarsResult<Vec<_>>>()?;
                Ok(Some(render_json(&serde_json::Value::Array(items))))
            })
            .transpose()
        })
        .collect::<PolarsResult<Vec<_>>>()?;
    Ok(StringChunked::from_iter_options(series.name().clone(), values.into_iter().flatten()))
}

/// Serialize a list of `{k, v}` structs as a JSON object. A NULL key is an error;
/// an empty list becomes NULL.
fn list_of_pairs_to_json(series: &Series) -> PolarsResult<StringChunked> {
    let values = series
        .list()?
        .amortized_iter()
        .map(|row| {
            let row = row.map(|element| element.as_ref().clone());
            row.map(|elements| -> PolarsResult<Option<String>> {
                if elements.is_empty() {
                    return Ok(None);
                }
                let pairs = elements.struct_()?;
                let keys = pairs.field_by_name("k")?;
                let values = pairs.field_by_name("v")?;
                let mut object = serde_json::Map::new();
                for index in 0..elements.len() {
                    let key = keys.get(index)?;
                    let key = match key {
                        AnyValue::Null => {
                            return Err(polars::error::PolarsError::ComputeError(
                                "JSON_GROUP_OBJECT key cannot be NULL".into(),
                            ))
                        }
                        AnyValue::String(key) => key.to_string(),
                        AnyValue::StringOwned(key) => key.to_string(),
                        other => {
                            return Err(polars::error::PolarsError::ComputeError(
                                format!("JSON_GROUP_OBJECT key must be text, got {}", other.dtype()).into(),
                            ))
                        }
                    };
                    object.insert(key, json_from_any(values.get(index)?)?);
                }
                Ok(Some(render_json(&serde_json::Value::Object(object))))
            })
            .transpose()
        })
        .collect::<PolarsResult<Vec<_>>>()?;
    Ok(StringChunked::from_iter_options(series.name().clone(), values.into_iter().flatten()))
}

/// A list as DuckDB writes it: `[1, 2, NULL]`, `[a, b]`, `[[1], []]`. Elements use the
/// same text conversion as a scalar cast.
fn struct_to_text(series: &Series) -> PolarsResult<StringChunked> {
    let structs = series.struct_()?;
    let fields = structs.fields_as_series();
    let texts = fields
        .iter()
        .map(cast_series_to_text)
        .collect::<PolarsResult<Vec<_>>>()?;
    let values: Vec<Option<String>> = (0..series.len())
        .map(|row| {
            let parts: Vec<String> = texts
                .iter()
                .map(|text| text.get(row).map_or_else(|| "NULL".to_string(), str::to_string))
                .collect();
            Some(format!("({})", parts.join(", ")))
        })
        .collect();
    Ok(StringChunked::from_iter_options(series.name().clone(), values.into_iter()))
}

fn list_to_text(series: &Series) -> PolarsResult<StringChunked> {
    let lists = if let DataType::Array(inner, _) = series.dtype() {
        series.cast(&DataType::List(inner.clone()))?
    } else {
        series.clone()
    };
    let values: Vec<Option<String>> = lists
        .list()?
        .amortized_iter()
        .map(|row| {
            let row = row.map(|element| element.as_ref().clone());
            row.map(|elements| -> PolarsResult<String> {
                let text = if let DataType::Struct(_) = elements.dtype() {
                    struct_to_text(&elements)?
                } else if matches!(elements.dtype(), DataType::List(_) | DataType::Array(..)) {
                    list_to_text(&elements)?
                } else if elements.dtype() == &DataType::Time {
                    elements.time()?.to_string("%H:%M:%S%.f")
                } else {
                    cast_series_to_text(&elements)?
                };
                let quote_strings = elements.dtype() == &DataType::String;
                let parts: Vec<std::borrow::Cow<'_, str>> = text
                    .iter()
                    .map(|element| match element {
                        None => std::borrow::Cow::Borrowed("NULL"),
                        Some(text) if quote_strings => list_element_text(text),
                        Some(text) => std::borrow::Cow::Borrowed(text),
                    })
                    .collect();
                Ok(format!("[{}]", parts.join(", ")))
            })
            .transpose()
        })
        .collect::<PolarsResult<_>>()?;
    Ok(StringChunked::from_iter_options(series.name().clone(), values.into_iter()))
}

fn cast_to_character_type(expr: Expr, data_type: &sqlparser::ast::DataType) -> Result<Expr> {
    let bounds = crate::character_cast::character_cast_bounds(data_type)?;
    let expr = cast_to_string_preserving_time(expr);
    let Some(bounds) = bounds else { return Ok(expr); };
    let length = lit(bounds.length);
    Ok(if bounds.pad_to_width {
        sql_pad(expr, length, " ".to_string(), false)
    } else {
        expr.str().slice(lit(0_i64), length)
    })
}

/// Polars has no text-to-boolean cast kernel. Parse text with the same default
/// spellings as `ToBoolean`; an unrecognized value is null, matching the other
/// non-strict casts.
fn cast_to_boolean_with_text(expr: Expr) -> Expr {
    expr.map(
        |column| {
            if column.dtype().is_string() {
                let name = column.name().clone();
                let values = column.str()?.iter().map(|value| {
                    value.and_then(|text| {
                        let text = text.trim();
                        if ["true", "yes", "1", "y", "t"].iter().any(|word| text.eq_ignore_ascii_case(word)) {
                            Some(true)
                        } else if ["false", "no", "0", "n", "f"].iter().any(|word| text.eq_ignore_ascii_case(word)) {
                            Some(false)
                        } else {
                            None
                        }
                    })
                });
                return Ok(BooleanChunked::from_iter_options(name, values).into_column());
            }
            column.cast(&DataType::Boolean)
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Boolean)),
    )
}

fn needs_trim_before_cast(target: &DataType) -> bool {
    matches!(
        target,
        DataType::Int8
            | DataType::Int16
            | DataType::Int32
            | DataType::Int64
            | DataType::UInt8
            | DataType::UInt16
            | DataType::UInt32
            | DataType::UInt64
            | DataType::Float32
            | DataType::Float64
            | DataType::Decimal(..)
            | DataType::Date
            | DataType::Time
            | DataType::Datetime(_, _)
    )
}

/// Trim a text expression before a numeric or temporal cast.
///
/// Polars' non-strict cast reads `CAST(' 5 ' AS INT)` as 0; SQL casts ignore
/// surrounding whitespace. Literal text is trimmed in the AST path; this helper
/// also handles computed text while leaving non-string values unchanged.
fn trim_string_before_cast(expr: Expr) -> Expr {
    expr.map(
        |column| {
            if !column.dtype().is_string() {
                return Ok(column);
            }
            let name = column.name().clone();
            let values: Vec<Option<String>> = column
                .str()?
                .iter()
                .map(|value| value.map(|text| text.trim().to_string()))
                .collect();
            Ok(Series::new(name, values).into_column())
        },
        |_, field| materialized_output_field(field),
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "typed-literal translation allocates Polars expressions through external APIs"
    )
)]
fn translate_typed_string(data_type: &sqlparser::ast::DataType, value: &str) -> Result<Expr> {
    let polars_type = sql_type_to_polars(data_type)?;
    if polars_type == DataType::Binary {
        let bytes = value.as_bytes().to_vec();
        let series = Series::new(PlSmallStr::EMPTY, &[bytes.as_slice()]);
        return Ok(lit(series));
    }
    let format = match &polars_type {
        DataType::Date => Some(SQL_DATE_PARSE_FORMAT),
        // Let the datetime parser infer the time layout, as `CAST(... AS TIMESTAMP)`
        // already does, so a typed literal can carry fractional seconds.
        DataType::Datetime(_, _) | DataType::Time => None,
        _ => None,
    };
    let value = if needs_trim_before_cast(&polars_type) {
        lit(value.trim().to_string())
    } else {
        lit(value.to_string())
    };
    if polars_type == DataType::String {
        cast_to_character_type(value, data_type)
    } else {
        Ok(parse_temporal_expr(value, polars_type, format))
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "external SQL and Polars type conversion is not const-compatible"
    )
)]
fn sql_type_to_polars(dt: &sqlparser::ast::DataType) -> Result<DataType> {
    match dt {
        sqlparser::ast::DataType::Int(_)
        | sqlparser::ast::DataType::Integer(_)
        | sqlparser::ast::DataType::BigInt(_) => Ok(DataType::Int64),
        sqlparser::ast::DataType::UnsignedInt(_)
        | sqlparser::ast::DataType::UnsignedInteger(_) => Ok(DataType::UInt32),
        sqlparser::ast::DataType::UnsignedBigInt(_) => Ok(DataType::UInt64),
        sqlparser::ast::DataType::UnsignedTinyInt(_) => Ok(DataType::UInt8),
        sqlparser::ast::DataType::UnsignedSmallInt(_) => Ok(DataType::UInt16),
        sqlparser::ast::DataType::Custom(name, modifiers)
            if modifiers.is_empty() && name.0.len() == 1 =>
        {
            match name.0.first().map(|name| name.value.as_str()) {
                Some(name) if name.eq_ignore_ascii_case("UTINYINT") => Ok(DataType::UInt8),
                Some(name) if name.eq_ignore_ascii_case("USMALLINT") => Ok(DataType::UInt16),
                Some(name) if name.eq_ignore_ascii_case("UINTEGER") => Ok(DataType::UInt32),
                Some(name) if name.eq_ignore_ascii_case("UBIGINT") => Ok(DataType::UInt64),
                _ => Err(ExpressionError::UnsupportedType(format!("{dt}"))),
            }
        }
        sqlparser::ast::DataType::SmallInt(_) => Ok(DataType::Int32),
        sqlparser::ast::DataType::TinyInt(_) => Ok(DataType::Int8),
        sqlparser::ast::DataType::Float(_) | sqlparser::ast::DataType::Real => {
            Ok(DataType::Float32)
        }
        sqlparser::ast::DataType::Double | sqlparser::ast::DataType::DoublePrecision => {
            Ok(DataType::Float64)
        }
        sqlparser::ast::DataType::Boolean => Ok(DataType::Boolean),
        sqlparser::ast::DataType::Blob(_)
        | sqlparser::ast::DataType::Binary(_)
        | sqlparser::ast::DataType::Varbinary(_)
        | sqlparser::ast::DataType::Bytea => Ok(DataType::Binary),
        sqlparser::ast::DataType::Varchar(_)
        | sqlparser::ast::DataType::Char(_)
        | sqlparser::ast::DataType::Text
        | sqlparser::ast::DataType::String(_) => Ok(DataType::String),
        sqlparser::ast::DataType::Date => Ok(DataType::Date),
        sqlparser::ast::DataType::Timestamp(_, _) | sqlparser::ast::DataType::Datetime(_) => {
            Ok(DataType::Datetime(TimeUnit::Microseconds, None))
        }
        sqlparser::ast::DataType::Time(_, _) => Ok(DataType::Time),
        sqlparser::ast::DataType::Decimal(info)
        | sqlparser::ast::DataType::Numeric(info)
        | sqlparser::ast::DataType::Dec(info) => decimal_type(dt, info),
        // `VARCHAR[]`, `INT[]`, `ARRAY<INT>`: a list of the element type.
        sqlparser::ast::DataType::Array(
            sqlparser::ast::ArrayElemTypeDef::SquareBracket(inner) | sqlparser::ast::ArrayElemTypeDef::AngleBracket(inner),
        ) => Ok(DataType::List(Box::new(sql_type_to_polars(inner)?))),
        _ => Err(ExpressionError::UnsupportedType(format!("{dt}"))),
    }
}

/// `DECIMAL(p, s)` as Polars' exact decimal type: precision 1 through 38, scale at most
/// the precision; `DECIMAL(p)` has scale 0 and a bare `DECIMAL` DuckDB's (18, 3).
fn decimal_type(dt: &sqlparser::ast::DataType, info: &sqlparser::ast::ExactNumberInfo) -> Result<DataType> {
    let (precision, scale) = match info {
        sqlparser::ast::ExactNumberInfo::None => (18, 3),
        sqlparser::ast::ExactNumberInfo::Precision(precision) => (*precision, 0),
        sqlparser::ast::ExactNumberInfo::PrecisionAndScale(precision, scale) => (*precision, *scale),
    };
    if !(1..=38).contains(&precision) || scale > precision {
        return Err(ExpressionError::UnsupportedType(format!(
            "{dt}: precision must be 1 through 38 and the scale at most the precision"
        )));
    }
    let to_usize = |value: u64| usize::try_from(value).map_err(|_| ExpressionError::UnsupportedType(format!("{dt}")));
    Ok(DataType::Decimal(to_usize(precision)?, to_usize(scale)?))
}

/// Validate argument count for a function.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "argument rejection allocates a structured error"
    )
)]
fn require_args(func_name: &str, args: &[Expr], expected: usize) -> Result<()> {
    if args.len() != expected {
        return Err(ExpressionError::InvalidArgumentCount {
            function: func_name.to_string(),
            expected,
            actual: args.len(),
        });
    }
    Ok(())
}

struct UnsupportedFeature<'a> {
    function_name: &'a str,
    detail: &'a str,
}

fn unsupported_feature(feature: UnsupportedFeature<'_>) -> ExpressionError {
    ExpressionError::FeatureNotSupported(format!(
        "{} is not supported by the current SQL engine: {}",
        feature.function_name, feature.detail
    ))
}

/// The type `NULLIF` compares and returns in: a number beside text takes the number's
/// type (the text is converted), a NULL beside anything takes the other type, and any
/// other pair uses Polars' common supertype.
fn nullif_comparison_type(left: &DataType, right: &DataType) -> PolarsResult<DataType> {
    Ok(match (left, right) {
        (DataType::Null, other) | (other, DataType::Null) => other.clone(),
        (number, DataType::String) | (DataType::String, number) if number.is_primitive_numeric() => number.clone(),
        (left, right) if left.is_unsigned_integer() && right.is_integer() => left.clone(),
        (left, right) if right.is_unsigned_integer() && left.is_integer() => right.clone(),
        _ => polars_core::utils::try_get_supertype(left, right)?,
    })
}

/// Apply a literal PostgreSQL-style flags argument to a regex replacement pattern.
/// The replacement always covers every match, so `g` must be present; `i` makes the
/// match case-insensitive and `c` keeps it case-sensitive.
fn regex_replace_flagged_pattern(func: &sqlparser::ast::Function, name: &str, pattern: Expr) -> Result<Expr> {
    let flags = match func.args.get(3) {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(flags)),
        ))) => flags.clone(),
        _ => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "{name} flags must be a string literal such as 'g' or 'gi'"
            )))
        }
    };
    if let Some(flag) = flags.chars().find(|flag| !matches!(flag, 'g' | 'i' | 'c')) {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} flag '{flag}' is not supported; use 'g', optionally with 'i' (case-insensitive) or 'c'"
        )));
    }
    if !flags.contains('g') {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} replaces every match; add the 'g' flag ('{flags}g') to say so"
        )));
    }
    // The last of i / c wins, as in PostgreSQL.
    let insensitive = flags.rfind('i').is_some_and(|i| flags.rfind('c').is_none_or(|c| i > c));
    Ok(if insensitive { polars_lazy::dsl::concat_str([lit("(?i)"), pattern], "", false) } else { pattern })
}


/// A text list element as DuckDB writes it: quoted when it is empty, has leading or
/// trailing whitespace, reads as `NULL`, or holds a character that would make the list
/// ambiguous (`, [ ] { } ( ) ' " : = \\`); inside quotes `'` and `\\` are escaped.
fn list_element_text(text: &str) -> std::borrow::Cow<'_, str> {
    let needs_quotes = text.is_empty()
        || text.starts_with(char::is_whitespace)
        || text.ends_with(char::is_whitespace)
        || text.eq_ignore_ascii_case("null")
        || text.contains([',', '[', ']', '{', '}', '(', ')', '\'', '"', ':', '=', '\\']);
    if !needs_quotes {
        return std::borrow::Cow::Borrowed(text);
    }
    let escaped = text.replace('\\', "\\\\").replace('\'', "\\'");
    std::borrow::Cow::Owned(format!("'{escaped}'"))
}
