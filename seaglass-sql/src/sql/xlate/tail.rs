#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "floor planning builds Polars expressions through non-const external APIs"
    )
)]
fn floor_via_truncation(expr: Expr) -> Expr {
    let value = expr.cast(DataType::Float64);
    let truncated = value.clone().cast(DataType::Int64).cast(DataType::Float64);
    when(value.clone().lt(truncated.clone()))
        .then(truncated.clone() - lit(FLOOR_CEIL_STEP))
        .otherwise(truncated)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "ceiling planning builds Polars expressions through non-const external APIs"
    )
)]
fn ceil_via_truncation(expr: Expr) -> Expr {
    let value = expr.cast(DataType::Float64);
    let truncated = value.clone().cast(DataType::Int64).cast(DataType::Float64);
    when(value.clone().gt(truncated.clone()))
        .then(truncated.clone() + lit(FLOOR_CEIL_STEP))
        .otherwise(truncated)
}

const FLOOR_CEIL_STEP: f64 = 1.0;

/// Check if function name is a date function
fn translate_function_is_date(name: &str) -> bool {
    matches!(
        name,
        "NOW"
            | "CURRENT_DATE"
            | "CURRENT_TIME"
            | "CURRENT_TIMESTAMP"
            | "YEAR"
            | "MONTH"
            | "DAY"
            | "HOUR"
            | "MINUTE"
            | "SECOND"
            | "DATE_TRUNC"
            | "DATE_PART"
            | "EXTRACT"
    )
}

/// Handle date function translation.
fn translate_function_date(
    name: &str,
    args: &[Expr],
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    match name {
        // Date constants
        "NOW" | "CURRENT_TIMESTAMP" => {
            require_args(name, args, 0)?;
            let now_utc = now_utc.ok_or_else(|| {
                ExpressionError::EvaluationError(format!(
                    "{name} requires explicit timestamp context; use translate_at(...)"
                ))
            })?;
            Ok(lit(now_utc.naive_utc()))
        }
        "CURRENT_DATE" => {
            require_args(name, args, 0)?;
            let now_utc = now_utc.ok_or_else(|| {
                ExpressionError::EvaluationError(format!(
                    "{name} requires explicit timestamp context; use translate_at(...)"
                ))
            })?;
            Ok(lit(now_utc.date_naive()).cast(DataType::Date))
        }

        // Date extraction functions
        "YEAR" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().year())
        }
        "MONTH" => {
            require_args(name, args, 1)?;
            Ok(args[0].clone().dt().month())
        }
        "DAY" => {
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

        "CURRENT_TIME" | "DATE_TRUNC" | "DATE_PART" | "EXTRACT" => {
            Err(unsupported_feature(UnsupportedFeature {
                function_name: name,
                detail: "this date/time helper is not implemented in the Polars-backed expression translator yet",
            }))
        }

        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}

/// Check if function name is a conditional function
fn translate_function_is_conditional(name: &str) -> bool {
    matches!(name, "COALESCE")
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
        _ => Err(ExpressionError::UnknownFunction(name.to_string())),
    }
}

const SQL_DATE_PARSE_FORMAT: &str = "%Y-%m-%d";
const SQL_DATETIME_PARSE_FORMAT: &str = "%Y-%m-%d %H:%M:%S";
const AMBIGUOUS_TIME_POLICY_RAISE: &str = "raise";

fn strict_temporal_parse_options(format: Option<&str>) -> StrptimeOptions {
    StrptimeOptions {
        format: format.map(Into::into),
        strict: true,
        exact: true,
        cache: true,
    }
}

fn parse_temporal_expr(expr: Expr, target: DataType, format: Option<&str>) -> Expr {
    match target {
        DataType::Date => expr
            .cast(DataType::String)
            .str()
            .to_date(strict_temporal_parse_options(format)),
        DataType::Datetime(time_unit, time_zone) => expr.cast(DataType::String).str().to_datetime(
            Some(time_unit),
            time_zone,
            strict_temporal_parse_options(format),
            lit(AMBIGUOUS_TIME_POLICY_RAISE),
        ),
        other => expr.cast(other),
    }
}

fn translate_cast(
    expr: &sqlparser::ast::Expr,
    data_type: &sqlparser::ast::DataType,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let translated = translate_inner(expr, now_utc)?;
    let polars_type = sql_type_to_polars(data_type)?;
    Ok(parse_temporal_expr(translated, polars_type, None))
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
    let format = match &polars_type {
        DataType::Date => Some(SQL_DATE_PARSE_FORMAT),
        DataType::Datetime(_, _) => Some(SQL_DATETIME_PARSE_FORMAT),
        _ => None,
    };
    Ok(parse_temporal_expr(
        lit(value.to_string()),
        polars_type,
        format,
    ))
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
        sqlparser::ast::DataType::SmallInt(_) => Ok(DataType::Int32),
        sqlparser::ast::DataType::TinyInt(_) => Ok(DataType::Int8),
        sqlparser::ast::DataType::Float(_) | sqlparser::ast::DataType::Real => {
            Ok(DataType::Float32)
        }
        sqlparser::ast::DataType::Double | sqlparser::ast::DataType::DoublePrecision => {
            Ok(DataType::Float64)
        }
        sqlparser::ast::DataType::Boolean => Ok(DataType::Boolean),
        sqlparser::ast::DataType::Varchar(_)
        | sqlparser::ast::DataType::Char(_)
        | sqlparser::ast::DataType::Text
        | sqlparser::ast::DataType::String(_) => Ok(DataType::String),
        sqlparser::ast::DataType::Date => Ok(DataType::Date),
        sqlparser::ast::DataType::Timestamp(_, _) | sqlparser::ast::DataType::Datetime(_) => {
            Ok(DataType::Datetime(TimeUnit::Microseconds, None))
        }
        _ => Err(ExpressionError::UnsupportedType(format!("{dt}"))),
    }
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
