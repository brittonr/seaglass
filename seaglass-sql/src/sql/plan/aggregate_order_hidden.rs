// Hidden ORDER-BY aggregate handling for the aggregation path.
//
// ORDER BY terms that reference aggregates absent from the SELECT
// projection are computed as hidden marker columns inside the group-by
// (see grouped/projection.rs). This module rewrites those terms to their
// marker identifiers for sorting and drops the marker columns afterward,
// so the final projection shape never exposes them.
// --------------------------------------------------------------------------

/// Apply ORDER BY over an aggregated frame.
///
/// `hidden_terms` holds one entry per ORDER BY term in the same order.
/// Aggregate-bearing terms carry a marker alias and a translated aggregate
/// expression; every other term is `None` and sorts normally. The marker
/// columns listed in `hidden_pairs` are dropped after sorting.
fn apply_aggregate_order_by_with_hidden_sort_aggregates(
    lazy: LazyFrame,
    order_by: &[sqlparser::ast::OrderByExpr],
    hidden_terms: &[Option<(String, Expr)>],
    projection: &[sqlparser::ast::SelectItem],
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    debug_assert!(
        hidden_terms.len() == order_by.len(),
        "hidden sort-aggregate markers must stay aligned with ORDER BY terms"
    );
    let hidden_pairs = hidden_terms
        .iter()
        .filter_map(Clone::clone)
        .collect::<Vec<(String, Expr)>>();
    let resolved_order_by = order_by
        .iter()
        .map(|order| sqlparser::ast::OrderByExpr {
            expr: resolve_aggregate_order_term(&order.expr, projection),
            asc: order.asc,
            nulls_first: order.nulls_first,
        })
        .collect::<Vec<_>>();
    validate_aggregate_order_by(&lazy, &resolved_order_by, projection)?;
    let sort_order_by = order_by
        .iter()
        .enumerate()
        .map(|(index, order)| sqlparser::ast::OrderByExpr {
            expr: hidden_terms[index]
                .as_ref()
                .map(|(marker, _)| {
                    sqlparser::ast::Expr::Identifier(sqlparser::ast::Ident::new(marker))
                })
                .unwrap_or_else(|| resolve_aggregate_order_term(&order.expr, projection)),
            asc: order.asc,
            nulls_first: order.nulls_first,
        })
        .collect::<Vec<_>>();
    let ordered = apply_order_by(lazy, &sort_order_by, now_utc)
        .map_err(|error| dedicated_aggregate_error(&resolved_order_by, error))?;
    if hidden_pairs.is_empty() {
        return Ok(ordered);
    }
    let markers = hidden_pairs
        .iter()
        .map(|(marker, _)| marker.as_str())
        .collect::<Vec<_>>();
    Ok(ordered.drop(cols(markers)))
}

/// True when a GROUP BY expression lists at least one key.
fn query_has_group_by(group_by: &sqlparser::ast::GroupByExpr) -> bool {
    matches!(
        group_by,
        sqlparser::ast::GroupByExpr::Expressions(exprs) if !exprs.is_empty()
    )
}

/// True when any SELECT item carries an aggregate expression.
fn projection_has_aggregates(projection: &[sqlparser::ast::SelectItem]) -> bool {
    projection.iter().any(|item| match item {
        sqlparser::ast::SelectItem::UnnamedExpr(expr)
        | sqlparser::ast::SelectItem::ExprWithAlias { expr, .. } => expr_contains_aggregate(expr),
        _ => false,
    })
}
