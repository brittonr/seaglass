#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn replace_column_refs(expr: &sqlparser::ast::Expr, column_name: &str) -> sqlparser::ast::Expr {
    match expr {
        sqlparser::ast::Expr::Identifier(ident) => {
            replace_column_refs_identifier(ident, column_name, expr)
        }
        sqlparser::ast::Expr::BinaryOp { left, op, right } => {
            replace_column_refs_binary_op(left, op, right, column_name)
        }
        sqlparser::ast::Expr::UnaryOp { op, expr: inner } => {
            replace_column_refs_unary_op(op, inner, column_name)
        }
        sqlparser::ast::Expr::Nested(inner) => replace_column_refs_nested(inner, column_name),
        sqlparser::ast::Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => replace_column_refs_case(operand, conditions, results, else_result, column_name),
        sqlparser::ast::Expr::Function(func) => replace_column_refs_function(func, column_name),
        sqlparser::ast::Expr::IsNull(inner) => replace_column_refs_is_null(inner, column_name),
        sqlparser::ast::Expr::IsNotNull(inner) => {
            replace_column_refs_is_not_null(inner, column_name)
        }
        sqlparser::ast::Expr::InList {
            expr: inner,
            list,
            negated,
        } => replace_column_refs_in_list(inner, list, negated, column_name),
        sqlparser::ast::Expr::Between {
            expr: inner,
            negated,
            low,
            high,
        } => replace_column_refs_between(inner, negated, low, high, column_name),
        // Literals and other nodes don't need replacement
        _ => expr.clone(),
    }
}

/// Helper for replacing column references in identifier expressions
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn replace_column_refs_identifier(
    ident: &sqlparser::ast::Ident,
    column_name: &str,
    original: &sqlparser::ast::Expr,
) -> sqlparser::ast::Expr {
    if ident.value == "column_name" || ident.value == "column" || ident.value == column_name {
        sqlparser::ast::Expr::Identifier(sqlparser::ast::Ident::new(column_name))
    } else {
        original.clone()
    }
}

/// Helper for replacing column references in binary operations
fn replace_column_refs_binary_op(
    left: &sqlparser::ast::Expr,
    op: &sqlparser::ast::BinaryOperator,
    right: &sqlparser::ast::Expr,
    column_name: &str,
) -> sqlparser::ast::Expr {
    sqlparser::ast::Expr::BinaryOp {
        left: Box::new(replace_column_refs(left, column_name)),
        op: op.clone(),
        right: Box::new(replace_column_refs(right, column_name)),
    }
}

/// Helper for replacing column references in unary operations
fn replace_column_refs_unary_op(
    op: &sqlparser::ast::UnaryOperator,
    inner: &sqlparser::ast::Expr,
    column_name: &str,
) -> sqlparser::ast::Expr {
    sqlparser::ast::Expr::UnaryOp {
        op: *op,
        expr: Box::new(replace_column_refs(inner, column_name)),
    }
}

/// Helper for replacing column references in nested expressions
fn replace_column_refs_nested(
    inner: &sqlparser::ast::Expr,
    column_name: &str,
) -> sqlparser::ast::Expr {
    sqlparser::ast::Expr::Nested(Box::new(replace_column_refs(inner, column_name)))
}

/// Helper for replacing column references in CASE expressions
fn replace_column_refs_case(
    operand: &Option<Box<sqlparser::ast::Expr>>,
    conditions: &[sqlparser::ast::Expr],
    results: &[sqlparser::ast::Expr],
    else_result: &Option<Box<sqlparser::ast::Expr>>,
    column_name: &str,
) -> sqlparser::ast::Expr {
    sqlparser::ast::Expr::Case {
        operand: operand
            .as_ref()
            .map(|e| Box::new(replace_column_refs(e, column_name))),
        conditions: conditions
            .iter()
            .map(|c| replace_column_refs(c, column_name))
            .collect(),
        results: results
            .iter()
            .map(|r| replace_column_refs(r, column_name))
            .collect(),
        else_result: else_result
            .as_ref()
            .map(|e| Box::new(replace_column_refs(e, column_name))),
    }
}

/// Helper for replacing column references in function expressions
fn replace_column_refs_function(
    func: &sqlparser::ast::Function,
    column_name: &str,
) -> sqlparser::ast::Expr {
    debug_assert!(!column_name.trim().is_empty());
    debug_assert!(!func.name.to_string().trim().is_empty());
    let new_args = func
        .args
        .iter()
        .map(|arg| match arg {
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(e)) => {
                sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
                    replace_column_refs(e, column_name),
                ))
            }
            sqlparser::ast::FunctionArg::Named {
                name,
                arg: sqlparser::ast::FunctionArgExpr::Expr(e),
            } => sqlparser::ast::FunctionArg::Named {
                name: name.clone(),
                arg: sqlparser::ast::FunctionArgExpr::Expr(replace_column_refs(e, column_name)),
            },
            other => other.clone(),
        })
        .collect();

    sqlparser::ast::Expr::Function(sqlparser::ast::Function {
        name: func.name.clone(),
        args: new_args,
        over: func.over.clone(),
        distinct: func.distinct,
        special: func.special,
        order_by: func.order_by.clone(),
        filter: func
            .filter
            .as_ref()
            .map(|f| Box::new(replace_column_refs(f, column_name))),
        null_treatment: func.null_treatment,
    })
}

/// Helper for replacing column references in IS NULL expressions
fn replace_column_refs_is_null(
    inner: &sqlparser::ast::Expr,
    column_name: &str,
) -> sqlparser::ast::Expr {
    sqlparser::ast::Expr::IsNull(Box::new(replace_column_refs(inner, column_name)))
}

/// Helper for replacing column references in IS NOT NULL expressions
fn replace_column_refs_is_not_null(
    inner: &sqlparser::ast::Expr,
    column_name: &str,
) -> sqlparser::ast::Expr {
    sqlparser::ast::Expr::IsNotNull(Box::new(replace_column_refs(inner, column_name)))
}

/// Helper for replacing column references in IN LIST expressions
fn replace_column_refs_in_list(
    inner: &sqlparser::ast::Expr,
    list: &[sqlparser::ast::Expr],
    negated: &bool,
    column_name: &str,
) -> sqlparser::ast::Expr {
    sqlparser::ast::Expr::InList {
        expr: Box::new(replace_column_refs(inner, column_name)),
        list: list
            .iter()
            .map(|v| replace_column_refs(v, column_name))
            .collect(),
        negated: *negated,
    }
}

/// Helper for replacing column references in BETWEEN expressions
fn replace_column_refs_between(
    inner: &sqlparser::ast::Expr,
    negated: &bool,
    low: &sqlparser::ast::Expr,
    high: &sqlparser::ast::Expr,
    column_name: &str,
) -> sqlparser::ast::Expr {
    sqlparser::ast::Expr::Between {
        expr: Box::new(replace_column_refs(inner, column_name)),
        negated: *negated,
        low: Box::new(replace_column_refs(low, column_name)),
        high: Box::new(replace_column_refs(high, column_name)),
    }
}
