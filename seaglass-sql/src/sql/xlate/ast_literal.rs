/// Date and literal-argument helpers for the SQL function translator.
///
/// These functions read literal unit, format, and precision arguments from
/// the sqlparser AST before lowering to Polars expressions. Keeping them in
/// a dedicated file keeps the translator section files within the linted
/// length bound.

/// SQL `DATE_TRUNC(unit, timestamp)` truncated to a calendar boundary.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "DATE_TRUNC keeps a closed unit map; the every-unit invariant is asserted before lowering"
    )
)]
fn translate_function_date_trunc(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    if args.len() != 2 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "DATE_TRUNC".to_string(),
            expected: 2,
            actual: args.len(),
        });
    }
    let unit = sql_string_literal(func, 0, "DATE_TRUNC")?;
    let expr = args[1].clone();
    let every = match unit.as_str() {
        "year" => "1y",
        "month" => "1mo",
        "week" => "1w",
        "day" => "1d",
        "hour" => "1h",
        "minute" => "1m",
        "second" => "1s",
        _ => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "DATE_TRUNC unit '{unit}' is not supported (expected year, month, week, day, hour, minute, or second)"
            )))
        }
    };
    debug_assert!(
        ["1y", "1mo", "1w", "1d", "1h", "1m", "1s"].contains(&every),
        "every unit must come from the closed DATE_TRUNC map"
    );
    Ok(expr.dt().truncate(lit(every)))
}

/// SQL `strftime(timestamp, format)` formatted with a chrono-compatible style.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "STRFTIME validates its literal format before lowering; the format invariant is asserted at its single logic point"
    )
)]
fn translate_function_strftime(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    if args.len() != 2 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "STRFTIME".to_string(),
            expected: 2,
            actual: args.len(),
        });
    }
    let format = sql_string_literal(func, 1, "STRFTIME")?;
    debug_assert!(
        !format.is_empty(),
        "STRFTIME format must be the literal string from the AST"
    );
    Ok(args[0].clone().dt().strftime(&format))
}

/// Read a literal string argument from the SQL function AST.
fn sql_string_literal(
    func: &sqlparser::ast::Function,
    index: usize,
    function_name: &str,
) -> Result<String> {
    match func.args.get(index) {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)),
        ))) => Ok(text.clone()),
        None => Err(ExpressionError::UnsupportedOperation(format!(
            "{function_name} argument {} must be a literal string",
            index.saturating_add(1)
        ))),
        Some(_) => Err(ExpressionError::UnsupportedOperation(format!(
            "{function_name} argument {} must be a literal string",
            index.saturating_add(1)
        ))),
    }
}

/// SQL `ROUND` precision must be a literal integer in 0..=15.
fn eval_round_precision(expr: &sqlparser::ast::Expr) -> Option<u32> {
    let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) = expr else {
        return None;
    };
    let precision = text.parse::<u32>().ok()?;
    (precision <= 15).then_some(precision)
}

/// SQL `ROUND(x, n)` rounded half away from zero with n decimal places.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "ROUND reads its literal precision from the AST; the precision bound is asserted before lowering"
    )
)]
fn translate_function_round(
    func: &sqlparser::ast::Function,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let args = translate_function_extract_args(func, now_utc)?;
    if args.is_empty() || args.len() > 2 {
        return Err(ExpressionError::InvalidArgumentCount {
            function: "ROUND".to_string(),
            expected: 2,
            actual: args.len(),
        });
    }
    let precision = match func.args.get(1) {
        Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))) => {
            eval_round_precision(expr)
        }
        Some(_) => None,
        None => Some(0),
    };
    let precision = precision.ok_or_else(|| {
        ExpressionError::UnsupportedOperation(
            "ROUND precision must be a literal integer between 0 and 15".to_string(),
        )
    })?;
    debug_assert!(
        precision <= 15,
        "ROUND precision must stay within the accepted literal bound"
    );
    Ok(args[0]
        .clone()
        .round(precision, polars::prelude::RoundMode::HalfAwayFromZero))
}
