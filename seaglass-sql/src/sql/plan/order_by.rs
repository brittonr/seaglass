/// ORDER BY translation, sorting, and aggregate-path validation.

/// Apply ORDER BY clause.
fn apply_order_by(
    lazy: LazyFrame,
    order_by: &[sqlparser::ast::OrderByExpr],
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    let mut sort_exprs: Vec<Expr> = Vec::with_capacity(5); // Typical ORDER BY has 1-5 columns
    let mut descending: Vec<bool> = Vec::with_capacity(5);
    let mut nulls_last: Vec<bool> = Vec::with_capacity(5);

    for order in order_by {
        let expr = translate_statement_expr(&order.expr, now_utc)?;
        sort_exprs.push(expr);
        descending.push(order.asc.map(|asc| !asc).unwrap_or(false));
        nulls_last.push(order.nulls_first.map(|nf| !nf).unwrap_or(true));
    }

    sort_lazy(lazy, sort_exprs, descending, nulls_last)
}

/// Apply ORDER BY against the pre-projection relation.
///
/// SELECT aliases are resolved by substituting the aliased expression, so a
/// single mechanism (pre-projection sorting) covers both alias references
/// and direct source-column references. The projection afterwards keeps the
/// output shape identical to an unordered SELECT.
fn apply_plain_order_by(
    lazy: LazyFrame,
    order_by: &[sqlparser::ast::OrderByExpr],
    projection: &[sqlparser::ast::SelectItem],
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    debug_assert!(!order_by.is_empty(), "plain ORDER BY requires terms");
    let mut sort_exprs: Vec<Expr> = Vec::with_capacity(5); // Typical ORDER BY has 1-5 columns
    let mut descending: Vec<bool> = Vec::with_capacity(5);
    let mut nulls_last: Vec<bool> = Vec::with_capacity(5);

    for order in order_by {
        let resolved = resolve_plain_order_term(&order.expr, projection);
        let expr = translate_statement_expr(&resolved, now_utc)?;
        sort_exprs.push(expr);
        descending.push(order.asc.map(|asc| !asc).unwrap_or(false));
        nulls_last.push(order.nulls_first.map(|nf| !nf).unwrap_or(true));
    }

    sort_lazy(lazy, sort_exprs, descending, nulls_last)
}

/// Resolve a plain SELECT ORDER BY term: 1-based ordinals and aliases first,
/// then unchanged. Sorting still runs against the pre-projection relation.
fn resolve_plain_order_term(
    expr: &sqlparser::ast::Expr,
    projection: &[sqlparser::ast::SelectItem],
) -> sqlparser::ast::Expr {
    let resolved = resolve_order_ordinal(expr, projection);
    resolve_order_alias(&resolved, projection)
}

/// Map a 1-based ORDER BY ordinal to the underlying SELECT item expression.
fn resolve_order_ordinal(
    expr: &sqlparser::ast::Expr,
    projection: &[sqlparser::ast::SelectItem],
) -> sqlparser::ast::Expr {
    let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) = expr else {
        return expr.clone();
    };
    let Ok(index) = text.parse::<usize>() else {
        return expr.clone();
    };
    debug_assert!(index >= 1, "ordinal index is 1-based");
    debug_assert!(
        !projection.is_empty(),
        "ordinal resolution needs a projected SELECT item"
    );
    if index == 0 {
        return expr.clone();
    }
    match projection.get(index.saturating_sub(1)) {
        Some(sqlparser::ast::SelectItem::UnnamedExpr(inner))
        | Some(sqlparser::ast::SelectItem::ExprWithAlias { expr: inner, .. }) => inner.clone(),
        Some(sqlparser::ast::SelectItem::Wildcard(_))
        | Some(sqlparser::ast::SelectItem::QualifiedWildcard(..)) => expr.clone(),
        None => expr.clone(),
    }
}

/// Resolve an aggregate-path ORDER BY ordinal to the projected output name.
/// Aliased items become their alias; unaliased items keep the expression.
fn resolve_aggregate_order_term(
    expr: &sqlparser::ast::Expr,
    projection: &[sqlparser::ast::SelectItem],
) -> sqlparser::ast::Expr {
    let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) = expr else {
        return expr.clone();
    };
    let Ok(index) = text.parse::<usize>() else {
        return expr.clone();
    };
    debug_assert!(index >= 1, "ordinal index is 1-based");
    debug_assert!(
        !projection.is_empty(),
        "ordinal resolution needs a projected SELECT item"
    );
    if index == 0 {
        return expr.clone();
    }
    match projection.get(index.saturating_sub(1)) {
        Some(sqlparser::ast::SelectItem::ExprWithAlias { alias, .. }) => {
            sqlparser::ast::Expr::Identifier(alias.clone())
        }
        Some(sqlparser::ast::SelectItem::UnnamedExpr(inner)) => inner.clone(),
        Some(sqlparser::ast::SelectItem::Wildcard(_))
        | Some(sqlparser::ast::SelectItem::QualifiedWildcard(..)) => expr.clone(),
        None => expr.clone(),
    }
}

/// Returns the aliased expression when the term is a bare identifier that
/// names a SELECT alias; otherwise returns the term unchanged.
fn resolve_order_alias(
    expr: &sqlparser::ast::Expr,
    projection: &[sqlparser::ast::SelectItem],
) -> sqlparser::ast::Expr {
    if let sqlparser::ast::Expr::Identifier(identifier) = expr {
        for item in projection {
            if let sqlparser::ast::SelectItem::ExprWithAlias {
                expr: aliased,
                alias,
            } = item
            {
                if alias.value.eq_ignore_ascii_case(&identifier.value) {
                    return aliased.clone();
                }
            }
        }
    }
    expr.clone()
}

fn sort_lazy(
    lazy: LazyFrame,
    sort_exprs: Vec<Expr>,
    descending: Vec<bool>,
    nulls_last: Vec<bool>,
) -> Result<LazyFrame> {
    debug_assert_eq!(
        sort_exprs.len(),
        descending.len(),
        "every sort expression needs a direction"
    );
    debug_assert_eq!(
        sort_exprs.len(),
        nulls_last.len(),
        "every sort expression needs a null placement"
    );

    let sort_options = SortMultipleOptions::new()
        .with_order_descending_multi(descending)
        .with_nulls_last_multi(nulls_last)
        .with_maintain_order(true);

    Ok(lazy.sort_by_exprs(&sort_exprs, sort_options))
}

/// Validates aggregate-path ORDER BY terms against the post-aggregation
/// schema. Terms that contain aggregates or name SELECT aliases are left to
/// the query-level sort over projected columns; plain identifiers that do
/// not resolve after aggregation get the dedicated unsupported error.
fn validate_aggregate_order_by(
    lazy: &LazyFrame,
    order_by: &[sqlparser::ast::OrderByExpr],
    projection: &[sqlparser::ast::SelectItem],
) -> Result<()> {
    debug_assert!(!order_by.is_empty(), "aggregate validation needs terms");
    let schema = lazy.clone().collect_schema().map_err(|error| {
        ExpressionError::EvaluationError(format!("aggregate schema resolution failed: {error}"))
    })?;
    debug_assert!(
        schema.iter_names().count() > 0,
        "post-aggregation schema should expose projected columns"
    );
    for order in order_by {
        if expr_contains_aggregate(&order.expr) || matches_alias(&order.expr, projection) {
            continue;
        }
        if let Some(name) = identifier_name(&order.expr) {
            let is_full_match = schema.iter_names().any(|column| column.as_str() == name.0);
            let is_suffix_match = name
                .1
                .as_ref()
                .is_some_and(|suffix| schema.iter_names().any(|column| column.as_str() == suffix));
            if !is_full_match && !is_suffix_match {
                return Err(ExpressionError::AggregateOrderByNotSupported { term: name.0 });
            }
        }
        // Non-identifier, non-aggregate expressions keep existing behavior:
        // they must resolve against projected columns at the query level.
    }
    Ok(())
}

/// True when the expression is a bare identifier naming a SELECT alias.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "alias matching walks external sqlparser AST types that are not const-compatible"
    )
)]
fn matches_alias(expr: &sqlparser::ast::Expr, projection: &[sqlparser::ast::SelectItem]) -> bool {
    if let sqlparser::ast::Expr::Identifier(identifier) = expr {
        return projection.iter().any(|item| match item {
            sqlparser::ast::SelectItem::ExprWithAlias { alias, .. } => {
                alias.value.eq_ignore_ascii_case(&identifier.value)
            }
            _ => false,
        });
    }
    false
}

/// Extracts the dotted identifier text and its trailing segment, if any.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "identifier extraction allocates Strings from external sqlparser AST types"
    )
)]
fn identifier_name(expr: &sqlparser::ast::Expr) -> Option<(String, Option<String>)> {
    match expr {
        sqlparser::ast::Expr::Identifier(identifier) => Some((identifier.value.clone(), None)),
        sqlparser::ast::Expr::CompoundIdentifier(parts) if !parts.is_empty() => {
            let joined = parts
                .iter()
                .map(|part| part.value.as_str())
                .collect::<Vec<_>>()
                .join(".");
            let last = parts.last().map(|part| part.value.clone());
            Some((joined, last))
        }
        _ => None,
    }
}

/// Maps an aggregate-path sort failure to the dedicated unsupported error
/// when the failing clause orders over an unprojected aggregate.
fn dedicated_aggregate_error(
    order_by: &[sqlparser::ast::OrderByExpr],
    original: ExpressionError,
) -> ExpressionError {
    for order in order_by {
        if expr_contains_aggregate(&order.expr) {
            return ExpressionError::AggregateOrderByNotSupported {
                term: order.expr.to_string(),
            };
        }
    }
    original
}
