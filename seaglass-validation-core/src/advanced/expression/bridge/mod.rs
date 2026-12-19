//! Functional core: converts sqlparser AST (`sqlparser::ast::Expr`) into
//! `ValidationExpression` AST used by the advanced validation system.
//!
//! This bridge allows the SQL expression parser to feed into the
//! validation engine without coupling the expression crate to validation types.

mod cases;
mod conversion;

/// Convert a sqlparser expression into a `ValidationExpression`.
pub fn to_validation_expr(
    expr: &sqlparser::ast::Expr,
) -> Result<crate::definitions::ValidationExpression, crate::definitions::AdvancedValidationError> {
    reject_unsupported_expr(expr)?;
    Ok(to_validation_expr_unchecked(expr))
}

/// Fallibly convert a sqlparser expression into a `ValidationExpression`.
pub fn try_to_validation_expr(
    expr: &sqlparser::ast::Expr,
) -> Result<crate::definitions::ValidationExpression, crate::definitions::AdvancedValidationError> {
    to_validation_expr(expr)
}

/// Convert a sqlparser expression into a `ValidationExpression`.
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
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "AST lowering allocates validation nodes through non-const sqlparser and collection APIs"
    )
)]
fn to_validation_expr_unchecked(
    expr: &sqlparser::ast::Expr,
) -> crate::definitions::ValidationExpression {
    match expr {
        // Simple expressions
        sqlparser::ast::Expr::Identifier(ident) => {
            conversion::to_validation_expr_simple_identifier(ident)
        }
        sqlparser::ast::Expr::CompoundIdentifier(parts) => {
            conversion::to_validation_expr_simple_compound(parts)
        }
        sqlparser::ast::Expr::Value(value) => conversion::to_validation_expr_simple_value(value),
        sqlparser::ast::Expr::Nested(inner) => to_validation_expr_unchecked(inner),

        // Operators
        sqlparser::ast::Expr::BinaryOp { left, op, right } => {
            conversion::to_validation_expr_binary_op(left, op, right)
        }
        sqlparser::ast::Expr::UnaryOp { op, expr } => {
            conversion::to_validation_expr_unary_op(op, expr)
        }
        // Boolean tests
        sqlparser::ast::Expr::IsNull(inner) | sqlparser::ast::Expr::IsUnknown(inner) => {
            conversion::to_validation_expr_is_null(inner)
        }
        sqlparser::ast::Expr::IsNotNull(inner) | sqlparser::ast::Expr::IsNotUnknown(inner) => {
            conversion::to_validation_expr_is_not_null(inner)
        }
        sqlparser::ast::Expr::IsTrue(inner) => conversion::to_validation_expr_is_true(inner),
        sqlparser::ast::Expr::IsFalse(inner) => conversion::to_validation_expr_is_false(inner),
        // Collection operations
        sqlparser::ast::Expr::InList {
            expr,
            list,
            negated,
        } => conversion::to_validation_expr_in_list(expr, list, *negated),
        sqlparser::ast::Expr::Between {
            expr,
            negated,
            low,
            high,
        } => conversion::to_validation_expr_between(expr, *negated, low, high),
        // Pattern matching
        sqlparser::ast::Expr::Like {
            negated,
            expr,
            pattern,
            ..
        } => conversion::to_validation_expr_like(*negated, expr, pattern),
        sqlparser::ast::Expr::SimilarTo {
            negated,
            expr,
            pattern,
            ..
        } => conversion::to_validation_expr_similar_to(*negated, expr, pattern),
        // Special cases
        sqlparser::ast::Expr::Function(func) => conversion::convert_function(func),
        sqlparser::ast::Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => cases::convert_case(operand, conditions, results, else_result),
        sqlparser::ast::Expr::Cast { expr, .. } => to_validation_expr_unchecked(expr), // Pass through

        // Fallback
        _ => conversion::to_validation_expr_fallback(expr),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "validation expression AST walk is bounded by parsed input and rejects unsupported nodes"
    )
)]
fn reject_unsupported_expr(
    expr: &sqlparser::ast::Expr,
) -> Result<(), crate::definitions::AdvancedValidationError> {
    match expr {
        sqlparser::ast::Expr::Identifier(_)
        | sqlparser::ast::Expr::CompoundIdentifier(_)
        | sqlparser::ast::Expr::Value(_) => Ok(()),
        sqlparser::ast::Expr::Nested(inner)
        | sqlparser::ast::Expr::IsNull(inner)
        | sqlparser::ast::Expr::IsNotNull(inner)
        | sqlparser::ast::Expr::IsUnknown(inner)
        | sqlparser::ast::Expr::IsNotUnknown(inner)
        | sqlparser::ast::Expr::IsTrue(inner)
        | sqlparser::ast::Expr::IsFalse(inner) => reject_unsupported_expr(inner),
        sqlparser::ast::Expr::UnaryOp { op, expr } => {
            reject_supported_unary_operator(op)?;
            reject_unsupported_expr(expr)
        }
        sqlparser::ast::Expr::BinaryOp { left, op, right } => {
            reject_supported_binary_operator(op)?;
            reject_unsupported_expr(left)?;
            reject_unsupported_expr(right)
        }
        sqlparser::ast::Expr::InList { expr, list, .. } => {
            reject_unsupported_expr(expr)?;
            for item in list {
                reject_unsupported_expr(item)?;
            }
            Ok(())
        }
        sqlparser::ast::Expr::Between {
            expr, low, high, ..
        } => {
            reject_unsupported_expr(expr)?;
            reject_unsupported_expr(low)?;
            reject_unsupported_expr(high)
        }
        sqlparser::ast::Expr::Like { expr, pattern, .. }
        | sqlparser::ast::Expr::SimilarTo { expr, pattern, .. } => {
            reject_unsupported_expr(expr)?;
            reject_unsupported_expr(pattern)
        }
        sqlparser::ast::Expr::Function(func) => reject_unsupported_function_args(func),
        sqlparser::ast::Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            if let Some(operand_expr) = operand {
                reject_unsupported_expr(operand_expr)?;
            }
            for condition in conditions {
                reject_unsupported_expr(condition)?;
            }
            for result in results {
                reject_unsupported_expr(result)?;
            }
            if let Some(else_expr) = else_result {
                reject_unsupported_expr(else_expr)?;
            }
            Ok(())
        }
        sqlparser::ast::Expr::Cast { .. } => Err(unsupported_lowering("CAST expression")),
        _ => Err(unsupported_lowering(format!("expression `{expr}`"))),
    }
}

fn reject_unsupported_function_args(
    func: &sqlparser::ast::Function,
) -> Result<(), crate::definitions::AdvancedValidationError> {
    for arg in &func.args {
        match arg {
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))
            | sqlparser::ast::FunctionArg::Named {
                arg: sqlparser::ast::FunctionArgExpr::Expr(expr),
                ..
            } => reject_unsupported_expr(expr)?,
            _ => return Err(unsupported_lowering(format!("function argument `{arg}`"))),
        }
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "unsupported external operators are formatted into owned diagnostics through non-const APIs"
    )
)]
fn reject_supported_binary_operator(
    op: &sqlparser::ast::BinaryOperator,
) -> Result<(), crate::definitions::AdvancedValidationError> {
    match op {
        sqlparser::ast::BinaryOperator::Eq
        | sqlparser::ast::BinaryOperator::NotEq
        | sqlparser::ast::BinaryOperator::Lt
        | sqlparser::ast::BinaryOperator::LtEq
        | sqlparser::ast::BinaryOperator::Gt
        | sqlparser::ast::BinaryOperator::GtEq
        | sqlparser::ast::BinaryOperator::And
        | sqlparser::ast::BinaryOperator::Or
        | sqlparser::ast::BinaryOperator::Plus
        | sqlparser::ast::BinaryOperator::Minus
        | sqlparser::ast::BinaryOperator::Multiply
        | sqlparser::ast::BinaryOperator::Divide
        | sqlparser::ast::BinaryOperator::Modulo
        | sqlparser::ast::BinaryOperator::StringConcat
        | sqlparser::ast::BinaryOperator::PGRegexMatch
        | sqlparser::ast::BinaryOperator::PGRegexNotMatch => Ok(()),
        _ => Err(unsupported_lowering(format!("binary operator `{op}`"))),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "unsupported external operators are formatted into owned diagnostics through non-const APIs"
    )
)]
fn reject_supported_unary_operator(
    op: &sqlparser::ast::UnaryOperator,
) -> Result<(), crate::definitions::AdvancedValidationError> {
    match op {
        sqlparser::ast::UnaryOperator::Not
        | sqlparser::ast::UnaryOperator::Minus
        | sqlparser::ast::UnaryOperator::Plus => Ok(()),
        _ => Err(unsupported_lowering(format!("unary operator `{op}`"))),
    }
}

fn unsupported_lowering(detail: impl Into<String>) -> crate::definitions::AdvancedValidationError {
    crate::definitions::AdvancedValidationError::RuleParsing(format!(
        "Unsupported validation expression lowering: {}",
        detail.into()
    ))
}

/// Convert simple identifier expressions
fn has_non_empty_sql(expr: &sqlparser::ast::Expr) -> bool {
    !expr.to_string().trim().is_empty()
}

const fn binary_op_str(op: &sqlparser::ast::BinaryOperator) -> &'static str {
    match op {
        sqlparser::ast::BinaryOperator::Eq => "=",
        sqlparser::ast::BinaryOperator::NotEq => "!=",
        sqlparser::ast::BinaryOperator::Lt => "<",
        sqlparser::ast::BinaryOperator::LtEq => "<=",
        sqlparser::ast::BinaryOperator::Gt => ">",
        sqlparser::ast::BinaryOperator::GtEq => ">=",
        sqlparser::ast::BinaryOperator::And => "AND",
        sqlparser::ast::BinaryOperator::Or => "OR",
        sqlparser::ast::BinaryOperator::Plus => "+",
        sqlparser::ast::BinaryOperator::Minus => "-",
        sqlparser::ast::BinaryOperator::Multiply => "*",
        sqlparser::ast::BinaryOperator::Divide => "/",
        sqlparser::ast::BinaryOperator::Modulo => "%",
        sqlparser::ast::BinaryOperator::StringConcat => "||",
        sqlparser::ast::BinaryOperator::PGRegexMatch => "MATCHES",
        sqlparser::ast::BinaryOperator::PGRegexNotMatch => "NOT MATCHES",
        _ => "UNKNOWN",
    }
}

const fn unary_op_str(op: &sqlparser::ast::UnaryOperator) -> &'static str {
    match op {
        sqlparser::ast::UnaryOperator::Not => "NOT",
        sqlparser::ast::UnaryOperator::Minus => "-",
        sqlparser::ast::UnaryOperator::Plus => "+",
        _ => "UNKNOWN",
    }
}

#[cfg(test)]
mod tests;
