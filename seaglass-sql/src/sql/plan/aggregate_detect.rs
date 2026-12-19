/// Aggregate-expression detection for query planning.
///
/// `expr_contains_aggregate` decides whether a SELECT projection routes
/// through the aggregation path. It recurses into function arguments,
/// binary and unary operators, CASE, casts, null/truth tests, BETWEEN, IN,
/// and pattern predicates so nested aggregate expressions still route through
/// grouping, HAVING and aggregate-order planning.
/// Also keeps aggregate-dependent window operands in their partition context
/// when the expression translator optimizes row-independent constant results.
///
/// Kept in a dedicated include so the planner section files stay within
/// the linted per-file length bound.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "AST tree walk bounded by SQL expression depth"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "aggregate detection uses non-const external AST and string APIs"
    )
)]
pub(crate) fn expr_contains_aggregate(expr: &sqlparser::ast::Expr) -> bool {
    match expr {
        sqlparser::ast::Expr::ArrayAgg(_) => true,
        sqlparser::ast::Expr::Array(array) => array.elem.iter().any(expr_contains_aggregate),
        sqlparser::ast::Expr::Function(func) => {
            // A windowed aggregate is computed per row by the window
            // translator; it must not route the query through GROUP BY.
            if func.over.is_some() {
                return false;
            }
            let name = func.name.to_string().to_uppercase();
            if crate::engine::polars_translator::translate_function_is_aggregate(&name) {
                return true;
            }
            // Aggregates nested inside any other function, for example
            // `ROUND(SUM(x), 2)`, are still aggregates. Walk every argument so
            // such expressions route through the aggregation path instead of
            // broadcasting as per-row window expressions.
            func.args.iter().any(function_arg_contains_aggregate)
        }
        sqlparser::ast::Expr::BinaryOp { left, right, .. }
        | sqlparser::ast::Expr::IsDistinctFrom(left, right)
        | sqlparser::ast::Expr::IsNotDistinctFrom(left, right)
        | sqlparser::ast::Expr::Position { expr: left, r#in: right } => {
            expr_contains_aggregate(left) || expr_contains_aggregate(right)
        }
        sqlparser::ast::Expr::UnaryOp { expr, .. }
        | sqlparser::ast::Expr::Nested(expr)
        | sqlparser::ast::Expr::Cast { expr, .. }
        | sqlparser::ast::Expr::TryCast { expr, .. }
        | sqlparser::ast::Expr::Ceil { expr, .. }
        | sqlparser::ast::Expr::Floor { expr, .. }
        | sqlparser::ast::Expr::Extract { expr, .. }
        | sqlparser::ast::Expr::IsNull(expr)
        | sqlparser::ast::Expr::IsNotNull(expr)
        | sqlparser::ast::Expr::IsTrue(expr)
        | sqlparser::ast::Expr::IsNotTrue(expr)
        | sqlparser::ast::Expr::IsFalse(expr)
        | sqlparser::ast::Expr::IsNotFalse(expr)
        | sqlparser::ast::Expr::IsUnknown(expr)
        | sqlparser::ast::Expr::IsNotUnknown(expr) => expr_contains_aggregate(expr),
        sqlparser::ast::Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            operand.as_ref().is_some_and(|o| expr_contains_aggregate(o))
                || conditions.iter().any(expr_contains_aggregate)
                || results.iter().any(expr_contains_aggregate)
                || else_result
                    .as_ref()
                    .is_some_and(|e| expr_contains_aggregate(e))
        }
        sqlparser::ast::Expr::Between {
            expr, low, high, ..
        } => {
            expr_contains_aggregate(expr)
                || expr_contains_aggregate(low)
                || expr_contains_aggregate(high)
        }
        sqlparser::ast::Expr::InList { expr, list, .. } => {
            expr_contains_aggregate(expr) || list.iter().any(expr_contains_aggregate)
        }
        sqlparser::ast::Expr::Like { expr, pattern, .. }
        | sqlparser::ast::Expr::ILike { expr, pattern, .. }
        | sqlparser::ast::Expr::SimilarTo { expr, pattern, .. } => {
            expr_contains_aggregate(expr) || expr_contains_aggregate(pattern)
        }
        sqlparser::ast::Expr::Substring { .. }
        | sqlparser::ast::Expr::Trim { .. }
        | sqlparser::ast::Expr::Overlay { .. } => special_scalar_contains_aggregate(expr),
        _ => false,
    }
}

fn special_scalar_contains_aggregate(expr: &sqlparser::ast::Expr) -> bool {
    match expr {
        sqlparser::ast::Expr::Substring { expr, substring_from, substring_for, .. } => {
            expr_contains_aggregate(expr)
                || substring_from.as_deref().is_some_and(expr_contains_aggregate)
                || substring_for.as_deref().is_some_and(expr_contains_aggregate)
        }
        sqlparser::ast::Expr::Trim { expr, trim_what, trim_characters, .. } => {
            expr_contains_aggregate(expr)
                || trim_what.as_deref().is_some_and(expr_contains_aggregate)
                || trim_characters.as_ref().is_some_and(|characters| characters.iter().any(expr_contains_aggregate))
        }
        sqlparser::ast::Expr::Overlay { expr, overlay_what, overlay_from, overlay_for } => {
            expr_contains_aggregate(expr)
                || expr_contains_aggregate(overlay_what)
                || expr_contains_aggregate(overlay_from)
                || overlay_for.as_deref().is_some_and(expr_contains_aggregate)
        }
        _ => false,
    }
}

fn function_arg_contains_aggregate(arg: &sqlparser::ast::FunctionArg) -> bool {
    match arg {
        sqlparser::ast::FunctionArg::Unnamed(inner) => function_arg_expr_contains_aggregate(inner),
        sqlparser::ast::FunctionArg::Named { arg: inner, .. } => {
            function_arg_expr_contains_aggregate(inner)
        }
    }
}

fn function_arg_expr_contains_aggregate(arg: &sqlparser::ast::FunctionArgExpr) -> bool {
    match arg {
        sqlparser::ast::FunctionArgExpr::Expr(expr) => expr_contains_aggregate(expr),
        sqlparser::ast::FunctionArgExpr::Wildcard
        | sqlparser::ast::FunctionArgExpr::QualifiedWildcard(..) => false,
    }
}

// This file is `include!`d into `statements.rs`, so later fragments follow this module.
#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::*;

    fn parsed_projection_expr(sql: &str) -> sqlparser::ast::Expr {
        debug_assert!(!sql.is_empty(), "projection SQL must be non-empty");
        let statements =
            sqlparser::parser::Parser::parse_sql(&sqlparser::dialect::GenericDialect {}, sql)
                .expect("SQL should parse");
        let statement = statements.into_iter().next().expect("one statement");
        let sqlparser::ast::Statement::Query(query) = statement else {
            panic!("expected a query statement");
        };
        let sqlparser::ast::SetExpr::Select(select) = *query.body else {
            panic!("expected a select body");
        };
        match select
            .projection
            .into_iter()
            .next()
            .expect("one projection")
        {
            sqlparser::ast::SelectItem::UnnamedExpr(expr) => expr,
            other => panic!("unexpected projection item {other}"),
        }
    }

    #[test]
    fn aggregate_nested_inside_scalar_function_is_detected() {
        let expr = parsed_projection_expr("SELECT ROUND(SUM(gmv), 2) FROM orders");
        assert!(expr_contains_aggregate(&expr));
    }

    #[test]
    fn aggregate_nested_inside_case_result_is_detected() {
        let expr = parsed_projection_expr(
            "SELECT CASE WHEN price > 10 THEN SUM(gmv) ELSE 0 END FROM orders",
        );
        assert!(expr_contains_aggregate(&expr));
    }

    #[test]
    fn plain_scalar_function_is_not_aggregate() {
        let expr = parsed_projection_expr("SELECT ROUND(price, 2) FROM orders");
        assert!(!expr_contains_aggregate(&expr));
    }
}
