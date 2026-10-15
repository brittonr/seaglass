//! Direct AST conversion helpers.

pub(super) fn to_validation_expr_simple_identifier(
    ident: &sqlparser::ast::Ident,
) -> crate::definitions::ValidationExpression {
    crate::definitions::ValidationExpression::Column(ident.value.clone())
}

/// Convert compound identifier expressions
pub(super) fn to_validation_expr_simple_compound(
    parts: &[sqlparser::ast::Ident],
) -> crate::definitions::ValidationExpression {
    let name = parts.last().map_or(String::new(), |p| p.value.clone());
    crate::definitions::ValidationExpression::Column(name)
}

/// Convert value literals
pub(super) fn to_validation_expr_simple_value(
    value: &sqlparser::ast::Value,
) -> crate::definitions::ValidationExpression {
    crate::definitions::ValidationExpression::Literal(convert_value(value))
}

/// Convert binary operator expressions
pub(super) fn to_validation_expr_binary_op(
    left: &sqlparser::ast::Expr,
    op: &sqlparser::ast::BinaryOperator,
    right: &sqlparser::ast::Expr,
) -> crate::definitions::ValidationExpression {
    crate::definitions::ValidationExpression::BinaryOp {
        left: Box::new(super::to_validation_expr_unchecked(left)),
        operator: super::binary_op_str(op).to_string(),
        right: Box::new(super::to_validation_expr_unchecked(right)),
    }
}

/// Convert unary operator expressions
pub(super) fn to_validation_expr_unary_op(
    op: &sqlparser::ast::UnaryOperator,
    expr: &sqlparser::ast::Expr,
) -> crate::definitions::ValidationExpression {
    crate::definitions::ValidationExpression::UnaryOp {
        operator: super::unary_op_str(op).to_string(),
        operand: Box::new(super::to_validation_expr_unchecked(expr)),
    }
}

/// Convert IS NULL expressions
pub(super) fn to_validation_expr_is_null(
    inner: &sqlparser::ast::Expr,
) -> crate::definitions::ValidationExpression {
    crate::definitions::ValidationExpression::Function {
        name: "is_null".to_string(),
        args: vec![super::to_validation_expr_unchecked(inner)],
    }
}

/// Convert IS NOT NULL expressions
pub(super) fn to_validation_expr_is_not_null(
    inner: &sqlparser::ast::Expr,
) -> crate::definitions::ValidationExpression {
    crate::definitions::ValidationExpression::Function {
        name: "is_not_null".to_string(),
        args: vec![super::to_validation_expr_unchecked(inner)],
    }
}

/// Convert IS TRUE expressions
pub(super) fn to_validation_expr_is_true(
    inner: &sqlparser::ast::Expr,
) -> crate::definitions::ValidationExpression {
    crate::definitions::ValidationExpression::BinaryOp {
        left: Box::new(super::to_validation_expr_unchecked(inner)),
        operator: "=".to_string(),
        right: Box::new(crate::definitions::ValidationExpression::Literal(
            crate::definitions::ValidationValue::Boolean(true),
        )),
    }
}

/// Convert IS FALSE expressions
pub(super) fn to_validation_expr_is_false(
    inner: &sqlparser::ast::Expr,
) -> crate::definitions::ValidationExpression {
    crate::definitions::ValidationExpression::BinaryOp {
        left: Box::new(super::to_validation_expr_unchecked(inner)),
        operator: "=".to_string(),
        right: Box::new(crate::definitions::ValidationExpression::Literal(
            crate::definitions::ValidationValue::Boolean(false),
        )),
    }
}

/// Convert IN LIST expressions
pub(super) fn to_validation_expr_in_list(
    expr: &sqlparser::ast::Expr,
    list: &[sqlparser::ast::Expr],
    negated: bool,
) -> crate::definitions::ValidationExpression {
    debug_assert!(
        super::has_non_empty_sql(expr),
        "IN expression must render to SQL"
    );
    debug_assert!(!list.is_empty(), "IN list must contain comparison values");
    debug_assert!(
        list.iter().all(super::has_non_empty_sql),
        "IN list values must render to SQL"
    );

    let equalities: Vec<crate::definitions::ValidationExpression> = list
        .iter()
        .map(|v| crate::definitions::ValidationExpression::BinaryOp {
            left: Box::new(super::to_validation_expr_unchecked(expr)),
            operator: if negated { "!=" } else { "=" }.to_string(),
            right: Box::new(super::to_validation_expr_unchecked(v)),
        })
        .collect();

    let join_op = if negated { "AND" } else { "OR" };
    equalities
        .into_iter()
        .reduce(
            |acc, item| crate::definitions::ValidationExpression::BinaryOp {
                left: Box::new(acc),
                operator: join_op.to_string(),
                right: Box::new(item),
            },
        )
        .unwrap_or(crate::definitions::ValidationExpression::Literal(
            crate::definitions::ValidationValue::Boolean(!negated),
        ))
}

/// Convert BETWEEN expressions
pub(super) fn to_validation_expr_between(
    expr: &sqlparser::ast::Expr,
    negated: bool,
    low: &sqlparser::ast::Expr,
    high: &sqlparser::ast::Expr,
) -> crate::definitions::ValidationExpression {
    debug_assert!(
        super::has_non_empty_sql(expr),
        "BETWEEN expression must render to SQL"
    );
    debug_assert!(
        super::has_non_empty_sql(low),
        "BETWEEN lower bound must render to SQL"
    );
    debug_assert!(
        super::has_non_empty_sql(high),
        "BETWEEN upper bound must render to SQL"
    );

    let ge = crate::definitions::ValidationExpression::BinaryOp {
        left: Box::new(super::to_validation_expr_unchecked(expr)),
        operator: ">=".to_string(),
        right: Box::new(super::to_validation_expr_unchecked(low)),
    };
    let le = crate::definitions::ValidationExpression::BinaryOp {
        left: Box::new(super::to_validation_expr_unchecked(expr)),
        operator: "<=".to_string(),
        right: Box::new(super::to_validation_expr_unchecked(high)),
    };
    let between = crate::definitions::ValidationExpression::BinaryOp {
        left: Box::new(ge),
        operator: "AND".to_string(),
        right: Box::new(le),
    };
    if negated {
        crate::definitions::ValidationExpression::UnaryOp {
            operator: "NOT".to_string(),
            operand: Box::new(between),
        }
    } else {
        between
    }
}

/// Convert LIKE expressions
pub(super) fn to_validation_expr_like(
    negated: bool,
    expr: &sqlparser::ast::Expr,
    pattern: &sqlparser::ast::Expr,
) -> crate::definitions::ValidationExpression {
    let op = if negated { "NOT LIKE" } else { "LIKE" };
    crate::definitions::ValidationExpression::BinaryOp {
        left: Box::new(super::to_validation_expr_unchecked(expr)),
        operator: op.to_string(),
        right: Box::new(super::to_validation_expr_unchecked(pattern)),
    }
}

/// Convert SIMILAR TO expressions
pub(super) fn to_validation_expr_similar_to(
    negated: bool,
    expr: &sqlparser::ast::Expr,
    pattern: &sqlparser::ast::Expr,
) -> crate::definitions::ValidationExpression {
    // SIMILAR TO is what MATCHES normalizes to — treat as regex match
    let op = if negated { "NOT MATCHES" } else { "MATCHES" };
    crate::definitions::ValidationExpression::BinaryOp {
        left: Box::new(super::to_validation_expr_unchecked(expr)),
        operator: op.to_string(),
        right: Box::new(super::to_validation_expr_unchecked(pattern)),
    }
}

/// Fallback for unknown expression types
pub(super) fn to_validation_expr_fallback(
    expr: &sqlparser::ast::Expr,
) -> crate::definitions::ValidationExpression {
    crate::definitions::ValidationExpression::Literal(crate::definitions::ValidationValue::String(
        format!("{expr}"),
    ))
}

pub(super) fn convert_value(value: &sqlparser::ast::Value) -> crate::definitions::ValidationValue {
    match value {
        sqlparser::ast::Value::Null => crate::definitions::ValidationValue::Null,
        sqlparser::ast::Value::Boolean(b) => crate::definitions::ValidationValue::Boolean(*b),
        sqlparser::ast::Value::Number(n, _) => {
            if let Ok(i) = n.parse::<i64>() {
                crate::definitions::ValidationValue::Integer(i)
            } else if let Ok(f) = n.parse::<f64>() {
                crate::definitions::ValidationValue::Float(f)
            } else {
                crate::definitions::ValidationValue::String(n.clone())
            }
        }
        sqlparser::ast::Value::SingleQuotedString(s)
        | sqlparser::ast::Value::DoubleQuotedString(s) => {
            crate::definitions::ValidationValue::String(s.clone())
        }
        _ => crate::definitions::ValidationValue::Null,
    }
}

pub(super) fn convert_function(
    func: &sqlparser::ast::Function,
) -> crate::definitions::ValidationExpression {
    let name = func.name.to_string().to_lowercase();
    let args: Vec<crate::definitions::ValidationExpression> = func
        .args
        .iter()
        .filter_map(|arg| match arg {
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(e)) => {
                Some(super::to_validation_expr_unchecked(e))
            }
            sqlparser::ast::FunctionArg::Named {
                arg: sqlparser::ast::FunctionArgExpr::Expr(e),
                ..
            } => Some(super::to_validation_expr_unchecked(e)),
            _ => None,
        })
        .collect();

    crate::definitions::ValidationExpression::Function { name, args }
}
