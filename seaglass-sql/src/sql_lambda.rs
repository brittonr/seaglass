//! Recognizing DuckDB-style list lambdas (`LIST_TRANSFORM(l, x -> x * 2)`).

/// List functions that take a lambda; `->` elsewhere stays the JSON operator.
pub(crate) const LAMBDA_FUNCTIONS: [&str; 6] =
    ["LIST_TRANSFORM", "LIST_APPLY", "ARRAY_TRANSFORM", "ARRAY_APPLY", "LIST_FILTER", "ARRAY_FILTER"];

/// Whether `func` is a list function called with a lambda argument.
pub(crate) fn is_lambda_call(func: &sqlparser::ast::Function) -> bool {
    let name = func.name.to_string().to_uppercase();
    LAMBDA_FUNCTIONS.contains(&name.as_str()) && func.args.iter().any(|arg| {
        matches!(
            arg,
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(sqlparser::ast::Expr::JsonAccess {
                operator: sqlparser::ast::JsonOperator::Arrow,
                left,
                ..
            })) if matches!(left.as_ref(), sqlparser::ast::Expr::Identifier(_))
        )
    })
}
