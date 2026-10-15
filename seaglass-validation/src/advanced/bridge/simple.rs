/// Convert simple identifier expressions
fn to_validation_expr_simple_identifier(
    ident: &sqlparser::ast::Ident,
) -> super::validation_types::ValidationExpression {
    super::validation_types::ValidationExpression::Column(ident.value.clone())
}

/// Convert compound identifier expressions
fn to_validation_expr_simple_compound(
    parts: &[sqlparser::ast::Ident],
) -> super::validation_types::ValidationExpression {
    let name = parts.last().map_or(String::new(), |p| p.value.clone());
    super::validation_types::ValidationExpression::Column(name)
}

/// Convert value literals
fn to_validation_expr_simple_value(
    value: &sqlparser::ast::Value,
) -> super::validation_types::ValidationExpression {
    super::validation_types::ValidationExpression::Literal(convert_value(value))
}

/// Convert binary operator expressions
fn to_validation_expr_binary_op(
    left: &sqlparser::ast::Expr,
    op: &sqlparser::ast::BinaryOperator,
    right: &sqlparser::ast::Expr,
) -> super::validation_types::ValidationExpression {
    super::validation_types::ValidationExpression::BinaryOp {
        left: Box::new(to_validation_expr_unchecked(left)),
        operator: binary_op_str(op).to_string(),
        right: Box::new(to_validation_expr_unchecked(right)),
    }
}

/// Convert unary operator expressions
fn to_validation_expr_unary_op(
    op: &sqlparser::ast::UnaryOperator,
    expr: &sqlparser::ast::Expr,
) -> super::validation_types::ValidationExpression {
    super::validation_types::ValidationExpression::UnaryOp {
        operator: unary_op_str(op).to_string(),
        operand: Box::new(to_validation_expr_unchecked(expr)),
    }
}

/// Convert IS NULL expressions
fn to_validation_expr_is_null(
    inner: &sqlparser::ast::Expr,
) -> super::validation_types::ValidationExpression {
    super::validation_types::ValidationExpression::Function {
        name: "is_null".to_string(),
        args: vec![to_validation_expr_unchecked(inner)],
    }
}

/// Convert IS NOT NULL expressions
fn to_validation_expr_is_not_null(
    inner: &sqlparser::ast::Expr,
) -> super::validation_types::ValidationExpression {
    super::validation_types::ValidationExpression::Function {
        name: "is_not_null".to_string(),
        args: vec![to_validation_expr_unchecked(inner)],
    }
}

/// Convert IS TRUE expressions
fn to_validation_expr_is_true(
    inner: &sqlparser::ast::Expr,
) -> super::validation_types::ValidationExpression {
    super::validation_types::ValidationExpression::BinaryOp {
        left: Box::new(to_validation_expr_unchecked(inner)),
        operator: "=".to_string(),
        right: Box::new(super::validation_types::ValidationExpression::Literal(
            super::validation_types::ValidationValue::Boolean(true),
        )),
    }
}

/// Convert IS FALSE expressions
fn to_validation_expr_is_false(
    inner: &sqlparser::ast::Expr,
) -> super::validation_types::ValidationExpression {
    super::validation_types::ValidationExpression::BinaryOp {
        left: Box::new(to_validation_expr_unchecked(inner)),
        operator: "=".to_string(),
        right: Box::new(super::validation_types::ValidationExpression::Literal(
            super::validation_types::ValidationValue::Boolean(false),
        )),
    }
}

/// Convert IN LIST expressions
fn to_validation_expr_in_list(
    expr: &sqlparser::ast::Expr,
    list: &[sqlparser::ast::Expr],
    negated: bool,
) -> super::validation_types::ValidationExpression {
    debug_assert!(
        !expr.to_string().is_empty(),
        "IN expression should render to non-empty SQL"
    );
    debug_assert!(
        !list.is_empty(),
        "IN list should contain at least one value"
    );

    let equalities: Vec<super::validation_types::ValidationExpression> = list
        .iter()
        .map(
            |v| super::validation_types::ValidationExpression::BinaryOp {
                left: Box::new(to_validation_expr_unchecked(expr)),
                operator: if negated { "!=" } else { "=" }.to_string(),
                right: Box::new(to_validation_expr_unchecked(v)),
            },
        )
        .collect();

    let join_op = if negated { "AND" } else { "OR" };
    equalities
        .into_iter()
        .reduce(
            |acc, item| super::validation_types::ValidationExpression::BinaryOp {
                left: Box::new(acc),
                operator: join_op.to_string(),
                right: Box::new(item),
            },
        )
        .unwrap_or(super::validation_types::ValidationExpression::Literal(
            super::validation_types::ValidationValue::Boolean(!negated),
        ))
}
