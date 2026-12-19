// Pure boolean/list/partition window, DATEDIFF sub-month, and running-extreme helpers.

/// `BOOL_AND`/`EVERY` and `BOOL_OR` windows: `MIN`/`MAX` of 0/1 cast back to boolean.
fn translate_boolean_window(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let [sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(operand))] =
        func.args.as_slice()
    else {
        return Err(ExpressionError::InvalidArgumentCount {
            function: name.to_string(),
            expected: 1,
            actual: func.args.len(),
        });
    };
    let as_int = sqlparser::ast::Expr::Cast {
        expr: Box::new(sqlparser::ast::Expr::Cast {
            expr: Box::new(operand.clone()),
            data_type: sqlparser::ast::DataType::Boolean,
            format: None,
        }),
        data_type: sqlparser::ast::DataType::Integer(None),
        format: None,
    };
    let mut extreme = func.clone();
    extreme.distinct = false;
    let extreme_name = if name == "BOOL_OR" { "MAX" } else { "MIN" };
    extreme.name = sqlparser::ast::ObjectName(vec![sqlparser::ast::Ident::new(extreme_name)]);
    extreme.args = vec![sqlparser::ast::FunctionArg::Unnamed(
        sqlparser::ast::FunctionArgExpr::Expr(as_int),
    )];
    debug_assert!(!extreme.distinct);
    debug_assert_eq!(extreme.args.len(), 1);
    let translated = translate_function(&extreme, now_utc)?;
    Ok(translated.cast(DataType::Boolean))
}

/// `LIST(x [ORDER BY ...])` as sqlparser's `ARRAY_AGG` expression.
fn list_call_as_array_agg(
    func: &sqlparser::ast::Function,
    name: &str,
) -> Result<sqlparser::ast::ArrayAgg> {
    let [sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(operand))] =
        func.args.as_slice()
    else {
        return Err(ExpressionError::InvalidArgumentCount {
            function: name.to_string(),
            expected: 1,
            actual: func.args.len(),
        });
    };
    Ok(sqlparser::ast::ArrayAgg {
        distinct: func.distinct,
        expr: Box::new(operand.clone()),
        order_by: (!func.order_by.is_empty()).then(|| func.order_by.clone()),
        limit: None,
        within_group: false,
    })
}

/// `ARRAY_AGG(x) OVER (PARTITION BY ...)`: the partition's values as a list per row.
fn translate_list_window(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let spec = window_spec(func, name)?;
    if !spec.order_by.is_empty() || spec.window_frame.is_some() {
        return Err(ExpressionError::UnsupportedOperation(
            "ARRAY_AGG windows support PARTITION BY only; order the elements inside the call (ARRAY_AGG(x ORDER BY d))"
                .to_string(),
        ));
    }
    let partition_by = window_partition_by(func, name, now_utc)?;
    let partition_keys = if partition_by.is_empty() {
        vec![lit(1_i64)]
    } else {
        partition_by
    };
    let list_expr = translate_array_agg(&list_call_as_array_agg(func, name)?, None, now_utc)?;
    list_expr
        .over(partition_keys)
        .map_err(|error| ExpressionError::EvaluationError(format!("{name} window failed: {error}")))
}

/// A whole-partition window over an aggregate with no running form.
fn translate_partition_aggregate(
    func: &sqlparser::ast::Function,
    name: &str,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Expr> {
    let spec = window_spec(func, name)?;
    if !spec.order_by.is_empty() || spec.window_frame.is_some() {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{name} OVER (...) supports PARTITION BY only; ORDER BY and frames (running {name}) are not supported"
        )));
    }
    if func.distinct {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "DISTINCT is not implemented for {name} window aggregates"
        )));
    }
    let partition_by = window_partition_by(func, name, now_utc)?;
    let partition_keys = if partition_by.is_empty() {
        vec![lit(1_i64)]
    } else {
        partition_by
    };
    let args = translate_function_extract_args(func, now_utc)?;
    let mut plain = func.clone();
    plain.over = None;
    debug_assert_ne!(partition_keys.len(), 0);
    debug_assert!(plain.over.is_none());
    translate_function_aggregate(&plain, name, &args, now_utc)?
        .over(partition_keys)
        .map_err(|error| ExpressionError::EvaluationError(format!("{name} window failed: {error}")))
}

/// A DATEDIFF-style call's unit when it is week or a sub-day unit, normalized singular.
fn datediff_sub_month_unit(func: &sqlparser::ast::Function) -> Option<&'static str> {
    let raw_unit = if let Some(sqlparser::ast::FunctionArg::Unnamed(
        sqlparser::ast::FunctionArgExpr::Expr(expr),
    )) = func.args.first()
    {
        if let sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)) = expr {
            text.as_str()
        } else if let sqlparser::ast::Expr::Identifier(ident) = expr {
            ident.value.as_str()
        } else {
            return None;
        }
    } else {
        return None;
    };
    let lowered = raw_unit.to_ascii_lowercase();
    let singular = lowered.strip_suffix('s').unwrap_or(&lowered);
    debug_assert_eq!(lowered.len(), raw_unit.len());
    debug_assert!(singular.len() <= lowered.len());
    [
        "week",
        "day",
        "hour",
        "minute",
        "second",
        "millisecond",
        "microsecond",
    ]
    .into_iter()
    .find(|known| *known == singular)
}

/// Running MIN / MAX in row order, NULLs skipped, supporting String columns directly.
fn running_extreme(values: Expr, is_minimum: bool) -> Expr {
    values.apply(
        move |column| {
            if column.dtype() != &DataType::String {
                let series = column.as_materialized_series();
                let running = if is_minimum {
                    polars::prelude::cum_min(series, false)?
                } else {
                    polars::prelude::cum_max(series, false)?
                };
                return Ok(running.into_column());
            }
            let mut best: Option<&str> = None;
            let result: StringChunked = column
                .str()?
                .iter()
                .map(|opt_val| {
                    if let Some(val) = opt_val {
                        let is_better =
                            best.is_none_or(|cur| if is_minimum { val < cur } else { val > cur });
                        if is_better {
                            best = Some(val);
                        }
                    }
                    opt_val.and(best)
                })
                .collect();
            Ok(result.with_name(column.name().clone()).into_column())
        },
        |_, field| Ok(field.clone()),
    )
}
