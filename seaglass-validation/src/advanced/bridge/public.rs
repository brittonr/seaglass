/// Convert a `seaglass_sql::engine::ParsedExpr` (sqlparser AST wrapper) into a `super::validation_types::ValidationExpression`.
pub fn from_parsed_expr(
    parsed: &seaglass_sql::engine::ParsedExpr,
) -> Result<
    super::validation_types::ValidationExpression,
    super::validation_types::AdvancedValidationError,
> {
    to_validation_expr(parsed.as_sqlparser_expr())
}

/// Fallibly convert a `seaglass_sql::engine::ParsedExpr` into a `super::validation_types::ValidationExpression`.
pub fn try_from_parsed_expr(
    parsed: &seaglass_sql::engine::ParsedExpr,
) -> Result<
    super::validation_types::ValidationExpression,
    super::validation_types::AdvancedValidationError,
> {
    from_parsed_expr(parsed)
}

/// Convert a sqlparser expression into a `super::validation_types::ValidationExpression`.
pub fn to_validation_expr(
    expr: &sqlparser::ast::Expr,
) -> Result<
    super::validation_types::ValidationExpression,
    super::validation_types::AdvancedValidationError,
> {
    reject_unsupported_expr(expr)?;
    Ok(to_validation_expr_unchecked(expr))
}

/// Fallibly convert a sqlparser expression into a `super::validation_types::ValidationExpression`.
pub fn try_to_validation_expr(
    expr: &sqlparser::ast::Expr,
) -> Result<
    super::validation_types::ValidationExpression,
    super::validation_types::AdvancedValidationError,
> {
    to_validation_expr(expr)
}

/// Convert a sqlparser expression into a `super::validation_types::ValidationExpression`.
///
/// Handles identifiers, literals, binary/unary ops, functions, and conditionals.
/// More advanced nodes (InList, Between, IsNull, aggregates, windows) are lowered
/// into equivalent BinaryOp or Function representations.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "recursive AST-to-IR lowering bounded by sqlparser tree depth"
    )
)]
fn to_validation_expr_unchecked(
    expr: &sqlparser::ast::Expr,
) -> super::validation_types::ValidationExpression {
    match expr {
        // Simple expressions
        sqlparser::ast::Expr::Identifier(ident) => to_validation_expr_simple_identifier(ident),
        sqlparser::ast::Expr::CompoundIdentifier(parts) => {
            to_validation_expr_simple_compound(parts)
        }
        sqlparser::ast::Expr::Value(value) => to_validation_expr_simple_value(value),
        sqlparser::ast::Expr::Nested(inner) => to_validation_expr_unchecked(inner),

        // Operators
        sqlparser::ast::Expr::BinaryOp { left, op, right } => {
            to_validation_expr_binary_op(left, op, right)
        }
        sqlparser::ast::Expr::UnaryOp { op, expr } => to_validation_expr_unary_op(op, expr),

        // Boolean tests
        sqlparser::ast::Expr::IsNull(inner) => to_validation_expr_is_null(inner),
        sqlparser::ast::Expr::IsNotNull(inner) => to_validation_expr_is_not_null(inner),
        sqlparser::ast::Expr::IsTrue(inner) => to_validation_expr_is_true(inner),
        sqlparser::ast::Expr::IsFalse(inner) => to_validation_expr_is_false(inner),

        // Collection operations
        sqlparser::ast::Expr::InList {
            expr,
            list,
            negated,
        } => to_validation_expr_in_list(expr, list, *negated),
        sqlparser::ast::Expr::Between {
            expr,
            negated,
            low,
            high,
        } => to_validation_expr_between(expr, *negated, low, high),

        // Pattern matching
        sqlparser::ast::Expr::Like {
            negated,
            expr,
            pattern,
            ..
        } => to_validation_expr_like(*negated, expr, pattern),
        sqlparser::ast::Expr::SimilarTo {
            negated,
            expr,
            pattern,
            ..
        } => to_validation_expr_similar_to(*negated, expr, pattern),

        // Special cases
        sqlparser::ast::Expr::Function(func) => convert_function(func),
        sqlparser::ast::Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => convert_case(operand, conditions, results, else_result),
        sqlparser::ast::Expr::Cast { expr, .. } => to_validation_expr_unchecked(expr), // Pass through

        // Fallback
        _ => to_validation_expr_fallback(expr),
    }
}
