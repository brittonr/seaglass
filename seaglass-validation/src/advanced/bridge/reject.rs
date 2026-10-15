#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "SQL expression trees are parser-bounded before compatibility lowering"
    )
)]
fn reject_unsupported_expr(
    expr: &sqlparser::ast::Expr,
) -> Result<(), super::validation_types::AdvancedValidationError> {
    match expr {
        sqlparser::ast::Expr::Identifier(_)
        | sqlparser::ast::Expr::CompoundIdentifier(_)
        | sqlparser::ast::Expr::Value(_) => Ok(()),
        sqlparser::ast::Expr::Nested(inner)
        | sqlparser::ast::Expr::IsNull(inner)
        | sqlparser::ast::Expr::IsNotNull(inner)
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
) -> Result<(), super::validation_types::AdvancedValidationError> {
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

fn reject_supported_binary_operator(
    op: &sqlparser::ast::BinaryOperator,
) -> Result<(), super::validation_types::AdvancedValidationError> {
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

fn reject_supported_unary_operator(
    op: &sqlparser::ast::UnaryOperator,
) -> Result<(), super::validation_types::AdvancedValidationError> {
    match op {
        sqlparser::ast::UnaryOperator::Not
        | sqlparser::ast::UnaryOperator::Minus
        | sqlparser::ast::UnaryOperator::Plus => Ok(()),
        _ => Err(unsupported_lowering(format!("unary operator `{op}`"))),
    }
}

fn unsupported_lowering(
    detail: impl Into<String>,
) -> super::validation_types::AdvancedValidationError {
    super::validation_types::AdvancedValidationError::RuleParsing(format!(
        "Unsupported validation expression lowering: {}",
        detail.into()
    ))
}
