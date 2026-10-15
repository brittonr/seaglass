/// Convert BETWEEN expressions
fn to_validation_expr_between(
    expr: &sqlparser::ast::Expr,
    negated: bool,
    low: &sqlparser::ast::Expr,
    high: &sqlparser::ast::Expr,
) -> super::validation_types::ValidationExpression {
    debug_assert!(
        !expr.to_string().is_empty(),
        "BETWEEN expression should render to non-empty SQL"
    );
    debug_assert!(
        !low.to_string().is_empty(),
        "BETWEEN lower bound should render to non-empty SQL"
    );
    debug_assert!(
        !high.to_string().is_empty(),
        "BETWEEN upper bound should render to non-empty SQL"
    );

    let ge = super::validation_types::ValidationExpression::BinaryOp {
        left: Box::new(to_validation_expr_unchecked(expr)),
        operator: ">=".to_string(),
        right: Box::new(to_validation_expr_unchecked(low)),
    };
    let le = super::validation_types::ValidationExpression::BinaryOp {
        left: Box::new(to_validation_expr_unchecked(expr)),
        operator: "<=".to_string(),
        right: Box::new(to_validation_expr_unchecked(high)),
    };
    let between = super::validation_types::ValidationExpression::BinaryOp {
        left: Box::new(ge),
        operator: "AND".to_string(),
        right: Box::new(le),
    };
    if negated {
        super::validation_types::ValidationExpression::UnaryOp {
            operator: "NOT".to_string(),
            operand: Box::new(between),
        }
    } else {
        between
    }
}

/// Convert LIKE expressions
fn to_validation_expr_like(
    negated: bool,
    expr: &sqlparser::ast::Expr,
    pattern: &sqlparser::ast::Expr,
) -> super::validation_types::ValidationExpression {
    let op = if negated { "NOT LIKE" } else { "LIKE" };
    super::validation_types::ValidationExpression::BinaryOp {
        left: Box::new(to_validation_expr_unchecked(expr)),
        operator: op.to_string(),
        right: Box::new(to_validation_expr_unchecked(pattern)),
    }
}

/// Convert SIMILAR TO expressions
fn to_validation_expr_similar_to(
    negated: bool,
    expr: &sqlparser::ast::Expr,
    pattern: &sqlparser::ast::Expr,
) -> super::validation_types::ValidationExpression {
    // SIMILAR TO is what MATCHES normalizes to — treat as regex match
    let op = if negated { "NOT MATCHES" } else { "MATCHES" };
    super::validation_types::ValidationExpression::BinaryOp {
        left: Box::new(to_validation_expr_unchecked(expr)),
        operator: op.to_string(),
        right: Box::new(to_validation_expr_unchecked(pattern)),
    }
}

/// Fallback for unknown expression types
fn to_validation_expr_fallback(
    expr: &sqlparser::ast::Expr,
) -> super::validation_types::ValidationExpression {
    super::validation_types::ValidationExpression::Literal(
        super::validation_types::ValidationValue::String(format!("{expr}")),
    )
}

fn convert_value(value: &sqlparser::ast::Value) -> super::validation_types::ValidationValue {
    match value {
        sqlparser::ast::Value::Null => super::validation_types::ValidationValue::Null,
        sqlparser::ast::Value::Boolean(b) => super::validation_types::ValidationValue::Boolean(*b),
        sqlparser::ast::Value::Number(n, _) => {
            if let Ok(i) = n.parse::<i64>() {
                super::validation_types::ValidationValue::Integer(i)
            } else if let Ok(f) = n.parse::<f64>() {
                super::validation_types::ValidationValue::Float(f)
            } else {
                super::validation_types::ValidationValue::String(n.clone())
            }
        }
        sqlparser::ast::Value::SingleQuotedString(s)
        | sqlparser::ast::Value::DoubleQuotedString(s) => {
            super::validation_types::ValidationValue::String(s.clone())
        }
        _ => super::validation_types::ValidationValue::Null,
    }
}

fn convert_function(
    func: &sqlparser::ast::Function,
) -> super::validation_types::ValidationExpression {
    let name = func.name.to_string().to_lowercase();
    let args: Vec<super::validation_types::ValidationExpression> = func
        .args
        .iter()
        .filter_map(|arg| match arg {
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(e)) => {
                Some(to_validation_expr_unchecked(e))
            }
            sqlparser::ast::FunctionArg::Named {
                arg: sqlparser::ast::FunctionArgExpr::Expr(e),
                ..
            } => Some(to_validation_expr_unchecked(e)),
            _ => None,
        })
        .collect();

    super::validation_types::ValidationExpression::Function { name, args }
}

fn convert_case(
    operand: &Option<Box<sqlparser::ast::Expr>>,
    conditions: &[sqlparser::ast::Expr],
    results: &[sqlparser::ast::Expr],
    else_result: &Option<Box<sqlparser::ast::Expr>>,
) -> super::validation_types::ValidationExpression {
    debug_assert_eq!(
        conditions.len(),
        results.len(),
        "CASE conditions and results must be paired"
    );
    if conditions.is_empty() {
        debug_assert!(
            else_result.is_some(),
            "CASE without WHEN clauses should provide ELSE result"
        );

        return else_result
            .as_ref()
            .map(|e| to_validation_expr_unchecked(e))
            .unwrap_or(super::validation_types::ValidationExpression::Literal(
                super::validation_types::ValidationValue::Null,
            ));
    }

    // For simple CASE (CASE x WHEN v1 THEN r1 ...), convert conditions to equality checks
    let conditions_iter: Vec<super::validation_types::ValidationExpression> =
        if let Some(case_expr) = operand {
            conditions
                .iter()
                .map(
                    |cond| super::validation_types::ValidationExpression::BinaryOp {
                        left: Box::new(to_validation_expr_unchecked(case_expr)),
                        operator: "=".to_string(),
                        right: Box::new(to_validation_expr_unchecked(cond)),
                    },
                )
                .collect()
        } else {
            conditions
                .iter()
                .map(to_validation_expr_unchecked)
                .collect()
        };

    let results_iter: Vec<super::validation_types::ValidationExpression> =
        results.iter().map(to_validation_expr_unchecked).collect();

    // Build nested Conditional from back to front
    let base_else = else_result
        .as_ref()
        .map(|e| to_validation_expr_unchecked(e))
        .unwrap_or(super::validation_types::ValidationExpression::Literal(
            super::validation_types::ValidationValue::Null,
        ));

    conditions_iter.into_iter().zip(results_iter).rev().fold(
        base_else,
        |else_branch, (cond, result)| super::validation_types::ValidationExpression::Conditional {
            condition: Box::new(cond),
            if_true: Box::new(result),
            if_false: Box::new(else_branch),
        },
    )
}
