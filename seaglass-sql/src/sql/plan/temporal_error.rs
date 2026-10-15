const STABLE_INVALID_TEMPORAL_INPUT: &str =
    "one or more values do not match the requested Date or Datetime format";

fn sql_type_is_temporal(data_type: &sqlparser::ast::DataType) -> bool {
    matches!(
        data_type,
        sqlparser::ast::DataType::Date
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
    if select_requests_temporal_parse(select) && is_temporal_parse_error(&error) {
        return ExpressionError::InvalidDate(STABLE_INVALID_TEMPORAL_INPUT.to_string());
    }

    ExpressionError::EvaluationError(format!("select execution failed: {error}"))
}
