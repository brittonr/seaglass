const CONSTANT_GROUP_KEY_PREFIX: &str = "__seaglass_internal_constant_group_key_";

enum GroupedProjectionItem {
    /// Aggregates and row-independent constants evaluated per output group.
    Aggregate {
        alias: Option<String>,
    },
    GroupReference {
        rendered: String,
        alias: Option<String>,
        /// The translated item, evaluated over the grouped output when it is an
        /// expression of plain-column keys rather than a key itself.
        expr: Expr,
        /// Output name for such an expression without an alias: its SQL text.
        sql: String,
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
        sqlparser::ast::GroupByExpr::All => projection
            .iter()
            .filter_map(|item| match item {
                sqlparser::ast::SelectItem::UnnamedExpr(expr)
                | sqlparser::ast::SelectItem::ExprWithAlias { expr, .. }
                    if !expr_contains_aggregate(expr)
                        && !crate::engine::polars_translator::expression_is_constant(expr) =>
                {
                    Some(expr)
                }
                sqlparser::ast::SelectItem::Wildcard(_)
                | sqlparser::ast::SelectItem::QualifiedWildcard(_, _) => None,
                _ => None,
            })
            .map(|expr| translate_statement_expr(expr, now_utc))
            .collect::<Result<Vec<Expr>>>(),
        sqlparser::ast::GroupByExpr::Expressions(exprs) => exprs
            .iter()
            .enumerate()
            .map(|(index, expr)| {
                let resolved = resolve_group_ordinal(expr, projection)?;
                if expr_contains_aggregate(resolved) {
                    return Err(ExpressionError::UnsupportedOperation(
                        "aggregate expressions are not allowed in GROUP BY".to_string(),
                    ));
                }
                let key = translate_statement_expr(resolved, now_utc)?;
                if crate::engine::polars_translator::expression_is_constant(resolved) {
                    // Match FROM cardinality, including zero rows, without reusing source names.
                    let key = key.map(Ok, |_, field| crate::engine::polars_translator::materialized_output_field(field));
                    Ok(polars_lazy::dsl::repeat(key, polars_lazy::dsl::len())
                        .alias(format!("{CONSTANT_GROUP_KEY_PREFIX}{index}")))
                } else {
                    Ok(key)
                }
            })
            .collect::<Result<Vec<Expr>>>(),
    }
}

/// Upper bound for hidden ORDER-BY and HAVING aggregates computed alongside a GROUP BY.
const MAX_HIDDEN_AGGREGATES: usize = 16;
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

/// Resolve a 1-based integer GROUP BY position; other expressions remain keys.
fn resolve_group_ordinal<'a>(
    expr: &'a sqlparser::ast::Expr,
    projection: &'a [sqlparser::ast::SelectItem],
) -> Result<&'a sqlparser::ast::Expr> {
    let Some(index) = projection_ordinal_index(expr, projection.len(), "GROUP BY")? else {
        return Ok(expr);
    };
    match projection.get(index) {
        Some(sqlparser::ast::SelectItem::UnnamedExpr(inner))
        | Some(sqlparser::ast::SelectItem::ExprWithAlias { expr: inner, .. }) => Ok(inner),
        Some(sqlparser::ast::SelectItem::Wildcard(_))
        | Some(sqlparser::ast::SelectItem::QualifiedWildcard(..)) => {
            Err(ExpressionError::UnsupportedOperation("GROUP BY positions cannot refer to wildcard SELECT items".to_string()))
        }
        None => Err(ExpressionError::UnsupportedOperation(
            "GROUP BY positional SELECT item is missing".to_string(),
        )),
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
                let alias = unnamed_select_alias(expr);
                if expr_contains_aggregate(expr)
                    || crate::engine::polars_translator::expression_is_constant(expr)
                {
                    let aggregated = match alias.as_deref() {
                        Some(alias) => polars_expr.alias(alias),
                        None => polars_expr,
                    };
                    agg_exprs.push(aggregated);
                    items.push(GroupedProjectionItem::Aggregate { alias });
                } else {
                    items.push(GroupedProjectionItem::GroupReference {
                        rendered: format!("{polars_expr}"),
                        alias,
                        expr: polars_expr,
                        sql: expr.to_string(),
                    });
                }
            }
            sqlparser::ast::SelectItem::ExprWithAlias { expr, alias } => {
                let polars_expr = translate_statement_expr(expr, now_utc)?;
                if expr_contains_aggregate(expr)
                    || crate::engine::polars_translator::expression_is_constant(expr)
                {
                    agg_exprs.push(polars_expr.alias(&alias.value));
                    items.push(GroupedProjectionItem::Aggregate {
                        alias: Some(alias.value.clone()),
                    });
                } else {
                    items.push(GroupedProjectionItem::GroupReference {
                        rendered: format!("{polars_expr}"),
                        alias: Some(alias.value.clone()),
                        expr: polars_expr,
                        sql: expr.to_string(),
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
            GroupedProjectionItem::GroupReference { rendered, alias, expr, sql } => {
                let written = sql.as_str();
                let Some(key_position) =
                    group_keys.iter().position(|key| format!("{key}") == *rendered)
                else {
                    // `UPPER(r)` with `GROUP BY r`: every column it reads is a plain
                    // key, so it has one value per group; evaluate it on the output.
                    if reads_only_plain_keys(expr, group_keys, &agg_names) {
                        let name = alias.as_deref().unwrap_or(sql.as_str());
                        ordered.push(expr.clone().alias(name));
                        continue;
                    }
                    return Err(ExpressionError::UnsupportedOperation(format!(
                        "non-aggregate select item '{written}' is not a GROUP BY key"
                    )));
                };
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

/// Whether `expr` reads only columns that are plain-column GROUP BY keys, which
/// keep their names in the grouped output.
fn reads_only_plain_keys(expr: &Expr, group_keys: &[Expr], output_names: &[String]) -> bool {
    let plain_keys: Vec<&str> = group_keys
        .iter()
        .zip(output_names)
        .filter(|(key, _)| matches!(key, Expr::Column(_)))
        .map(|(_, name)| name.as_str())
        .collect();
    let roots = expr.clone().meta().root_names();
    !roots.is_empty() && roots.iter().all(|root| plain_keys.contains(&root.as_str()))
}
