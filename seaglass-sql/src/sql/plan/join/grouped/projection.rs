enum GroupedProjectionItem {
    Aggregate {
        alias: Option<String>,
    },
    GroupReference {
        rendered: String,
        alias: Option<String>,
    },
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "group-key collection lowers sqlparser expressions through non-const Polars translation APIs"
    )
)]
fn collect_group_keys(
    group_by: &sqlparser::ast::GroupByExpr,
    projection: &[sqlparser::ast::SelectItem],
    now_utc: Option<&DateTimeUtc>,
) -> Result<Vec<Expr>> {
    match group_by {
        sqlparser::ast::GroupByExpr::All => Err(ExpressionError::UnsupportedOperation(
            "GROUP BY ALL not supported".to_string(),
        )),
        sqlparser::ast::GroupByExpr::Expressions(exprs) => exprs
            .iter()
            .map(|expr| {
                let resolved = resolve_group_ordinal(expr, projection);
                translate_statement_expr(&resolved, now_utc)
            })
            .collect::<Result<Vec<Expr>>>(),
    }
}

/// Upper bound for hidden ORDER-BY aggregates computed alongside a GROUP BY.
const MAX_HIDDEN_AGGREGATES: usize = 8;
/// Marker prefix for hidden aggregate columns requested by ORDER BY.
const HIDDEN_ORDER_AGG_PREFIX: &str = "__seaglass_sort_agg_";

/// Extract unprojected aggregate ORDER BY terms as hidden sort aggregates.
///
/// Returns one aligned entry per ORDER BY term. Aggregate-bearing terms get
/// a unique marker name plus the translated aggregate expression; all other
/// terms get `None` so the caller can resolve them normally.
fn extract_hidden_sort_aggregates(
    order_by: &[sqlparser::ast::OrderByExpr],
    now_utc: Option<&DateTimeUtc>,
) -> Result<Vec<Option<(String, Expr)>>> {
    let mut result = Vec::with_capacity(order_by.len());
    for (index, order) in order_by.iter().enumerate() {
        debug_assert!(
            result.len() <= MAX_HIDDEN_AGGREGATES,
            "hidden aggregate bound"
        );
        if expr_contains_aggregate(&order.expr) {
            let expr = translate_statement_expr(&order.expr, now_utc)?;
            let marker = format!("{HIDDEN_ORDER_AGG_PREFIX}{index}");
            result.push(Some((marker, expr)));
        } else {
            result.push(None);
        }
    }
    Ok(result)
}

/// Map a 1-based GROUP BY ordinal to the underlying SELECT item expression.
fn resolve_group_ordinal(
    expr: &sqlparser::ast::Expr,
    projection: &[sqlparser::ast::SelectItem],
) -> sqlparser::ast::Expr {
    let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) = expr else {
        return expr.clone();
    };
    let Ok(index) = text.parse::<usize>() else {
        return expr.clone();
    };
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

fn classify_grouped_projection(
    projection: &[sqlparser::ast::SelectItem],
    now_utc: Option<&DateTimeUtc>,
    extra_agg_exprs: &[Expr],
) -> Result<(Vec<GroupedProjectionItem>, Vec<Expr>)> {
    debug_assert!(
        !projection.is_empty(),
        "grouped projection should not be empty"
    );
    debug_assert!(
        projection.len() <= MAX_SELECT_PROJECTION_ITEMS,
        "grouped projection should stay within the select-item bound"
    );
    let mut items = Vec::with_capacity(projection.len());
    let mut agg_exprs = Vec::with_capacity(projection.len());
    for item in projection {
        match item {
            sqlparser::ast::SelectItem::Wildcard(_) => {
                return Err(ExpressionError::UnsupportedOperation(
                    "SELECT * not supported with GROUP BY".to_string(),
                ));
            }
            sqlparser::ast::SelectItem::QualifiedWildcard(_, _) => {
                return Err(ExpressionError::UnsupportedOperation(
                    "table.* not supported with GROUP BY".to_string(),
                ));
            }
            sqlparser::ast::SelectItem::UnnamedExpr(expr) => {
                let polars_expr = translate_statement_expr(expr, now_utc)?;
                if expr_contains_aggregate(expr) {
                    agg_exprs.push(polars_expr);
                    items.push(GroupedProjectionItem::Aggregate { alias: None });
                } else {
                    items.push(GroupedProjectionItem::GroupReference {
                        rendered: format!("{polars_expr}"),
                        alias: None,
                    });
                }
            }
            sqlparser::ast::SelectItem::ExprWithAlias { expr, alias } => {
                let polars_expr = translate_statement_expr(expr, now_utc)?;
                if expr_contains_aggregate(expr) {
                    agg_exprs.push(polars_expr.alias(&alias.value));
                    items.push(GroupedProjectionItem::Aggregate {
                        alias: Some(alias.value.clone()),
                    });
                } else {
                    items.push(GroupedProjectionItem::GroupReference {
                        rendered: format!("{polars_expr}"),
                        alias: Some(alias.value.clone()),
                    });
                }
            }
        }
    }
    // Hidden aggregates requested by ORDER BY (unprojected aggregates) are
    // computed alongside the projection aggregates and stay out of the
    // projection item list.
    agg_exprs.extend(extra_agg_exprs.iter().cloned());
    Ok((items, agg_exprs))
}

fn restore_grouped_projection_order(
    aggregated: LazyFrame,
    group_keys: &[Expr],
    items: &[GroupedProjectionItem],
    hidden_markers: &[String],
) -> Result<LazyFrame> {
    let agg_names: Vec<String> = aggregated
        .clone()
        .collect_schema()
        .map_err(|error| {
            ExpressionError::UnsupportedOperation(format!("aggregated schema: {error}"))
        })?
        .iter_names()
        .map(|name| name.to_string())
        .collect();
    debug_assert!(
        agg_names.len() >= group_keys.len(),
        "aggregated output should carry every group key"
    );

    let mut ordered = Vec::with_capacity(items.len());
    let mut next_aggregate_index = group_keys.len();
    for item in items {
        match item {
            GroupedProjectionItem::Aggregate { alias } => {
                let name = match alias {
                    Some(alias) => alias.clone(),
                    None => agg_names
                        .get(next_aggregate_index)
                        .cloned()
                        .ok_or_else(|| {
                            ExpressionError::UnsupportedOperation(format!(
                                "aggregate projection {next_aggregate_index} missing from output"
                            ))
                        })?,
                };
                next_aggregate_index += 1;
                ordered.push(col(name.as_str()));
            }
            GroupedProjectionItem::GroupReference { rendered, alias } => {
                let key_position = group_keys
                    .iter()
                    .position(|key| format!("{key}") == *rendered)
                    .ok_or_else(|| {
                        ExpressionError::UnsupportedOperation(format!(
                            "non-aggregate select item '{rendered}' is not a GROUP BY key"
                        ))
                    })?;
                let name = agg_names.get(key_position).cloned().ok_or_else(|| {
                    ExpressionError::UnsupportedOperation(format!(
                        "group key {key_position} missing from aggregated output"
                    ))
                })?;
                let column = col(name.as_str());
                let column = match alias {
                    Some(alias) => column.alias(alias),
                    None => column,
                };
                ordered.push(column);
            }
        }
    }
    // Keep hidden ORDER BY aggregates available until the sort runs; the
    // caller drops them before the final projection shape is returned.
    ordered.extend(hidden_markers.iter().map(|marker| col(marker.as_str())));
    Ok(aggregated.select(ordered))
}
