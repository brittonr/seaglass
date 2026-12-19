const STABLE_INVALID_TEMPORAL_INPUT: &str =
    "one or more values do not match the requested Date or Datetime format";

fn sql_type_is_temporal(data_type: &sqlparser::ast::DataType) -> bool {
    matches!(
        data_type,
        sqlparser::ast::DataType::Date
            | sqlparser::ast::DataType::Time(_, _)
            | sqlparser::ast::DataType::Timestamp(_, _)
            | sqlparser::ast::DataType::Datetime(_)
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "temporal-cast detection walks the already bounded SQL expression tree"
    )
)]
fn expr_requests_temporal_parse(expr: &sqlparser::ast::Expr) -> bool {
    match expr {
        sqlparser::ast::Expr::Cast {
            expr, data_type, ..
        } => sql_type_is_temporal(data_type) || expr_requests_temporal_parse(expr),
        sqlparser::ast::Expr::TypedString { data_type, .. } => sql_type_is_temporal(data_type),
        sqlparser::ast::Expr::BinaryOp { left, right, .. } => {
            expr_requests_temporal_parse(left) || expr_requests_temporal_parse(right)
        }
        sqlparser::ast::Expr::UnaryOp { expr, .. }
        | sqlparser::ast::Expr::Nested(expr)
        | sqlparser::ast::Expr::IsNull(expr)
        | sqlparser::ast::Expr::IsNotNull(expr) => expr_requests_temporal_parse(expr),
        sqlparser::ast::Expr::Between {
            expr, low, high, ..
        } => {
            expr_requests_temporal_parse(expr)
                || expr_requests_temporal_parse(low)
                || expr_requests_temporal_parse(high)
        }
        sqlparser::ast::Expr::InList { expr, list, .. } => {
            expr_requests_temporal_parse(expr) || list.iter().any(expr_requests_temporal_parse)
        }
        sqlparser::ast::Expr::Function(function) => function.args.iter().any(|argument| {
            match argument {
                sqlparser::ast::FunctionArg::Unnamed(
                    sqlparser::ast::FunctionArgExpr::Expr(expr),
                )
                | sqlparser::ast::FunctionArg::Named {
                    arg: sqlparser::ast::FunctionArgExpr::Expr(expr),
                    ..
                } => expr_requests_temporal_parse(expr),
                _ => false,
            }
        }),
        sqlparser::ast::Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            operand
                .as_ref()
                .is_some_and(|item| expr_requests_temporal_parse(item))
                || conditions.iter().any(expr_requests_temporal_parse)
                || results.iter().any(expr_requests_temporal_parse)
                || else_result
                    .as_ref()
                    .is_some_and(|item| expr_requests_temporal_parse(item))
        }
        _ => false,
    }
}

fn select_requests_temporal_parse(select: &sqlparser::ast::Select) -> bool {
    let has_projection_temporal_parse = select.projection.iter().any(|item| match item {
        sqlparser::ast::SelectItem::UnnamedExpr(expr)
        | sqlparser::ast::SelectItem::ExprWithAlias { expr, .. } => {
            expr_requests_temporal_parse(expr)
        }
        _ => false,
    });
    has_projection_temporal_parse
        || select
            .selection
            .as_ref()
            .is_some_and(|expr| expr_requests_temporal_parse(expr))
        || select
            .having
            .as_ref()
            .is_some_and(|expr| expr_requests_temporal_parse(expr))
        || select
            .qualify
            .as_ref()
            .is_some_and(|expr| expr_requests_temporal_parse(expr))
        || select.sort_by.iter().any(expr_requests_temporal_parse)
        || match &select.group_by {
            sqlparser::ast::GroupByExpr::Expressions(exprs) => {
                exprs.iter().any(expr_requests_temporal_parse)
            }
            sqlparser::ast::GroupByExpr::All => false,
        }
}

fn is_temporal_parse_error(error: &PolarsError) -> bool {
    if matches!(error, PolarsError::InvalidOperation(_)) {
        return true;
    }

    let message = error.to_string();
    message.contains("could not find an appropriate format to parse")
        || (message.contains("conversion from")
            && (message.contains("to `date`") || message.contains("to `datetime")))
}

fn select_execution_error(select: &sqlparser::ast::Select, error: PolarsError) -> ExpressionError {
    temporal_aware_execution_error(select_requests_temporal_parse(select), error)
}

/// Map a failure of the statement's single collect.
///
/// Row-level failures originate in some SELECT of the composed plan, so they
/// keep the SELECT mapping; the temporal rewrite applies when any SELECT in
/// the statement (CTEs, set-operation branches, derived tables) parses
/// temporal input.
fn statement_execution_error(query: &sqlparser::ast::Query, error: PolarsError) -> ExpressionError {
    temporal_aware_execution_error(query_requests_temporal_parse(query), error)
}

fn temporal_aware_execution_error(
    requests_temporal_parse: bool,
    error: PolarsError,
) -> ExpressionError {
    if requests_temporal_parse && is_temporal_parse_error(&error) {
        return ExpressionError::InvalidDate(STABLE_INVALID_TEMPORAL_INPUT.to_string());
    }

    ExpressionError::EvaluationError(format!("select execution failed: {}", polars_error_text(&error)))
}

/// A Polars error as one line: the `Resolved plan until failure:` dump (Polars'
/// internal plan, not the user's SQL) is cut, and the column-not-found hint
/// (`\n\nDid you mean "x"?`) joins the message, so shells that escape newlines still
/// show it readably.
fn polars_error_text(error: &PolarsError) -> String {
    let text = error.to_string();
    let message = text.split("\n\nResolved plan until failure:").next().unwrap_or(&text);
    // Polars appends a multi-line "You might want to try" tutorial to strict parse
    // failures; a SQL error is one sentence naming the value and format.
    let message = message.split("\n\nYou might want to try:").next().unwrap_or(message);
    message
        .trim_end()
        .replace("\n\nDid you mean ", "; did you mean ")
        .replace(
            "casting from Utf8View to Boolean not supported",
            "text is not a Boolean condition; cast it with CAST(x AS BOOLEAN)",
        )
        .replace(
            "casting from String to Boolean not supported",
            "text is not a Boolean condition; cast it with CAST(x AS BOOLEAN)",
        )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "temporal-parse detection walks the parser-bounded query tree"
    )
)]
fn query_requests_temporal_parse(query: &sqlparser::ast::Query) -> bool {
    let cte_requests_temporal_parse = query.with.as_ref().is_some_and(|with| {
        with.cte_tables
            .iter()
            .any(|cte| query_requests_temporal_parse(&cte.query))
    });
    cte_requests_temporal_parse
        || set_expr_requests_temporal_parse(&query.body)
        || query
            .order_by
            .iter()
            .any(|order| expr_requests_temporal_parse(&order.expr))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "temporal-parse detection walks the parser-bounded query tree"
    )
)]
fn set_expr_requests_temporal_parse(set_expr: &sqlparser::ast::SetExpr) -> bool {
    match set_expr {
        sqlparser::ast::SetExpr::Select(select) => {
            select_requests_temporal_parse(select)
                || select.from.iter().any(|table_with_joins| {
                    table_factor_requests_temporal_parse(&table_with_joins.relation)
                        || table_with_joins
                            .joins
                            .iter()
                            .any(|join| table_factor_requests_temporal_parse(&join.relation))
                })
        }
        sqlparser::ast::SetExpr::SetOperation { left, right, .. } => {
            set_expr_requests_temporal_parse(left) || set_expr_requests_temporal_parse(right)
        }
        sqlparser::ast::SetExpr::Query(query) => query_requests_temporal_parse(query),
        _ => false,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "temporal-parse detection walks the parser-bounded query tree"
    )
)]
fn table_factor_requests_temporal_parse(factor: &sqlparser::ast::TableFactor) -> bool {
    matches!(
        factor,
        sqlparser::ast::TableFactor::Derived { subquery, .. }
            if query_requests_temporal_parse(subquery)
    )
}
