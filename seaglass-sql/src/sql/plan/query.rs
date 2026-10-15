// Hidden ORDER BY aggregates over unprojected aggregate terms.
include!("aggregate_order_hidden.rs");

/// Execute a parsed query (SELECT body + ORDER BY + LIMIT).
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "SQL subquery walk bounded by MAX_SUBQUERY_DEPTH"
    )
)]
fn execute_query(
    query: &sqlparser::ast::Query,
    tables: &HashMap<String, DataFrame>,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<DataFrame> {
    debug_assert!(
        depth <= MAX_SUBQUERY_DEPTH.saturating_add(1),
        "depth check should catch excessive recursion"
    );
    debug_assert!(
        tables.len() <= MAX_TABLE_REGISTRY_ENTRIES,
        "table registry should not be excessively large"
    );

    if depth > MAX_SUBQUERY_DEPTH {
        return Err(ExpressionError::RecursionDepthExceeded(MAX_SUBQUERY_DEPTH));
    }

    // Handle CTEs (WITH clauses)
    let mut local_tables = tables.clone();
    for cte in &query.with.as_ref().map_or(vec![], |w| w.cte_tables.clone()) {
        let cte_name = cte.alias.name.value.to_lowercase();
        let cte_df = execute_query(&cte.query, &local_tables, depth.saturating_add(1), now_utc)?;
        local_tables.insert(cte_name, cte_df);
    }

    let is_select_body = matches!(query.body.as_ref(), sqlparser::ast::SetExpr::Select(_));
    let df = match query.body.as_ref() {
        sqlparser::ast::SetExpr::Select(select) => {
            execute_select(select, &local_tables, depth, now_utc, &query.order_by)?
        }
        sqlparser::ast::SetExpr::SetOperation {
            op,
            left,
            right,
            set_quantifier,
            ..
        } => {
            let qf = QueryFrame {
                tables: &local_tables,
                depth,
                now_utc,
            };
            execute_set_operation(op, left, right, set_quantifier, &qf)?
        }
        _ => {
            return Err(ExpressionError::UnsupportedOperation(
                "only SELECT and UNION/INTERSECT/EXCEPT queries are supported".to_string(),
            ));
        }
    };

    let mut lazy = df.lazy();

    // ORDER BY at query level applies only to set-operation bodies. For a
    // plain SELECT body the clause was already applied against the
    // pre-projection relation inside execute_select, which is where source
    // columns and qualified references still resolve (standard SQL
    // semantics). Set-operation output has no pre-projection relation, so
    // ordering resolves against the combined output schema.
    let order_by_at_query_level: &[sqlparser::ast::OrderByExpr] =
        if is_select_body { &[] } else { &query.order_by };
    if !order_by_at_query_level.is_empty() {
        lazy = apply_order_by(lazy, order_by_at_query_level, now_utc)?;
    }

    // LIMIT / OFFSET
    if let Some(limit_expr) = &query.limit {
        let take_rows = eval_literal_u32(limit_expr)?;
        let skip_rows = query
            .offset
            .as_ref()
            .map(|o| eval_literal_u32(&o.value))
            .transpose()?
            .unwrap_or(0);
        lazy = lazy.slice(skip_rows as i64, take_rows);
    } else if let Some(offset_clause) = &query.offset {
        let skip_rows = eval_literal_u32(&offset_clause.value)?;
        lazy = lazy.slice(skip_rows as i64, u32::MAX);
    }

    lazy.collect_in_memory()
        .map_err(|e| ExpressionError::EvaluationError(format!("query execution failed: {e}")))
}

/// Execute a SELECT statement body.
///
/// `order_by` carries the enclosing query's ORDER BY clause. Plain-projection
/// bodies sort against the pre-projection relation before the final
/// projection; aggregation bodies validate the terms against the
/// post-aggregation schema instead.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::nondeterministic_output,
        reason = "tables is an index-only lookup registry; FROM and ORDER BY iteration follows the sqlparser vector order, so no hash iteration reaches ordered output"
    )
)]
fn execute_select(
    select: &sqlparser::ast::Select,
    tables: &HashMap<String, DataFrame>,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
    order_by: &[sqlparser::ast::OrderByExpr],
) -> Result<DataFrame> {
    debug_assert!(
        !select.projection.is_empty(),
        "SELECT projection should not be empty"
    );
    debug_assert!(
        select.projection.len() <= MAX_SELECT_PROJECTION_ITEMS,
        "projection should not have excessive items"
    );

    // FROM clause — resolve base table(s)
    let mut lazy = resolve_from(&select.from, tables, depth, now_utc)?;

    // WHERE clause
    if let Some(selection) = &select.selection {
        let filter_expr = translate_statement_expr(selection, now_utc)?;
        lazy = lazy.filter(filter_expr);
    }

    // GROUP BY + SELECT (aggregation path) or plain SELECT
    let has_group_by = query_has_group_by(&select.group_by);
    let has_aggregates = projection_has_aggregates(&select.projection);

    if has_group_by || has_aggregates {
        let hidden_sort_aggs = extract_hidden_sort_aggregates(order_by, now_utc)?;
        let hidden_pairs = hidden_sort_aggs
            .iter()
            .filter_map(Clone::clone)
            .collect::<Vec<(String, Expr)>>();
        lazy = apply_group_by_and_select(
            lazy,
            &select.projection,
            &select.group_by,
            now_utc,
            &hidden_pairs,
        )?;

        // HAVING (post-aggregation filter)
        if let Some(having) = &select.having {
            let having_expr = translate_statement_expr(having, now_utc)?;
            lazy = lazy.filter(having_expr);
        }

        // Aggregate terms sort via hidden markers; the caller drops them.
        if !order_by.is_empty() {
            lazy = apply_aggregate_order_by_with_hidden_sort_aggregates(
                lazy,
                order_by,
                &hidden_sort_aggs,
                &select.projection,
                now_utc,
            )?;
        }
    } else {
        // Plain SELECT without aggregation. Standard SQL evaluates ORDER BY
        // over the FROM relation extended with SELECT aliases, so sort
        // before the final projection; projected output shape is unchanged.
        if !order_by.is_empty() {
            lazy = apply_plain_order_by(lazy, order_by, &select.projection, now_utc)?;
        }
        lazy = apply_select(lazy, &select.projection, now_utc)?;
    }

    // DISTINCT
    if let Some(sqlparser::ast::Distinct::Distinct) = &select.distinct {
        lazy = lazy.unique_stable(None, UniqueKeepStrategy::First);
    }

    lazy.collect_in_memory()
        .map_err(|error| select_execution_error(select, error))
}

/// Resolve FROM clause into a LazyFrame.
///
/// Handles single tables, multiple tables (implicit cross join), and explicit JOINs.
fn resolve_from(
    from: &[sqlparser::ast::TableWithJoins],
    tables: &HashMap<String, DataFrame>,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    if from.is_empty() {
        return Err(ExpressionError::SyntaxError(
            "SELECT requires a FROM clause".to_string(),
        ));
    }

    // Start with the first table
    let mut lazy = resolve_table_factor(&from[0].relation, tables, depth, now_utc)?;

    // Apply explicit JOINs on the first FROM item
    for join in &from[0].joins {
        lazy = apply_join(lazy, join, tables, depth, now_utc)?;
    }

    // Multiple FROM items = implicit CROSS JOIN
    for table_with_joins in from.iter().skip(1) {
        let right = resolve_table_factor(&table_with_joins.relation, tables, depth, now_utc)?;
        lazy = cross_join_lazy(lazy, right)?;

        for join in &table_with_joins.joins {
            lazy = apply_join(lazy, join, tables, depth, now_utc)?;
        }
    }

    Ok(lazy)
}

/// Resolve a single table reference to a LazyFrame.
fn resolve_table_factor(
    factor: &sqlparser::ast::TableFactor,
    tables: &HashMap<String, DataFrame>,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    match factor {
        sqlparser::ast::TableFactor::Table { name, alias, .. } => {
            let table_name = name
                .0
                .iter()
                .map(|p| p.value.as_str())
                .collect::<Vec<_>>()
                .join(".");
            let table_name_lower = table_name.to_lowercase();

            let df = tables
                .get(&table_name_lower)
                .or_else(|| tables.get(&table_name))
                .ok_or_else(|| {
                    let mut available_tables =
                        tables.keys().map(String::as_str).collect::<Vec<_>>();
                    available_tables.sort_unstable();
                    ExpressionError::EvaluationError(format!(
                        "table '{table_name}' not found. Available tables: {}",
                        available_tables.join(", ")
                    ))
                })?;

            let lazy = df.clone().lazy();

            // If the table has an alias, rename all columns with the alias prefix
            // so qualified references like "t.col" work
            if let Some(alias) = alias {
                let alias_name = &alias.name.value;
                let schema = df.schema();
                let renames: Vec<Expr> = schema
                    .iter_names()
                    .map(|name| col(name.as_str()).alias(format!("{alias_name}.{name}")))
                    .collect();
                if !renames.is_empty() {
                    return Ok(lazy.select(renames));
                }
            }

            Ok(lazy)
        }
        sqlparser::ast::TableFactor::Derived {
            subquery, alias, ..
        } => {
            let result = execute_query(subquery, tables, depth.saturating_add(1), now_utc)?;

            if let Some(alias) = alias {
                let alias_name = &alias.name.value;
                let schema = result.schema();
                let renames: Vec<Expr> = schema
                    .iter_names()
                    .map(|name| col(name.as_str()).alias(format!("{alias_name}.{name}")))
                    .collect();
                if !renames.is_empty() {
                    return Ok(result.lazy().select(renames));
                }
            }

            Ok(result.lazy())
        }
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "unsupported table factor: {factor}"
        ))),
    }
}
