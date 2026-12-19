// Hidden ORDER BY aggregates over unprojected aggregate terms.
include!("aggregate_order_hidden.rs");
// Unqualified names over aliased FROM relations.
include!("bare_columns.rs");
// Uncorrelated IN/EXISTS/scalar subqueries, evaluated while planning.
include!("subquery_values.rs");
// Correlated EXISTS / NOT EXISTS as semi / anti joins.
include!("correlated_exists.rs");

/// Plan a top-level query and collect it once.
///
/// CTEs, derived tables, set-operation branches, ORDER BY, and LIMIT/OFFSET
/// compose into one lazy plan, so Polars can fuse LIMIT into the sort and
/// push filters and projections into the registered tables.
fn execute_query(
    query: &sqlparser::ast::Query,
    tables: &TableMap,
    now_utc: Option<&DateTimeUtc>,
) -> Result<DataFrame> {
    plan_query(query, tables, 0, now_utc)?
        .collect_in_memory()
        .map_err(|error| statement_execution_error(query, error))
}

/// Plan a parsed query (SELECT body + ORDER BY + LIMIT) without collecting it.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "SQL subquery walk bounded by MAX_SUBQUERY_DEPTH"
    )
)]
fn plan_query(
    query: &sqlparser::ast::Query,
    tables: &TableMap,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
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

    reject_unsupported_query_clauses(query)?;
    if let Some(ties) = plan_with_ties(query, tables, depth, now_utc)? {
        return Ok(ties);
    }

    let local_tables = plan_ctes(query, tables, depth, now_utc)?;

    let is_select_body = matches!(query.body.as_ref(), sqlparser::ast::SetExpr::Select(_));
    // `ORDER BY ALL` (DuckDB): sort by every output column, left to right. An unquoted
    // ALL is the keyword; a column named "ALL" must be quoted.
    let order_all = match query.order_by.as_slice() {
        [item] => matches!(&item.expr, sqlparser::ast::Expr::Identifier(ident)
            if ident.quote_style.is_none() && ident.value.eq_ignore_ascii_case("ALL"))
            .then_some(item),
        _ => None,
    };
    let query_order_by: &[sqlparser::ast::OrderByExpr] = if order_all.is_some() { &[] } else { &query.order_by };
    let mut select_order_by = query_order_by.to_vec();
    if let sqlparser::ast::SetExpr::Select(select) = query.body.as_ref() {
        for expr in select.cluster_by.iter().chain(select.sort_by.iter()) {
            select_order_by.push(sqlparser::ast::OrderByExpr {
                expr: expr.clone(),
                asc: None,
                nulls_first: None,
            });
        }
    }
    let mut lazy = match query.body.as_ref() {
        sqlparser::ast::SetExpr::Select(select) => {
            plan_select(select, &local_tables, depth, now_utc, &select_order_by)?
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
            plan_set_operation(op, left, right, set_quantifier, &qf)?
        }
        sqlparser::ast::SetExpr::Values(values) => plan_values(values, now_utc)?,
        _ => {
            return Err(ExpressionError::UnsupportedOperation(
                "only SELECT, VALUES, and UNION/INTERSECT/EXCEPT queries are supported".to_string(),
            ));
        }
    };

    // ORDER BY at query level applies only to set-operation bodies. For a
    // plain SELECT body the clause was already applied against the
    // pre-projection relation inside plan_select, which is where source
    // columns and qualified references still resolve (standard SQL
    // semantics). Set-operation output has no pre-projection relation, so
    // ordering resolves against the combined output schema.
    if let Some(item) = order_all {
        let names: Vec<String> = lazy
            .collect_schema()
            .map_err(query_execution_error)?
            .iter_names()
            .map(|name| name.as_str().to_string())
            .collect();
        let descending = item.asc == Some(false);
        // Same default as other ORDER BY terms: NULLs last unless NULLS FIRST.
        let nulls_last = item.nulls_first != Some(true);
        let options = SortMultipleOptions::new()
            .with_order_descending(descending)
            .with_nulls_last(nulls_last)
            .with_maintain_order(true);
        lazy = lazy.sort(names, options);
    }
    let order_by_at_query_level: &[sqlparser::ast::OrderByExpr] =
        if is_select_body { &[] } else { query_order_by };
    let ordered = if order_by_at_query_level.is_empty() {
        lazy
    } else {
        // A set-operation result has no query-level SELECT list, so ordinals name its own
        // output columns.
        let column_names: Vec<String> = lazy
            .collect_schema()
            .map_err(query_execution_error)?
            .iter_names()
            .map(|name| name.as_str().to_string())
            .collect();
        apply_set_operation_order_by(lazy, order_by_at_query_level, &column_names, now_utc)?
    };

    let grouped = if query.limit_by.is_empty() {
        ordered
    } else {
        apply_limit_by(ordered, query, now_utc)?
    };
    let mut limited = apply_limit_offset(grouped, query)?;
    if !order_by_at_query_level.is_empty() {
        limited.collect_schema().map_err(query_execution_error)?;
    }
    Ok(limited)
}

/// Apply `LIMIT n BY expr, ...`: keep at most `n` rows per key combination.
///
/// sqlparser stores the row count in `query.limit`, so the global limit must be
/// skipped when this clause is present. Keys resolve against the projected
/// output; ordering comes from the preceding ORDER BY.
fn apply_limit_by(
    lazy: LazyFrame,
    query: &sqlparser::ast::Query,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    let limit_expr = query.limit.as_ref().ok_or_else(|| {
        ExpressionError::UnsupportedOperation("LIMIT BY requires a row count".to_string())
    })?;
    let take_rows = eval_literal_u32(limit_expr)?;
    let keys = query
        .limit_by
        .iter()
        .map(|expr| translate_statement_expr(expr, now_utc))
        .collect::<Result<Vec<_>>>()?;
    let row_number = polars_lazy::dsl::int_range(
        lit(1_i64),
        polars_lazy::dsl::len().cast(DataType::Int64) + lit(1_i64),
        1,
        DataType::Int64,
    );
    let row_number = row_number.over(keys).map_err(|error| {
        ExpressionError::EvaluationError(format!("LIMIT BY window failed: {error}"))
    })?;
    let numbered = lazy.with_columns([row_number.alias(LIMIT_BY_ROW_NUMBER)]);
    let filtered = numbered.filter(
        col(LIMIT_BY_ROW_NUMBER).lt_eq(lit(i64::from(take_rows))),
    );
    Ok(filtered.drop(cols([LIMIT_BY_ROW_NUMBER])))
}

/// Fail closed on query-level clauses the planner never applies.
///
/// sqlparser accepts them, and skipping one returns rows that ignore it:
/// `FETCH FIRST 2 ROWS ONLY` returned every row. The destructuring has no `..`
/// on purpose: a sqlparser upgrade that adds a field fails to compile here until
/// the planner consumes or refuses it (extend `tests/unsupported_query_clauses.rs`).
fn reject_unsupported_query_clauses(query: &sqlparser::ast::Query) -> Result<()> {
    let sqlparser::ast::Query {
        with: _,     // plan_ctes
        body: _,     // plan_query dispatches on the body; validate_query refuses other kinds
        order_by: _, // plan_query (ORDER BY ALL included)
        limit,       // apply_limit_offset, or the row count of apply_limit_by
        limit_by: _, // apply_limit_by
        offset: _,   // apply_limit_offset
        fetch,       // plan_with_ties and apply_limit_offset
        locks: _,    // FOR UPDATE/SHARE: row locks mean nothing over in-memory frames
    } = query;
    if fetch.is_some() && limit.is_some() {
        return Err(unsupported_clause(
            "LIMIT together with FETCH",
            Some("use one row-limiting clause"),
        ));
    }
    Ok(())
}

/// Fail closed on SELECT-level clauses the planner never applies (`SELECT ... INTO`,
/// a wildcard with options beside other projections); a non-explode `LATERAL VIEW`
/// is refused by `apply_lateral_views`. Exhaustive like `reject_unsupported_query_clauses`.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "the length is the exhaustive field list; a refusal returns an error, not an assertion"
    )
)]
fn reject_unsupported_select_clauses(select: &sqlparser::ast::Select) -> Result<()> {
    let sqlparser::ast::Select {
        distinct: _,      // DISTINCT / DISTINCT ON in plan_select
        top: _,           // plan_with_ties and plan_select
        projection,       // plan_select; wildcard mixing checked below
        into,             // refused below
        from: _,          // resolve_from
        lateral_views: _, // apply_lateral_views (explode/posexplode only)
        selection: _,     // WHERE in plan_select
        group_by: _,      // apply_group_by_and_select
        cluster_by: _,    // global sort in plan_query
        distribute_by: _, // single-partition engine: a no-op
        sort_by: _,       // global sort in plan_query
        having: _,        // apply_group_by_and_select
        named_window: _,  // inline_named_windows
        qualify: _,       // plan_select
    } = select;
    if into.is_some() {
        return Err(unsupported_clause("SELECT ... INTO", None));
    }
    reject_wildcard_with_other_projections(projection)
}

/// `WINDOW w AS (PARTITION BY ...)` names a window that `OVER w` uses; replace
/// each reference with the definition so the translator sees ordinary windows.
fn inline_named_windows(
    select: &sqlparser::ast::Select,
    order_by: &[sqlparser::ast::OrderByExpr],
) -> Result<Option<(sqlparser::ast::Select, Vec<sqlparser::ast::OrderByExpr>)>> {
    struct Inline<'w> {
        windows: &'w [sqlparser::ast::NamedWindowDefinition],
        missing: Option<String>,
    }
    impl sqlparser::ast::VisitorMut for Inline<'_> {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &mut sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if let sqlparser::ast::Expr::Function(function) = expr {
                if let Some(sqlparser::ast::WindowType::NamedWindow(name)) = &function.over {
                    let Some(definition) = self
                        .windows
                        .iter()
                        .find(|window| window.0.value.eq_ignore_ascii_case(&name.value))
                    else {
                        self.missing = Some(name.value.clone());
                        return std::ops::ControlFlow::Break(());
                    };
                    function.over = Some(sqlparser::ast::WindowType::WindowSpec(definition.1.clone()));
                }
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let uses_named = {
        struct Uses(bool);
        impl sqlparser::ast::Visitor for Uses {
            type Break = ();
            fn pre_visit_expr(&mut self, expr: &sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
                if matches!(expr, sqlparser::ast::Expr::Function(function)
                    if matches!(function.over, Some(sqlparser::ast::WindowType::NamedWindow(_))))
                {
                    self.0 = true;
                    return std::ops::ControlFlow::Break(());
                }
                std::ops::ControlFlow::Continue(())
            }
        }
        let mut uses = Uses(false);
        let _ = sqlparser::ast::Visit::visit(select, &mut uses);
        for item in order_by {
            let _ = sqlparser::ast::Visit::visit(item, &mut uses);
        }
        uses.0
    };
    if select.named_window.is_empty() && !uses_named {
        return Ok(None);
    }
    let mut select = select.clone();
    let mut order_by = order_by.to_vec();
    let windows = std::mem::take(&mut select.named_window);
    let mut inline = Inline { windows: &windows, missing: None };
    let _ = sqlparser::ast::VisitMut::visit(&mut select, &mut inline);
    for item in &mut order_by {
        let _ = sqlparser::ast::VisitMut::visit(item, &mut inline);
    }
    if let Some(name) = inline.missing {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "window '{name}' is not defined; add `WINDOW {name} AS (...)` to this SELECT"
        )));
    }
    Ok(Some((select, order_by)))
}

/// `SELECT *, extra` needs the input schema to expand `*`; the plain projection passed the
/// relation through and dropped `extra`, while the grouped path refused it only at execution.
fn reject_wildcard_with_other_projections(
    projection: &[sqlparser::ast::SelectItem],
) -> Result<()> {
    let wildcard_options_present = projection.iter().any(|item| match item {
        sqlparser::ast::SelectItem::Wildcard(options)
        | sqlparser::ast::SelectItem::QualifiedWildcard(_, options) => {
            *options != sqlparser::ast::WildcardAdditionalOptions::default()
        }
        _ => false,
    });
    if wildcard_options_present && projection.len() > 1 {
        return Err(unsupported_clause(
            "SELECT * options with other projections",
            Some("use the wildcard projection alone or name every column"),
        ));
    }
    Ok(())
}

/// Apply wildcard EXCLUDE/EXCEPT/REPLACE/RENAME before the final projection.
fn apply_wildcard_projection(
    mut lazy: LazyFrame,
    projection: &[sqlparser::ast::SelectItem],
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    let mut excluded = Vec::new();
    let mut replacements: Vec<(String, Expr)> = Vec::new();
    let mut renames: Vec<(String, String)> = Vec::new();
    for item in projection {
        let sqlparser::ast::SelectItem::Wildcard(options) = item else {
            continue;
        };
        if options.opt_exclude.is_some() && options.opt_except.is_some() {
            return Err(unsupported_clause(
                "SELECT * with both EXCLUDE and EXCEPT",
                Some("use one wildcard exclusion form"),
            ));
        }
        if let Some(exclude) = &options.opt_exclude {
            match exclude {
                sqlparser::ast::ExcludeSelectItem::Single(column) => {
                    excluded.push(column.value.clone());
                }
                sqlparser::ast::ExcludeSelectItem::Multiple(columns) => {
                    excluded.extend(columns.iter().map(|column| column.value.clone()));
                }
            }
        }
        if let Some(except) = &options.opt_except {
            excluded.push(except.first_element.value.clone());
            excluded.extend(
                except
                    .additional_elements
                    .iter()
                    .map(|column| column.value.clone()),
            );
        }
        if let Some(replace) = &options.opt_replace {
            for element in &replace.items {
                replacements.push((
                    element.column_name.value.clone(),
                    translate_statement_expr(&element.expr, now_utc)?,
                ));
            }
        }
        if let Some(rename) = &options.opt_rename {
            let pairs: Vec<&sqlparser::ast::IdentWithAlias> = match rename {
                sqlparser::ast::RenameSelectItem::Single(pair) => vec![pair],
                sqlparser::ast::RenameSelectItem::Multiple(pairs) => pairs.iter().collect(),
            };
            for pair in pairs {
                renames.push((pair.ident.value.clone(), pair.alias.value.clone()));
            }
        }
    }
    if excluded.is_empty() && replacements.is_empty() && renames.is_empty() {
        return Ok(lazy);
    }
    let schema = lazy.collect_schema().map_err(query_execution_error)?;
    let names: Vec<String> = schema
        .iter_names()
        .map(|name| name.to_string())
        .collect();
    for requested in excluded
        .iter()
        .chain(replacements.iter().map(|(name, _)| name))
        .chain(renames.iter().map(|(name, _)| name))
    {
        if !names.iter().any(|name| name.eq_ignore_ascii_case(requested)) {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "SELECT * option names unknown column '{requested}'"
            )));
        }
    }
    let mut selected = Vec::with_capacity(names.len());
    let mut targets = Vec::with_capacity(names.len());
    for name in &names {
        if excluded
            .iter()
            .any(|column| column.eq_ignore_ascii_case(name))
        {
            continue;
        }
        let target = renames
            .iter()
            .find(|(old, _)| old.eq_ignore_ascii_case(name))
            .map(|(_, new)| new.clone())
            .unwrap_or_else(|| name.clone());
        if targets
            .iter()
            .any(|existing: &String| existing.eq_ignore_ascii_case(&target))
        {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "SELECT * RENAME creates duplicate column '{target}'"
            )));
        }
        targets.push(target.clone());
        let expression = replacements
            .iter()
            .find(|(replaced, _)| replaced.eq_ignore_ascii_case(name))
            .map(|(_, expression)| expression.clone())
            .unwrap_or_else(|| col(name.as_str()));
        selected.push(if target.eq_ignore_ascii_case(name) && target == *name {
            expression
        } else {
            expression.alias(target)
        });
    }
    if selected.is_empty() {
        return Err(ExpressionError::UnsupportedOperation(
            "SELECT * EXCLUDE/EXCEPT removes every column".to_string(),
        ));
    }
    Ok(lazy.select(selected))
}

/// Table names of unaliased FROM relations, used to expand `table.*` when the
/// relation has no alias prefix in the schema.
fn unaliased_table_names(from: &[sqlparser::ast::TableWithJoins]) -> Vec<String> {
    from.iter()
        .filter_map(|item| match &item.relation {
            sqlparser::ast::TableFactor::Table { name, alias, .. } if alias.is_none() => {
                name.0.last().map(|part| part.value.clone())
            }
            _ => None,
        })
        .collect()
}

fn unsupported_clause(clause: &str, instead: Option<&str>) -> ExpressionError {
    let advice = instead.map_or_else(String::new, |text| format!("; {text}"));
    ExpressionError::UnsupportedOperation(format!("{clause} is not supported{advice}"))
}

/// Plan WITH-clause CTEs on top of `tables`.
///
/// Each CTE is cached so every reference shares one evaluation.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "SQL subquery walk bounded by MAX_SUBQUERY_DEPTH"
    )
)]
fn plan_ctes<'a>(
    query: &sqlparser::ast::Query,
    tables: &'a TableMap,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<std::borrow::Cow<'a, TableMap>> {
    let Some(with) = &query.with else {
        return Ok(std::borrow::Cow::Borrowed(tables));
    };

    let mut local_tables = tables.clone();
    for cte in &with.cte_tables {
        let cte_name = cte.alias.name.value.to_lowercase();
        let cte_lazy = if with.recursive && query_reads_table(&cte.query, &cte_name) {
            plan_recursive_cte(cte, &cte_name, &local_tables, depth, now_utc)?
        } else {
            let named = name_set_expr_items(&cte.query.body, &cte.alias.columns).map(|body| sqlparser::ast::Query {
                body: Box::new(body),
                ..(*cte.query).clone()
            });
            let planned = plan_query(named.as_ref().unwrap_or(&cte.query), &local_tables, depth.saturating_add(1), now_utc)?;
            rename_cte_columns(planned, &cte.alias)?
        };
        local_tables.insert(cte_name, cte_lazy.cache());
    }
    Ok(std::borrow::Cow::Owned(local_tables))
}

/// `WITH c(x, y) AS (...)` names the CTE's output columns by position.
fn rename_cte_columns(mut lazy: LazyFrame, alias: &sqlparser::ast::TableAlias) -> Result<LazyFrame> {
    if alias.columns.is_empty() {
        return Ok(lazy);
    }
    let schema = lazy.collect_schema().map_err(query_execution_error)?;
    if schema.len() != alias.columns.len() {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{} names {} columns but its relation has {}",
            alias.name,
            alias.columns.len(),
            schema.len()
        )));
    }
    let mut seen = std::collections::HashSet::new();
    for column in &alias.columns {
        if !seen.insert(column.value.to_ascii_lowercase()) {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "relation alias '{}' names column '{}' more than once",
                alias.name, column.value
            )));
        }
    }
    let renamed: Vec<Expr> = schema
        .iter_names()
        .zip(&alias.columns)
        .map(|(name, column)| col(name.as_str()).alias(column.value.as_str()))
        .collect();
    Ok(lazy.select(renamed))
}

/// Whether a query names `table` in any FROM (case-insensitive).
fn query_reads_table(query: &sqlparser::ast::Query, table: &str) -> bool {
    struct Reads<'t>(&'t str, bool);
    impl sqlparser::ast::Visitor for Reads<'_> {
        type Break = ();
        fn pre_visit_relation(&mut self, relation: &sqlparser::ast::ObjectName) -> std::ops::ControlFlow<()> {
            if relation.0.last().is_some_and(|part| part.value.eq_ignore_ascii_case(self.0)) {
                self.1 = true;
                return std::ops::ControlFlow::Break(());
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut reads = Reads(table, false);
    let _ = sqlparser::ast::Visit::visit(query, &mut reads);
    reads.1
}

/// Most rounds a recursive CTE may take before it is treated as unbounded.
const MAX_RECURSIVE_CTE_ROUNDS: usize = 1_000;
/// Most rows a recursive CTE may produce.
const MAX_RECURSIVE_CTE_ROWS: usize = 1_000_000;

/// `WITH RECURSIVE r AS (anchor UNION [ALL] step)`: evaluate the anchor, then run
/// the step against the rows the previous round added until a round adds none.
/// `UNION` (without ALL) drops rows already produced, which also ends cycles.
fn plan_recursive_cte(
    cte: &sqlparser::ast::Cte,
    name: &str,
    tables: &TableMap,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    let sqlparser::ast::SetExpr::SetOperation {
        op: sqlparser::ast::SetOperator::Union,
        left,
        right,
        set_quantifier,
    } = cte.query.body.as_ref()
    else {
        return Err(unsupported_clause(
            "a recursive CTE that is not `anchor UNION [ALL] recursive step`",
            None,
        ));
    };
    let distinct = !matches!(set_quantifier, sqlparser::ast::SetQuantifier::All);
    let collect = |lazy: LazyFrame| {
        lazy.collect_in_memory()
            .map_err(|error| ExpressionError::EvaluationError(format!("recursive CTE {name} failed: {error}")))
    };
    // Name the anchor's and step's items after the CTE columns, so `SELECT 1, 1` has two names.
    let named_left = name_set_expr_items(left, &cte.alias.columns);
    let named_right = name_set_expr_items(right, &cte.alias.columns);
    let (left, right) = (named_left.as_ref().unwrap_or(left), named_right.as_ref().unwrap_or(right));
    let mut all = collect(rename_cte_columns(plan_set_expr(left, tables, depth.saturating_add(1), now_utc)?, &cte.alias)?)?;
    if distinct {
        all = all.unique_stable(None, UniqueKeepStrategy::First, None).map_err(query_execution_error)?;
    }
    let schema = all.schema().clone();
    let mut work = all.clone();
    for _ in 0..MAX_RECURSIVE_CTE_ROUNDS {
        if work.height() == 0 {
            return Ok(all.lazy());
        }
        let mut round_tables = tables.clone();
        round_tables.insert(name.to_string(), work.lazy());
        let mut step = plan_set_expr(right, &round_tables, depth.saturating_add(1), now_utc)?;
        let step_schema = step.collect_schema().map_err(query_execution_error)?;
        if step_schema.len() != schema.len() {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "recursive CTE {name}: the recursive step returns {} columns but the anchor returns {}",
                step_schema.len(),
                schema.len()
            )));
        }
        // The anchor fixes the column names and types, as in SQL.
        let aligned: Vec<Expr> = step_schema
            .iter_names()
            .zip(schema.iter())
            .map(|(step_name, (name, dtype))| col(step_name.as_str()).cast(dtype.clone()).alias(name.as_str()))
            .collect();
        let mut fresh = collect(step.select(aligned))?;
        if distinct {
            fresh = fresh.unique_stable(None, UniqueKeepStrategy::First, None).map_err(query_execution_error)?;
            let columns: Vec<Expr> = schema.iter_names().map(|name| col(name.as_str())).collect();
            let mut args = JoinArgs::new(JoinType::Anti);
            args.nulls_equal = true;
            args.maintain_order = MaintainOrderJoin::Left;
            fresh = collect(fresh.lazy().join(all.clone().lazy(), columns.clone(), columns, args))?;
        }
        all.vstack_mut(&fresh).map_err(query_execution_error)?;
        if all.height() > MAX_RECURSIVE_CTE_ROWS {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "recursive CTE {name} produced more than {MAX_RECURSIVE_CTE_ROWS} rows"
            )));
        }
        work = fresh;
    }
    Err(ExpressionError::UnsupportedOperation(format!(
        "recursive CTE {name} did not finish within {MAX_RECURSIVE_CTE_ROUNDS} rounds"
    )))
}

/// Hidden columns `plan_with_ties` adds and removes.
const TIE_RANK_COLUMN: &str = "__seaglass_tie_rank";
const TIE_ROW_COLUMN: &str = "__seaglass_tie_row";

/// `FETCH FIRST n ROWS WITH TIES` / `TOP n WITH TIES`: the first `n` rows in
/// ORDER BY order (after OFFSET) plus every later row tied with the last of
/// them. The SELECT also projects `RANK()` and `ROW_NUMBER()` over its ORDER BY,
/// evaluated before projection like any window, and the rows whose position is
/// past OFFSET and whose rank is at most the last kept row's rank remain.
fn plan_with_ties(
    query: &sqlparser::ast::Query,
    tables: &TableMap,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Option<LazyFrame>> {
    let sqlparser::ast::SetExpr::Select(select) = query.body.as_ref() else {
        if query.fetch.as_ref().is_some_and(|fetch| fetch.with_ties) {
            return Err(unsupported_clause("FETCH WITH TIES on a set operation", Some("wrap it in a subquery")));
        }
        return Ok(None);
    };
    let quantity = match (&query.fetch, &select.top) {
        (Some(fetch), _) if fetch.with_ties => {
            if fetch.percent {
                return Err(unsupported_clause("FETCH PERCENT WITH TIES", None));
            }
            fetch.quantity.as_ref().map(eval_literal_u32).transpose()?.unwrap_or(1)
        }
        (_, Some(top)) if top.with_ties => {
            if top.percent {
                return Err(unsupported_clause("TOP PERCENT WITH TIES", None));
            }
            let quantity = top
                .quantity
                .as_ref()
                .ok_or_else(|| unsupported_clause("TOP without a row count", Some("use TOP n")))?;
            eval_literal_u32(quantity)?
        }
        _ => return Ok(None),
    };
    if query.order_by.is_empty() {
        return Err(unsupported_clause("WITH TIES without ORDER BY", Some("add an ORDER BY")));
    }
    if query_has_group_by(&select.group_by)
        || projection_has_aggregates(&select.projection)
        || select.distinct.is_some()
    {
        return Err(unsupported_clause(
            "WITH TIES with GROUP BY, aggregates, or DISTINCT",
            Some("apply WITH TIES to an outer query over a subquery"),
        ));
    }
    let skip = query.offset.as_ref().map(|o| eval_optional_limit(&o.value)).transpose()?.flatten().unwrap_or(0);
    // The window sees FROM columns, so ORDER BY aliases and positions become the
    // projected expressions they name.
    let mut keys = Vec::with_capacity(query.order_by.len());
    for order in &query.order_by {
        let mut order = order.clone();
        if let Some(index) = projection_ordinal_index(&order.expr, select.projection.len(), "ORDER BY")? {
            match select.projection.get(index) {
                Some(sqlparser::ast::SelectItem::UnnamedExpr(expr) | sqlparser::ast::SelectItem::ExprWithAlias { expr, .. }) => {
                    order.expr = expr.clone();
                }
                _ => return Err(unsupported_clause("WITH TIES ordered by a wildcard position", Some("name the column"))),
            }
        } else if let sqlparser::ast::Expr::Identifier(name) = &order.expr {
            if let Some(expr) = select.projection.iter().find_map(|item| match item {
                sqlparser::ast::SelectItem::ExprWithAlias { expr, alias }
                    if alias.value.eq_ignore_ascii_case(&name.value) =>
                {
                    Some(expr.clone())
                }
                _ => None,
            }) {
                order.expr = expr;
            }
        }
        // The query's own ORDER BY puts NULLs last in both directions; window
        // ordering follows PostgreSQL (NULLs first when descending), so spell
        // the query's placement out for the rank to match the row order.
        order.nulls_first = Some(order.nulls_first.unwrap_or(false));
        keys.push(order.to_string());
    }
    let window = |function: &str, alias: &str| -> Result<sqlparser::ast::SelectItem> {
        let sql = format!("{function}() OVER (ORDER BY {})", keys.join(", "));
        let expr = sqlparser::parser::Parser::new(&sqlparser::dialect::GenericDialect {})
            .try_with_sql(&sql)
            .and_then(|mut parser| parser.parse_expr())
            .map_err(|error| ExpressionError::SyntaxError(format!("WITH TIES ordering: {error}")))?;
        Ok(sqlparser::ast::SelectItem::ExprWithAlias { expr, alias: sqlparser::ast::Ident::new(alias) })
    };
    let mut inner_select = select.as_ref().clone();
    inner_select.top = None;
    inner_select.projection.push(window("RANK", TIE_RANK_COLUMN)?);
    inner_select.projection.push(window("ROW_NUMBER", TIE_ROW_COLUMN)?);
    let mut inner = query.clone();
    *inner.body = sqlparser::ast::SetExpr::Select(Box::new(inner_select));
    inner.order_by = Vec::new();
    inner.fetch = None;
    inner.offset = None;
    inner.limit = None;
    let rank = col(TIE_RANK_COLUMN);
    let row = col(TIE_ROW_COLUMN);
    let last_kept = i64::from(skip).saturating_add(i64::from(quantity));
    let threshold = rank.clone().filter(row.clone().lt_eq(lit(last_kept))).max();
    Ok(Some(
        plan_query(&inner, tables, depth, now_utc)?
            .sort([TIE_ROW_COLUMN], SortMultipleOptions::default())
            .filter(row.gt(lit(i64::from(skip))).and(rank.lt_eq(threshold)))
            .drop(cols([TIE_RANK_COLUMN, TIE_ROW_COLUMN])),
    ))
}

/// Apply LIMIT / OFFSET inside the plan; after ORDER BY, Polars then sorts
/// with a row limit instead of sorting and gathering every row.
fn apply_limit_offset(lazy: LazyFrame, query: &sqlparser::ast::Query) -> Result<LazyFrame> {
    if let Some(fetch) = &query.fetch {
        let skip_rows = query
            .offset
            .as_ref()
            .map(|o| eval_optional_limit(&o.value))
            .transpose()?
            .flatten()
            .unwrap_or(0);
        if fetch.percent {
            let percent = fetch.quantity.as_ref().map(eval_literal_percent).transpose()?.unwrap_or(100.0);
            return Ok(keep_percent_of_rows(lazy, percent, skip_rows));
        }
        let take_rows = fetch
            .quantity
            .as_ref()
            .map(eval_literal_u32)
            .transpose()?
            .unwrap_or(1);
        return Ok(lazy.slice(i64::from(skip_rows), take_rows));
    }
    if let Some(limit_expr) = &query.limit {
        if query.limit_by.is_empty() {
            let take_rows = eval_optional_limit(limit_expr)?;
            let skip_rows = query
                .offset
                .as_ref()
                .map(|o| eval_optional_limit(&o.value))
                .transpose()?
                .flatten()
                .unwrap_or(0);
            return Ok(lazy.slice(
                i64::from(skip_rows),
                take_rows.unwrap_or(u32::MAX),
            ));
        }
    }
    if let Some(offset_clause) = &query.offset {
        let skip_rows = eval_optional_limit(&offset_clause.value)?.unwrap_or(0);
        return Ok(lazy.slice(i64::from(skip_rows), u32::MAX));
    }
    Ok(lazy)
}

fn query_execution_error(error: PolarsError) -> ExpressionError {
    ExpressionError::EvaluationError(format!("query execution failed: {}", polars_error_text(&error)))
}

/// Apply `LATERAL VIEW explode(column) alias AS column` and
/// `LATERAL VIEW posexplode(column) alias AS pos, value` clauses.
///
/// Only one list column is supported. `OUTER` keeps a null row for null or
/// empty lists; the default drops them.
fn apply_lateral_views(
    mut lazy: LazyFrame,
    views: &[sqlparser::ast::LateralView],
) -> Result<LazyFrame> {
    for view in views {
        let (function, source) = lateral_view_source(&view.lateral_view)?;
        let aliases = view
            .lateral_col_alias
            .iter()
            .map(|alias| alias.value.clone())
            .collect::<Vec<_>>();
        let options = if view.outer {
            ExplodeOptions {
                empty_as_null: true,
                keep_nulls: true,
            }
        } else {
            ExplodeOptions {
                empty_as_null: false,
                keep_nulls: false,
            }
        };
        if function.eq_ignore_ascii_case("posexplode") {
            let [position_alias, value_alias] = aliases.as_slice() else {
                return Err(ExpressionError::UnsupportedOperation(
                    "LATERAL VIEW posexplode takes position and value aliases".to_string(),
                ));
            };
            let position_column = format!("__seaglass_lateral_position_{source}");
            let positions = col(source.as_str())
                .list()
                .eval(polars_lazy::dsl::int_range(
                    lit(0_i64),
                    polars_lazy::dsl::len(),
                    1,
                    DataType::Int64,
                ))
                .alias(position_column.as_str());
            lazy = lazy.with_columns([positions]);
            lazy = lazy.explode(
                cols([source.as_str(), position_column.as_str()]),
                options,
            );
            lazy = rename_lateral_column(lazy, &source, value_alias);
            lazy = rename_lateral_column(lazy, &position_column, position_alias);
        } else {
            let alias = match aliases.as_slice() {
                [] => None,
                [alias] => Some(alias.clone()),
                _ => {
                    return Err(ExpressionError::UnsupportedOperation(
                        "LATERAL VIEW explode supports one output column".to_string(),
                    ));
                }
            };
            lazy = lazy.explode(cols([source.as_str()]), options);
            if let Some(alias) = alias {
                lazy = rename_lateral_column(lazy, &source, &alias);
            }
        }
    }
    Ok(lazy)
}

fn rename_lateral_column(lazy: LazyFrame, source: &str, alias: &str) -> LazyFrame {
    if source == alias {
        lazy
    } else {
        lazy.rename([source], [alias], true)
    }
}

fn lateral_view_source(expr: &sqlparser::ast::Expr) -> Result<(String, String)> {
    let sqlparser::ast::Expr::Function(function) = expr else {
        return Err(ExpressionError::UnsupportedOperation(
            "LATERAL VIEW supports explode(column) or posexplode(column)".to_string(),
        ));
    };
    let function_name = function.name.to_string();
    if !function_name.eq_ignore_ascii_case("explode")
        && !function_name.eq_ignore_ascii_case("posexplode")
    {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "LATERAL VIEW only supports explode or posexplode, not {function_name}"
        )));
    }
    if function.args.len() != 1 {
        return Err(ExpressionError::UnsupportedOperation(
            "LATERAL VIEW takes one column".to_string(),
        ));
    }
    let source = match &function.args[0] {
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            sqlparser::ast::Expr::Identifier(ident),
        )) => ident.value.clone(),
        sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(
            sqlparser::ast::Expr::CompoundIdentifier(parts),
        )) if !parts.is_empty() => parts
            .last()
            .map_or_else(String::new, |ident| ident.value.clone()),
        _ => {
            return Err(ExpressionError::UnsupportedOperation(
                "LATERAL VIEW takes a column".to_string(),
            ));
        }
    };
    Ok((function_name, source))
}

/// Plan a SELECT statement body.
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
/// A bare identifier that names a SELECT alias (case-insensitively), when no FROM column
/// has that exact name, is replaced by the aliased expression. Used where an expression is
/// evaluated against the source relation rather than the projected output (DISTINCT ON).
fn resolve_output_alias_expression(
    expr: &sqlparser::ast::Expr,
    projection: &[sqlparser::ast::SelectItem],
    from_columns: &[String],
) -> sqlparser::ast::Expr {
    let sqlparser::ast::Expr::Identifier(ident) = expr else {
        return expr.clone();
    };
    if from_columns.iter().any(|name| name == &ident.value) {
        return expr.clone();
    }
    projection
        .iter()
        .find_map(|item| match item {
            sqlparser::ast::SelectItem::ExprWithAlias { expr: aliased, alias }
                if alias.value.eq_ignore_ascii_case(&ident.value) =>
            {
                Some(aliased.clone())
            }
            _ => None,
        })
        .unwrap_or_else(|| expr.clone())
}

/// Refuse a SELECT whose items publish the same output name. Polars reports this only
/// when the finished projection runs, as a raw `duplicate output name` error; naming
/// the column here says which item to alias. Wildcards are left to the expanded
/// projection, where a join can coalesce same-named keys.
fn reject_duplicate_output_names(projection: &[sqlparser::ast::SelectItem]) -> Result<()> {
    use sqlparser::ast::{Expr, SelectItem};
    if projection
        .iter()
        .any(|item| matches!(item, SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(_, _)))
    {
        return Ok(());
    }
    let mut seen: Vec<String> = Vec::with_capacity(projection.len());
    for item in projection {
        let name = match item {
            SelectItem::ExprWithAlias { alias, .. } => alias.value.clone(),
            SelectItem::UnnamedExpr(Expr::Identifier(ident)) => ident.value.clone(),
            // A compound item that survived the bare-name rewrite collided there, so its
            // published name keeps the qualifier (`a.id`, `b.id`).
            SelectItem::UnnamedExpr(Expr::CompoundIdentifier(parts)) => {
                parts.iter().map(|part| part.value.as_str()).collect::<Vec<_>>().join(".")
            }
            SelectItem::UnnamedExpr(other) => other.to_string(),
            _ => continue,
        };
        if seen.iter().any(|existing| existing == &name) {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "duplicate SELECT output column '{name}'; give each item a distinct alias"
            )));
        }
        seen.push(name);
    }
    Ok(())
}

fn plan_select(
    select: &sqlparser::ast::Select,
    tables: &TableMap,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
    order_by: &[sqlparser::ast::OrderByExpr],
) -> Result<LazyFrame> {
    debug_assert!(
        !select.projection.is_empty(),
        "SELECT projection should not be empty"
    );
    debug_assert!(
        select.projection.len() <= MAX_SELECT_PROJECTION_ITEMS,
        "projection should not have excessive items"
    );

    reject_unsupported_select_clauses(select)?;
    // `x > ANY (SELECT ...)` arrives as a marker call; expand it into plain SQL first.
    let mut quantified = select.clone();
    let mut expanded_any = false;
    for item in &mut quantified.projection {
        if let sqlparser::ast::SelectItem::UnnamedExpr(expr) | sqlparser::ast::SelectItem::ExprWithAlias { expr, .. } = item {
            expanded_any |= crate::quantified::expand_quantified(expr)?;
        }
    }
    for clause in [&mut quantified.selection, &mut quantified.having].into_iter().flatten() {
        expanded_any |= crate::quantified::expand_quantified(clause)?;
    }
    // `(a, b) IN (SELECT x, y ...)` in WHERE: the same rows as a correlated EXISTS.
    if let Some(selection) = quantified.selection.as_mut() {
        // Bare outer columns are qualified by the single FROM table, so the derived
        // subquery's own columns cannot capture them.
        let outer = match quantified.from.as_slice() {
            [sqlparser::ast::TableWithJoins { relation: sqlparser::ast::TableFactor::Table { name, alias, .. }, joins }] if joins.is_empty() => {
                Some(alias.as_ref().map_or_else(|| name.0.last().map(|part| part.value.clone()).unwrap_or_default(), |alias| alias.name.value.clone()))
            }
            _ => None,
        };
        expanded_any |= rewrite_row_in_subqueries(selection, outer.as_deref());
    }
    let select = if expanded_any { &quantified } else { select };
    let inlined_windows = inline_named_windows(select, order_by)?;
    let (select, order_by) = match &inlined_windows {
        Some((select, order_by)) => (select, order_by.as_slice()),
        None => (select, order_by),
    };
    // `FROM t, LATERAL (SELECT SUM(n) AS total FROM u WHERE u.k = t.k) l`: one row per
    // outer row, so each column is a correlated scalar subquery.
    if let Some((inlined, inlined_order_by)) = inline_aggregate_laterals(select, order_by) {
        return plan_select(&inlined, tables, depth, now_utc, &inlined_order_by);
    }
    // `ORDER BY (SELECT ... WHERE inner.k = outer.k)`: sort by a hidden select item.
    if let Some((with_hidden, hidden_order_by, hidden)) = hide_subquery_order_terms(select, order_by) {
        let lazy = plan_select(&with_hidden, tables, depth, now_utc, &hidden_order_by)?;
        return Ok(lazy.drop(cols(hidden)));
    }
    // `SUM(SUM(n)) OVER ()` with GROUP BY: aggregate in a derived table, then window.
    if let Some((outer, outer_order_by)) = split_grouped_windows(select, order_by) {
        return plan_select(&outer, tables, depth, now_utc, &outer_order_by);
    }
    // Qualify bare outer references first, so the implicit table aliases below cover them.
    let qualified = qualify_outer_references(select, tables);
    let select = qualified.as_ref().unwrap_or(select);
    let implicit_aliases = alias_tables_named_as_qualifiers(select);
    let select = implicit_aliases.as_ref().unwrap_or(select);
    let decorrelated = extract_correlated_exists(select);
    let (select, exists_joins) = match &decorrelated {
        Some((select, joins)) => (select, joins.as_slice()),
        None => (select, &[][..]),
    };
    let substituted = substitute_subquery_values(select, order_by, tables, depth, now_utc)?;
    let (select, order_by) = match &substituted {
        Some((select, order_by)) => (select, order_by.as_slice()),
        None => (select, order_by),
    };
    if select.from.is_empty()
        && select.projection.iter().any(|item| {
            matches!(
                item,
                sqlparser::ast::SelectItem::Wildcard(_)
                    | sqlparser::ast::SelectItem::QualifiedWildcard(_, _)
            )
        })
    {
        return Err(ExpressionError::UnsupportedOperation(
            "SELECT * requires a FROM clause".to_string(),
        ));
    }

    // FROM clause — resolve base table(s)
    let mut lazy = resolve_from(&select.from, tables, depth, now_utc)?;
    lazy = apply_lateral_views(lazy, &select.lateral_views)?;
    lazy = apply_exists_joins(lazy, exists_joins, true, tables, depth, now_utc)?;
    let merged_keys = merge_using_key_references(&mut lazy, select, order_by)?;
    let (select, order_by) = match &merged_keys {
        Some((select, order_by)) => (select, order_by.as_slice()),
        None => (select, order_by),
    };
    let resolved = resolve_bare_columns(&mut lazy, select, order_by)?;
    let (select, order_by) = match &resolved {
        Some((select, order_by)) => (select, order_by.as_slice()),
        None => (select, order_by),
    };
    let grouped_by_alias = substitute_group_by_aliases(&mut lazy, select)?;
    let select = grouped_by_alias.as_ref().unwrap_or(select);

    // WHERE clause
    if let Some(selection) = &select.selection {
        let translated = translate_statement_expr(selection, now_utc)?;
        let filter_expr = super::translator::condition_expression(selection, translated);
        lazy = lazy.filter(filter_expr);
        if matches!(constant_filter_truth(selection), Some(ConstantTruth::False | ConstantTruth::Null)) {
            // A false constant predicate over a literal `VALUES` frame was optimized away
            // by the lazy filter, leaving every row in place.
            lazy = lazy.limit(0);
        }
    }
    lazy = apply_exists_joins(lazy, exists_joins, false, tables, depth, now_utc)?;

    // `SELECT t.col` outputs `col`, as in PostgreSQL and DuckDB.
    let bare_named = name_qualified_columns_bare(select);
    let select = bare_named.as_ref().unwrap_or(select);
    // After bare naming, `t.a` / `u.a` keep a qualifier on one side, so only genuine
    // duplicate labels remain (`AS v` twice, or the same expression text twice).
    reject_duplicate_output_names(&select.projection)?;

    // GROUP BY + SELECT (aggregation path) or plain SELECT
    let has_group_by = query_has_group_by(&select.group_by);
    let has_aggregates = projection_has_aggregates(&select.projection);

    // Alias names match case-insensitively in QUALIFY too (`QUALIFY R = 1` for `AS r`).
    let qualify_expression = select
        .qualify
        .as_ref()
        .map(|qualify| canonicalize_alias_case(qualify, &select.projection));
    let mut qualify_applied = false;
    if has_group_by || has_aggregates {
        if matches!(select.distinct, Some(sqlparser::ast::Distinct::On(_))) {
            return Err(unsupported_clause(
                "DISTINCT ON with GROUP BY or aggregates",
                Some("apply DISTINCT ON to a non-aggregate SELECT"),
            ));
        }
        // An unselected GROUP BY key in ORDER BY (`SELECT SUM(n) ... GROUP BY g ORDER BY g`)
        // becomes a hidden per-group ANY_VALUE marker, like an unselected aggregate.
        let keyed_order_by: Vec<sqlparser::ast::OrderByExpr> = order_by
            .iter()
            .map(|order| sqlparser::ast::OrderByExpr {
                expr: having_with_grouping_keys(&order.expr, &select.group_by, &select.projection)
                    .unwrap_or_else(|| order.expr.clone()),
                asc: order.asc,
                nulls_first: order.nulls_first,
            })
            .collect();
        let order_by = keyed_order_by.as_slice();
        let hidden_sort_aggs = extract_hidden_sort_aggregates(order_by, now_utc)?;
        let having = select
            .having
            .as_ref()
            .map(|expr| {
                // `HAVING C > 1` names the alias `c`; match it the way ORDER BY/GROUP BY
                // do (case-insensitively) before the predicate runs on projected rows.
                let canonical = canonicalize_alias_case(expr, &select.projection);
                let with_keys = having_with_grouping_keys(&canonical, &select.group_by, &select.projection);
                plan_having(with_keys.as_ref().unwrap_or(&canonical), now_utc)
            })
            .transpose()?;
        let having_markers = having
            .as_ref()
            .map_or(&[][..], |plan| plan.markers.as_slice());
        let hidden_pairs = hidden_sort_aggs
            .iter()
            .filter_map(Clone::clone)
            .chain(having_markers.iter().cloned())
            .collect::<Vec<(String, Expr)>>();
        if hidden_pairs.len() > MAX_HIDDEN_AGGREGATES {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "HAVING and ORDER BY use more than {MAX_HIDDEN_AGGREGATES} aggregates outside the SELECT list"
            )));
        }
        lazy = apply_group_by_and_select(
            lazy,
            &select.projection,
            &select.group_by,
            now_utc,
            &hidden_pairs,
        )?;

        // HAVING keeps the groups whose own aggregates satisfy the predicate.
        if let Some(having) = &having {
            lazy = apply_having(lazy, having, now_utc)?;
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
        // QUALIFY runs after WHERE and before DISTINCT and the projection, so it may read
        // columns the SELECT list drops (`SELECT s ... QUALIFY ROW_NUMBER() OVER
        // (PARTITION BY id ...) = 1`). One that names a SELECT alias still runs on the
        // projected rows below.
        if let Some(qualify) = qualify_expression
            .as_ref()
            .filter(|qualify| !names_select_alias(qualify, &select.projection))
        {
            lazy = lazy.filter(super::translator::condition_expression(
                qualify,
                translate_statement_expr(qualify, now_utc)?,
            ));
            qualify_applied = true;
        }
        // Plain SELECT without aggregation. Standard SQL evaluates ORDER BY
        // over the FROM relation extended with SELECT aliases, so sort
        // before the final projection; projected output shape is unchanged.
        if matches!(select.distinct, Some(sqlparser::ast::Distinct::Distinct)) {
            reject_unselected_distinct_order_columns(&select.projection, order_by)?;
        }
        if !order_by.is_empty() {
            lazy = apply_plain_order_by(lazy, order_by, &select.projection, now_utc)?;
        }
        if let Some(sqlparser::ast::Distinct::On(expressions)) = &select.distinct {
            if expressions.is_empty() {
                return Err(ExpressionError::UnsupportedOperation(
                    "DISTINCT ON requires at least one expression".to_string(),
                ));
            }
            // `DISTINCT ON (X)` names the alias `x`; a FROM column keeps its exact name.
            let from_columns: Vec<String> = lazy
                .collect_schema()
                .map_err(query_execution_error)?
                .iter_names()
                .map(|name| name.as_str().to_string())
                .collect();
            let subset = expressions
                .iter()
                .map(|expr| {
                    let resolved = resolve_output_alias_expression(expr, &select.projection, &from_columns);
                    translate_statement_expr(&resolved, now_utc)
                })
                .collect::<Result<Vec<_>>>()?;
            lazy = lazy.unique_stable_generic(Some(subset), UniqueKeepStrategy::First);
        }
        let expanded = expand_columns_selectors(&mut lazy, &select.projection)?;
        let (projection, unnested) = split_select_unnest(expanded.as_deref().unwrap_or(&select.projection))?;
        if unnested.is_some() && select.distinct.is_some() {
            return Err(ExpressionError::UnsupportedOperation(
                "UNNEST cannot be combined with DISTINCT; apply DISTINCT in an outer query".to_string(),
            ));
        }
        lazy = apply_wildcard_projection(lazy, &projection, now_utc)?;
        lazy = apply_select(lazy, &projection, now_utc, &unaliased_table_names(&select.from))?;
        if let Some(column) = unnested {
            // As in PostgreSQL, a NULL or empty list contributes no rows.
            let options = ExplodeOptions { empty_as_null: false, keep_nulls: false };
            lazy = lazy.explode(cols([column.as_str()]), options);
        }
    }

    // Otherwise QUALIFY filters the projected rows, where window aliases are columns.
    if let Some(qualify) = qualify_expression.as_ref().filter(|_| !qualify_applied) {
        let filter = super::translator::condition_expression(qualify, translate_statement_expr(qualify, now_utc)?);
        lazy = lazy.filter(filter);
    }

    // DISTINCT
    if let Some(sqlparser::ast::Distinct::Distinct) = &select.distinct {
        lazy = lazy.unique_stable(None, UniqueKeepStrategy::First);
    }

    if let Some(top) = &select.top {
        lazy = apply_top(lazy, top)?;
    }

    // Resolve the plan now so plan-time failures keep this SELECT's error
    // mapping; rows are collected once for the whole statement.
    let schema = lazy
        .collect_schema()
        .map_err(|error| select_execution_error(select, error))?;
    Ok(strip_wildcard_qualifiers(lazy, &schema, select))
}

/// Apply a plain integer `TOP n`. `PERCENT` and `WITH TIES` need row/window
/// semantics the planner does not implement, so they remain refused.
fn apply_top(lazy: LazyFrame, top: &sqlparser::ast::Top) -> Result<LazyFrame> {
    let quantity = top
        .quantity
        .as_ref()
        .ok_or_else(|| unsupported_clause("TOP without a row count", Some("use TOP n")))?;
    if top.percent {
        return Ok(keep_percent_of_rows(lazy, eval_literal_percent(quantity)?, 0));
    }
    Ok(lazy.limit(eval_literal_u32(quantity)?))
}

/// `TOP p PERCENT` / `FETCH FIRST p PERCENT ROWS ONLY`: after skipping `skip`
/// rows, keep `ceil(p% of all rows)`, as SQL Server and Oracle do.
fn keep_percent_of_rows(lazy: LazyFrame, percent: f64, skip: u32) -> LazyFrame {
    let rows = len().cast(DataType::Float64);
    let keep = (rows * lit(percent / 100.0)).ceil().cast(DataType::Int64);
    let position = polars_lazy::dsl::int_range(lit(0_i64), len(), 1, DataType::Int64);
    let skip = lit(i64::from(skip));
    lazy.filter(position.clone().gt_eq(skip.clone()).and(position.lt(skip + keep)))
}

/// A literal percentage from 0 through 100 (fractions allowed).
fn eval_literal_percent(expr: &sqlparser::ast::Expr) -> Result<f64> {
    let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) = expr else {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "PERCENT must be a literal number, got: {expr}"
        )));
    };
    text.parse::<f64>()
        .ok()
        .filter(|percent| (0.0..=100.0).contains(percent))
        .ok_or_else(|| {
            ExpressionError::InvalidNumber(format!("PERCENT must be from 0 through 100, got: {text}"))
        })
}

/// Resolve FROM clause into a LazyFrame.
///
/// Handles single tables, multiple tables (implicit cross join), and explicit JOINs.
fn resolve_from(
    from: &[sqlparser::ast::TableWithJoins],
    tables: &TableMap,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    if from.is_empty() {
        // SQL scalar SELECT needs one synthetic row; apply_select drops the
        // hidden column when it projects only scalar expressions.
        return polars::prelude::DataFrame::new(
            1,
            vec![polars::prelude::Series::new(
                "__seaglass_scalar_row".into(),
                [1_i8],
            )
            .into_column()],
        )
        .map(|frame| frame.lazy())
        .map_err(|error| {
            ExpressionError::EvaluationError(format!("scalar SELECT failed: {error}"))
        });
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
    tables: &TableMap,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    match factor {
        sqlparser::ast::TableFactor::Table { name, alias, args: Some(args), .. } => {
            let series = plan_table_function(&name.to_string(), args)?;
            alias_relation(series, alias.as_ref())
        }
        sqlparser::ast::TableFactor::Table { name, alias, .. } => {
            let table_name = name
                .0
                .iter()
                .map(|p| p.value.as_str())
                .collect::<Vec<_>>()
                .join(".");
            let table_name_lower = table_name.to_lowercase();

            let table = tables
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

            alias_relation(table.clone(), alias.as_ref())
        }
        // `(t1 CROSS JOIN t2) [AS t]`: plan the parenthesized join, then alias it.
        sqlparser::ast::TableFactor::NestedJoin { table_with_joins, alias } => {
            let mut lazy = resolve_table_factor(&table_with_joins.relation, tables, depth.saturating_add(1), now_utc)?;
            for join in &table_with_joins.joins {
                lazy = apply_join(lazy, join, tables, depth.saturating_add(1), now_utc)?;
            }
            alias_relation(lazy, alias.as_ref())
        }
        sqlparser::ast::TableFactor::Derived {
            subquery, alias, ..
        } => {
            let result = plan_query(subquery, tables, depth.saturating_add(1), now_utc)?;
            alias_relation(result, alias.as_ref())
        }
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "unsupported table factor: {factor}"
        ))),
    }
}

/// Prefix every column with `alias.` so qualified references like "t.col" work.
fn alias_relation(
    mut lazy: LazyFrame,
    alias: Option<&sqlparser::ast::TableAlias>,
) -> Result<LazyFrame> {
    let Some(alias) = alias else {
        return Ok(lazy);
    };
    // `AS x(a, b)` names the relation's columns by position.
    lazy = rename_cte_columns(lazy, alias)?;

    let alias_name = &alias.name.value;
    let schema = lazy.collect_schema().map_err(query_execution_error)?;
    let renames: Vec<Expr> = schema
        .iter_names()
        .map(|name| col(name.as_str()).alias(format!("{alias_name}.{name}")))
        .collect();
    if renames.is_empty() {
        return Ok(lazy);
    }
    Ok(lazy.select(renames))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConstantTruth {
    True,
    False,
    Null,
}

/// Evaluate column-free predicates with the shared typed scalar evaluator.
fn constant_filter_truth(expr: &sqlparser::ast::Expr) -> Option<ConstantTruth> {
    use crate::adapters::{validation_adapter::ValidationEvaluator, AdapterValue};
    let mut reads_columns = false;
    let _ = sqlparser::ast::visit_expressions(expr, |inner| {
        if matches!(inner, sqlparser::ast::Expr::Identifier(_) | sqlparser::ast::Expr::CompoundIdentifier(_)) {
            reads_columns = true;
            return std::ops::ControlFlow::Break(());
        }
        std::ops::ControlFlow::Continue(())
    });
    if reads_columns || expr_contains_aggregate(expr) {
        return None;
    }
    let value = ValidationEvaluator::evaluate(expr, &std::collections::HashMap::new()).ok()?;
    let truth = match value {
        AdapterValue::Null => return Some(ConstantTruth::Null),
        AdapterValue::Boolean(value) => value,
        AdapterValue::Integer(value) => value != 0,
        AdapterValue::Unsigned(value) => value != 0,
        AdapterValue::Unsigned128(value) => value != 0,
        AdapterValue::Float(value) => value != 0.0,
        _ => return None,
    };
    Some(if truth { ConstantTruth::True } else { ConstantTruth::False })
}

/// `VALUES (1, 'a'), (2, 'b')` as a table with columns `column1`, `column2`, ...: each row
/// is a one-row projection of its expressions, and the rows share a common column type.
fn plan_values(values: &sqlparser::ast::Values, now_utc: Option<&DateTimeUtc>) -> Result<LazyFrame> {
    let width = values.rows.first().map_or(0, Vec::len);
    if width == 0 {
        return Err(ExpressionError::UnsupportedOperation("VALUES needs at least one row with a value".to_string()));
    }
    let mut rows = Vec::with_capacity(values.rows.len());
    for row in &values.rows {
        if row.len() != width {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "every VALUES row needs {width} values; one has {}",
                row.len()
            )));
        }
        let mut columns = Vec::with_capacity(width);
        for (index, value) in row.iter().enumerate() {
            columns.push(translate_statement_expr(value, now_utc)?.alias(format!("column{}", index + 1)));
        }
        // One row to project over; the placeholder column is dropped by the select.
        let seed = DataFrame::new(1, vec![Column::new("__values_row".into(), [0_i32])])
            .map_err(|error| ExpressionError::EvaluationError(format!("VALUES failed: {error}")))?;
        rows.push(seed.lazy().select(columns));
    }
    let union = UnionArgs { to_supertypes: true, ..UnionArgs::default() };
    concat(rows, union).map_err(|error| ExpressionError::EvaluationError(format!("VALUES failed: {error}")))
}

/// Rows a table function may produce; a larger series is refused rather than allocated.
const MAX_GENERATED_SERIES_ROWS: i128 = 10_000_000;

/// `generate_series(start, stop[, step])` in `FROM`: one integer column named
/// `generate_series` running from `start` through `stop` (inclusive) by `step`.
fn plan_table_function(name: &str, args: &[sqlparser::ast::FunctionArg]) -> Result<LazyFrame> {
    if !name.eq_ignore_ascii_case("generate_series") {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "unsupported table function: {name} (generate_series is supported)"
        )));
    }
    let bounds = args.iter().map(literal_series_bound).collect::<Result<Vec<i64>>>()?;
    let (start, stop, step) = match bounds.as_slice() {
        [start, stop] => (*start, *stop, 1),
        [start, stop, step] => (*start, *stop, *step),
        _ => {
            return Err(ExpressionError::UnsupportedOperation(
                "generate_series takes start, stop, and an optional step".to_string(),
            ));
        }
    };
    if step == 0 {
        return Err(ExpressionError::UnsupportedOperation("generate_series step cannot be zero".to_string()));
    }
    // Rows from start to stop by step; a step pointing away from stop gives none.
    let span = i128::from(stop) - i128::from(start);
    let rows = if span.signum() * i128::from(step).signum() < 0 { 0 } else { span / i128::from(step) + 1 };
    if rows > MAX_GENERATED_SERIES_ROWS {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "generate_series would produce {rows} rows; at most {MAX_GENERATED_SERIES_ROWS} are allowed"
        )));
    }
    let values: Vec<i64> = (0..rows)
        .filter_map(|index| i64::try_from(i128::from(start) + index * i128::from(step)).ok())
        .collect();
    let frame = DataFrame::new(values.len(), vec![Column::new("generate_series".into(), values)])
        .map_err(|error| ExpressionError::EvaluationError(format!("generate_series failed: {error}")))?;
    Ok(frame.lazy())
}

/// An integer literal, optionally negated, as a `generate_series` bound.
fn literal_series_bound(arg: &sqlparser::ast::FunctionArg) -> Result<i64> {
    use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, UnaryOperator, Value};
    let refuse = || {
        ExpressionError::UnsupportedOperation(format!(
            "generate_series bounds must be integer literals, got: {arg}"
        ))
    };
    let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg else { return Err(refuse()) };
    let (expr, sign) = match expr {
        Expr::UnaryOp { op: UnaryOperator::Minus, expr } => (expr.as_ref(), -1),
        other => (other, 1),
    };
    let Expr::Value(Value::Number(text, _)) = expr else { return Err(refuse()) };
    text.parse::<i64>().map(|value| value * sign).map_err(|_| refuse())
}

/// A `SELECT` list with its `UNNEST(list) [AS name]` item replaced by the list itself,
/// and the output column to expand into one row per element (default name `unnest`).
fn split_select_unnest(
    projection: &[sqlparser::ast::SelectItem],
) -> Result<(std::borrow::Cow<'_, [sqlparser::ast::SelectItem]>, Option<String>)> {
    use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, Ident, SelectItem};
    let unnest_argument = |expr: &Expr| -> Option<Expr> {
        let Expr::Function(function) = expr else { return None };
        if !function.name.to_string().eq_ignore_ascii_case("unnest") || function.over.is_some() {
            return None;
        }
        match function.args.as_slice() {
            [FunctionArg::Unnamed(FunctionArgExpr::Expr(argument))] => Some(argument.clone()),
            _ => None,
        }
    };
    let mut unnested: Option<String> = None;
    let mut rewritten = Vec::with_capacity(projection.len());
    for item in projection {
        let (expr, alias) = match item {
            SelectItem::UnnamedExpr(expr) => (expr, None),
            SelectItem::ExprWithAlias { expr, alias } => (expr, Some(alias.value.clone())),
            other => {
                rewritten.push(other.clone());
                continue;
            }
        };
        let Some(argument) = unnest_argument(expr) else {
            rewritten.push(item.clone());
            continue;
        };
        if unnested.is_some() {
            return Err(ExpressionError::UnsupportedOperation(
                "a SELECT supports one UNNEST; unnest the others in an outer query".to_string(),
            ));
        }
        let name = alias.unwrap_or_else(|| "unnest".to_string());
        rewritten.push(SelectItem::ExprWithAlias { expr: argument, alias: Ident::new(name.clone()) });
        unnested = Some(name);
    }
    Ok(match unnested {
        Some(name) => (std::borrow::Cow::Owned(rewritten), Some(name)),
        None => (std::borrow::Cow::Borrowed(projection), None),
    })
}

/// Replace each `COLUMNS('regex')` item with the relation's columns whose names match,
/// in schema order. `None` when the list has no such item.
fn expand_columns_selectors(
    lazy: &mut LazyFrame,
    projection: &[sqlparser::ast::SelectItem],
) -> Result<Option<Vec<sqlparser::ast::SelectItem>>> {
    use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, Ident, SelectItem, Value};
    let pattern_of = |item: &SelectItem| -> Option<Result<String>> {
        let SelectItem::UnnamedExpr(Expr::Function(function)) = item else { return None };
        if !function.name.to_string().eq_ignore_ascii_case("columns") {
            return None;
        }
        Some(match function.args.as_slice() {
            [FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Value(Value::SingleQuotedString(pattern))))] => {
                Ok(pattern.clone())
            }
            _ => Err(ExpressionError::UnsupportedOperation(
                "COLUMNS takes one quoted regular expression".to_string(),
            )),
        })
    };
    if !projection.iter().any(|item| pattern_of(item).is_some()) {
        return Ok(None);
    }
    let schema = lazy.collect_schema().map_err(query_execution_error)?;
    let mut expanded = Vec::with_capacity(projection.len().saturating_add(schema.len()));
    for item in projection {
        let Some(pattern) = pattern_of(item) else {
            expanded.push(item.clone());
            continue;
        };
        let pattern = pattern?;
        let matcher = regex::Regex::new(&pattern).map_err(|error| {
            ExpressionError::UnsupportedOperation(format!("COLUMNS pattern '{pattern}' is not a valid regex: {error}"))
        })?;
        let before = expanded.len();
        expanded.extend(
            schema
                .iter_names()
                // An aliased relation qualifies names (`u.name`); match the bare name too.
                .filter(|name| {
                    let bare = name.rsplit_once('.').map_or(name.as_str(), |(_, bare)| bare);
                    matcher.is_match(name.as_str()) || matcher.is_match(bare)
                })
                .map(|name| SelectItem::UnnamedExpr(Expr::Identifier(Ident::with_quote('"', name.as_str())))),
        );
        if expanded.len() == before {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "COLUMNS('{pattern}') matches no column"
            )));
        }
    }
    Ok(Some(expanded))
}

/// Whether `expr` names a SELECT alias (that is not simply the column it renames).
fn names_select_alias(expr: &sqlparser::ast::Expr, projection: &[sqlparser::ast::SelectItem]) -> bool {
    let aliases: Vec<&str> = projection
        .iter()
        .filter_map(|item| match item {
            sqlparser::ast::SelectItem::ExprWithAlias { expr: sqlparser::ast::Expr::Identifier(source), alias }
                if source.value.eq_ignore_ascii_case(&alias.value) =>
            {
                None
            }
            sqlparser::ast::SelectItem::ExprWithAlias { alias, .. } => Some(alias.value.as_str()),
            _ => None,
        })
        .collect();
    if aliases.is_empty() {
        return false;
    }
    let mut found = false;
    let _ = sqlparser::ast::visit_expressions(expr, |inner| {
        if let sqlparser::ast::Expr::Identifier(ident) = inner {
            if aliases.iter().any(|alias| alias.eq_ignore_ascii_case(&ident.value)) {
                found = true;
                return std::ops::ControlFlow::Break(());
            }
        }
        std::ops::ControlFlow::Continue(())
    });
    found
}

/// A grouped SELECT whose select list applies window functions (`SUM(n) / SUM(SUM(n))
/// OVER ()`): SQL evaluates the windows over the grouped rows, so plan it as
/// `SELECT <windows> FROM (SELECT <keys>, <aggregates> ... GROUP BY ...)`. Each plain
/// aggregate and GROUP BY key becomes a column of the derived table; unaliased items keep
/// their output names. `None` when the query has no such window or uses a clause this
/// split does not carry (DISTINCT, QUALIFY, a window in HAVING or ORDER BY).
fn split_grouped_windows(
    select: &sqlparser::ast::Select,
    order_by: &[sqlparser::ast::OrderByExpr],
) -> Option<(sqlparser::ast::Select, Vec<sqlparser::ast::OrderByExpr>)> {
    use sqlparser::ast::{Expr as Ast, SelectItem, VisitMut, VisitorMut};
    let has_window = |expr: &Ast| {
        let mut found = false;
        let _ = sqlparser::ast::visit_expressions(expr, |inner| {
            if matches!(inner, Ast::Function(function) if function.over.is_some()) {
                found = true;
                return std::ops::ControlFlow::Break(());
            }
            std::ops::ControlFlow::Continue(())
        });
        found
    };
    let items: Vec<&Ast> = select
        .projection
        .iter()
        .filter_map(|item| match item {
            SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => Some(expr),
            _ => None,
        })
        .collect();
    let keys: Vec<Ast> = match &select.group_by {
        sqlparser::ast::GroupByExpr::Expressions(keys) => keys.clone(),
        sqlparser::ast::GroupByExpr::All => return None,
    };
    let grouped = !keys.is_empty() || items.iter().any(|expr| expr_contains_aggregate(expr));
    if !grouped
        || !items.iter().any(|expr| has_window(expr))
        || select.distinct.is_some()
        || select.qualify.is_some()
        || select.having.as_ref().is_some_and(has_window)
        || order_by.iter().any(|order| has_window(&order.expr))
        || items.len() != select.projection.len()
    {
        return None;
    }
    struct Lift<'k> {
        keys: &'k [Ast],
        aggregates: Vec<(String, Ast)>,
    }
    impl Lift<'_> {
        fn key_column(&self, expr: &Ast) -> Option<String> {
            let name = |expr: &Ast| match expr {
                Ast::Identifier(ident) => Some(ident.value.to_ascii_lowercase()),
                Ast::CompoundIdentifier(parts) => parts.last().map(|part| part.value.to_ascii_lowercase()),
                _ => None,
            };
            self.keys.iter().position(|key| key == expr || (name(key).is_some() && name(key) == name(expr))).map(|index| format!("__seaglass_key_{index}"))
        }
    }
    impl VisitorMut for Lift<'_> {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &mut Ast) -> std::ops::ControlFlow<()> {
            if matches!(expr, Ast::Function(function) if function.over.is_none()) && expr_contains_aggregate(expr) {
                let index = match self.aggregates.iter().position(|(_, seen)| seen == expr) {
                    Some(index) => index,
                    None => {
                        self.aggregates.push((format!("__seaglass_aggregate_{}", self.aggregates.len()), expr.clone()));
                        self.aggregates.len() - 1
                    }
                };
                *expr = Ast::Identifier(sqlparser::ast::Ident::new(self.aggregates[index].0.clone()));
            } else if let Some(column) = self.key_column(expr) {
                *expr = Ast::Identifier(sqlparser::ast::Ident::new(column));
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut lift = Lift { keys: &keys, aggregates: Vec::new() };
    let mut projection = Vec::with_capacity(select.projection.len());
    for item in &select.projection {
        let (mut expr, alias) = match item {
            SelectItem::ExprWithAlias { expr, alias } => (expr.clone(), alias.clone()),
            SelectItem::UnnamedExpr(expr) => {
                let name = match expr {
                    Ast::Identifier(ident) => ident.value.clone(),
                    Ast::CompoundIdentifier(parts) => parts.last().map(|part| part.value.clone()).unwrap_or_default(),
                    other => unnamed_select_alias(other).unwrap_or_else(|| other.to_string()),
                };
                (expr.clone(), sqlparser::ast::Ident::new(name))
            }
            _ => return None,
        };
        let _ = expr.visit(&mut lift);
        projection.push(SelectItem::ExprWithAlias { expr, alias });
    }
    let mut outer_order_by = order_by.to_vec();
    for order in &mut outer_order_by {
        let _ = order.expr.visit(&mut lift);
    }
    let mut inner = select.clone();
    inner.projection = keys
        .iter()
        .enumerate()
        .map(|(index, key)| SelectItem::ExprWithAlias {
            expr: key.clone(),
            alias: sqlparser::ast::Ident::new(format!("__seaglass_key_{index}")),
        })
        .chain(lift.aggregates.iter().map(|(name, aggregate)| SelectItem::ExprWithAlias {
            expr: aggregate.clone(),
            alias: sqlparser::ast::Ident::new(name.clone()),
        }))
        .collect();
    let subquery = sqlparser::ast::Query {
        with: None,
        body: Box::new(sqlparser::ast::SetExpr::Select(Box::new(inner))),
        order_by: Vec::new(),
        limit: None,
        limit_by: Vec::new(),
        offset: None,
        fetch: None,
        locks: Vec::new(),
    };
    let mut outer = select.clone();
    outer.projection = projection;
    outer.from = vec![sqlparser::ast::TableWithJoins {
        relation: sqlparser::ast::TableFactor::Derived {
            lateral: false,
            subquery: Box::new(subquery),
            alias: Some(sqlparser::ast::TableAlias { name: sqlparser::ast::Ident::new("__seaglass_grouped"), columns: Vec::new() }),
        },
        joins: Vec::new(),
    }];
    outer.selection = None;
    outer.group_by = sqlparser::ast::GroupByExpr::Expressions(Vec::new());
    outer.having = None;
    outer.lateral_views = Vec::new();
    Some((outer, outer_order_by))
}

/// A CTE body with each item of its leading SELECT named by the CTE's column list
/// (`WITH f(i, v) AS (SELECT 1, 1 ...)`), so items whose SQL text repeats do not collide.
/// `None` when there is no column list or the counts or item kinds do not line up.
fn name_set_expr_items(body: &sqlparser::ast::SetExpr, columns: &[sqlparser::ast::Ident]) -> Option<sqlparser::ast::SetExpr> {
    use sqlparser::ast::{SelectItem, SetExpr};
    if columns.is_empty() {
        return None;
    }
    match body {
        SetExpr::Select(select) if select.projection.len() == columns.len() => {
            let mut named = select.as_ref().clone();
            for (item, column) in named.projection.iter_mut().zip(columns) {
                let expr = match item {
                    SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => expr.clone(),
                    _ => return None,
                };
                *item = SelectItem::ExprWithAlias { expr, alias: column.clone() };
            }
            Some(SetExpr::Select(Box::new(named)))
        }
        SetExpr::SetOperation { op, set_quantifier, left, right } => Some(SetExpr::SetOperation {
            op: *op,
            set_quantifier: *set_quantifier,
            left: Box::new(name_set_expr_items(left, columns)?),
            right: right.clone(),
        }),
        _ => None,
    }
}

/// Rewrite each positive top-level `(a, b, ...) IN (SELECT x, y, ...)` term into
/// `EXISTS (SELECT 1 FROM (SELECT x, y, ...) AS __seaglass_row_in(c0, c1, ...) WHERE
/// c0 = a AND c1 = b ...)`. In a WHERE clause the two keep the same rows: an IN that is
/// NULL rather than false filters the row out either way. `NOT IN` treats NULLs
/// differently and is left alone. Returns whether anything changed.
fn rewrite_row_in_subqueries(expr: &mut sqlparser::ast::Expr, outer: Option<&str>) -> bool {
    use sqlparser::ast::{Expr as Ast, Ident, VisitMut, VisitorMut};
    struct Rewrite<'o>(bool, Option<&'o str>);
    // `post_visit_expr` is called directly on each AND term, never through `visit`.
    struct Qualify<'o>(&'o str);
    impl VisitorMut for Qualify<'_> {
        type Break = ();
        fn post_visit_expr(&mut self, expr: &mut Ast) -> std::ops::ControlFlow<()> {
            if let Ast::Identifier(ident) = expr {
                *expr = Ast::CompoundIdentifier(vec![Ident::new(self.0), ident.clone()]);
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    impl VisitorMut for Rewrite<'_> {
        type Break = ();
        fn post_visit_expr(&mut self, expr: &mut Ast) -> std::ops::ControlFlow<()> {
            let Ast::InSubquery { expr: left, subquery, negated: false } = expr else {
                return std::ops::ControlFlow::Continue(());
            };
            let Ast::Tuple(values) = left.as_ref() else { return std::ops::ControlFlow::Continue(()) };
            if values.len() < 2 {
                return std::ops::ControlFlow::Continue(());
            }
            let columns: Vec<Ident> = (0..values.len()).map(|index| Ident::new(format!("__seaglass_row_in_{index}"))).collect();
            let values: Vec<Ast> = values
                .iter()
                .map(|value| {
                    let mut value = value.clone();
                    if let Some(table) = self.1 {
                        let _ = value.visit(&mut Qualify(table));
                    }
                    value
                })
                .collect();
            let condition = values
                .iter()
                .zip(&columns)
                .map(|(value, column)| Ast::BinaryOp {
                    left: Box::new(Ast::CompoundIdentifier(vec![Ident::new("__seaglass_row_in"), column.clone()])),
                    op: sqlparser::ast::BinaryOperator::Eq,
                    right: Box::new(value.clone()),
                })
                .reduce(|left, right| Ast::BinaryOp { left: Box::new(left), op: sqlparser::ast::BinaryOperator::And, right: Box::new(right) });
            let inner = sqlparser::ast::Select {
                distinct: None,
                top: None,
                projection: vec![sqlparser::ast::SelectItem::UnnamedExpr(Ast::Value(sqlparser::ast::Value::Number("1".to_string(), false)))],
                into: None,
                from: vec![sqlparser::ast::TableWithJoins {
                    relation: sqlparser::ast::TableFactor::Derived {
                        lateral: false,
                        subquery: subquery.clone(),
                        alias: Some(sqlparser::ast::TableAlias { name: Ident::new("__seaglass_row_in"), columns }),
                    },
                    joins: Vec::new(),
                }],
                lateral_views: Vec::new(),
                selection: condition,
                group_by: sqlparser::ast::GroupByExpr::Expressions(Vec::new()),
                cluster_by: Vec::new(),
                distribute_by: Vec::new(),
                sort_by: Vec::new(),
                having: None,
                named_window: Vec::new(),
                qualify: None,
            };
            *expr = Ast::Exists {
                subquery: Box::new(sqlparser::ast::Query {
                    with: None,
                    body: Box::new(sqlparser::ast::SetExpr::Select(Box::new(inner))),
                    order_by: Vec::new(),
                    limit: None,
                    limit_by: Vec::new(),
                    offset: None,
                    fetch: None,
                    locks: Vec::new(),
                }),
                negated: false,
            };
            self.0 = true;
            std::ops::ControlFlow::Continue(())
        }
    }
    // Only top-level AND terms: a correlated EXISTS is decorrelated there, and nested
    // subqueries rewrite their own WHERE when they are planned, with their own outer table.
    fn conjuncts(expr: &mut Ast, rewrite: &mut Rewrite<'_>) {
        match expr {
            Ast::BinaryOp { left, op: sqlparser::ast::BinaryOperator::And, right } => {
                conjuncts(left, rewrite);
                conjuncts(right, rewrite);
            }
            Ast::Nested(inner) => conjuncts(inner, rewrite),
            other => {
                let _ = rewrite.post_visit_expr(other);
            }
        }
    }
    let mut rewrite = Rewrite(false, outer);
    conjuncts(expr, &mut rewrite);
    rewrite.0
}

/// A plain SELECT whose ORDER BY holds a subquery: the subquery becomes a select item under
/// a hidden alias (where correlated scalar subqueries are supported), the sort reads the
/// alias, and the caller drops the hidden columns. `None` when no term has a subquery, or
/// the query groups, aggregates, or is DISTINCT (an extra column would change those).
fn hide_subquery_order_terms(
    select: &sqlparser::ast::Select,
    order_by: &[sqlparser::ast::OrderByExpr],
) -> Option<(sqlparser::ast::Select, Vec<sqlparser::ast::OrderByExpr>, Vec<String>)> {
    use sqlparser::ast::{Expr as Ast, SelectItem};
    let has_subquery = |expr: &Ast| {
        let mut found = false;
        let _ = sqlparser::ast::visit_expressions(expr, |inner| {
            if matches!(inner, Ast::Subquery(_)) {
                found = true;
                return std::ops::ControlFlow::Break(());
            }
            std::ops::ControlFlow::Continue(())
        });
        found
    };
    let grouped = !matches!(&select.group_by, sqlparser::ast::GroupByExpr::Expressions(keys) if keys.is_empty())
        || projection_has_aggregates(&select.projection);
    if !order_by.iter().any(|order| has_subquery(&order.expr)) || grouped || select.distinct.is_some() {
        return None;
    }
    let mut with_hidden = select.clone();
    let mut hidden = Vec::new();
    let rewritten = order_by
        .iter()
        .map(|order| {
            if !has_subquery(&order.expr) {
                return order.clone();
            }
            let name = format!("__seaglass_order_{}", hidden.len());
            with_hidden.projection.push(SelectItem::ExprWithAlias { expr: order.expr.clone(), alias: sqlparser::ast::Ident::new(name.clone()) });
            hidden.push(name.clone());
            sqlparser::ast::OrderByExpr { expr: Ast::Identifier(sqlparser::ast::Ident::new(name)), ..order.clone() }
        })
        .collect();
    Some((with_hidden, rewritten, hidden))
}

/// Inline each `LATERAL (SELECT <aggregates> FROM ... WHERE <correlated>) AS l` that is
/// comma- or CROSS-joined: an ungrouped aggregate returns exactly one row per outer row,
/// so `l.total` (or a bare `total`) is the scalar subquery `(SELECT SUM(n) FROM ... WHERE
/// ...)`, which the planner decorrelates. `None` when there is no such LATERAL item.
fn inline_aggregate_laterals(
    select: &sqlparser::ast::Select,
    order_by: &[sqlparser::ast::OrderByExpr],
) -> Option<(sqlparser::ast::Select, Vec<sqlparser::ast::OrderByExpr>)> {
    use sqlparser::ast::{Expr as Ast, SelectItem, SetExpr, TableFactor, VisitMut, VisitorMut};
    // The output columns of an inlinable LATERAL subquery: (alias, column name, scalar subquery).
    let columns_of = |relation: &TableFactor| -> Option<Vec<(String, String, Ast)>> {
        let TableFactor::Derived { lateral: true, subquery, alias: Some(alias) } = relation else { return None };
        let SetExpr::Select(inner) = subquery.body.as_ref() else { return None };
        let ungrouped = matches!(&inner.group_by, sqlparser::ast::GroupByExpr::Expressions(keys) if keys.is_empty());
        if !alias.columns.is_empty()
            || !ungrouped
            || inner.having.is_some()
            || !subquery.order_by.is_empty()
            || subquery.limit.is_some()
            || subquery.offset.is_some()
            || subquery.with.is_some()
        {
            return None;
        }
        inner
            .projection
            .iter()
            .map(|item| {
                let (expr, name) = match item {
                    SelectItem::ExprWithAlias { expr, alias } => (expr, alias.value.clone()),
                    SelectItem::UnnamedExpr(expr) => (expr, unnamed_select_alias(expr).unwrap_or_else(|| expr.to_string())),
                    _ => return None,
                };
                if !expr_contains_aggregate(expr) {
                    return None;
                }
                let mut single = inner.as_ref().clone();
                single.projection = vec![SelectItem::UnnamedExpr(expr.clone())];
                let scalar = Ast::Subquery(Box::new(sqlparser::ast::Query {
                    body: Box::new(SetExpr::Select(Box::new(single))),
                    ..subquery.as_ref().clone()
                }));
                Some((alias.name.value.clone(), name, scalar))
            })
            .collect()
    };
    let mut rewritten = select.clone();
    let mut columns = Vec::new();
    let mut from = Vec::with_capacity(select.from.len());
    for (index, table) in select.from.iter().enumerate() {
        let mut table = table.clone();
        if index > 0 && table.joins.is_empty() {
            if let Some(found) = columns_of(&table.relation) {
                columns.extend(found);
                continue;
            }
        }
        let mut joins = Vec::with_capacity(table.joins.len());
        for join in table.joins {
            match (&join.join_operator, columns_of(&join.relation)) {
                (sqlparser::ast::JoinOperator::CrossJoin, Some(found)) => columns.extend(found),
                _ => joins.push(join),
            }
        }
        table.joins = joins;
        from.push(table);
    }
    if columns.is_empty() || from.is_empty() {
        return None;
    }
    rewritten.from = from;
    struct Replace<'c>(&'c [(String, String, Ast)]);
    impl VisitorMut for Replace<'_> {
        type Break = ();
        fn post_visit_expr(&mut self, expr: &mut Ast) -> std::ops::ControlFlow<()> {
            let found = match &*expr {
                Ast::CompoundIdentifier(parts) if parts.len() == 2 => self.0.iter().find(|(alias, name, _)| {
                    parts[0].value.eq_ignore_ascii_case(alias) && parts[1].value.eq_ignore_ascii_case(name)
                }),
                Ast::Identifier(ident) => self.0.iter().find(|(_, name, _)| ident.value.eq_ignore_ascii_case(name)),
                _ => None,
            };
            if let Some((_, _, scalar)) = found {
                *expr = scalar.clone();
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut replace = Replace(&columns);
    // Keep each item's output name when a bare LATERAL column is selected.
    for item in &mut rewritten.projection {
        if let SelectItem::UnnamedExpr(expr) = item {
            let name = match expr {
                Ast::Identifier(ident) => Some(ident.value.clone()),
                Ast::CompoundIdentifier(parts) => parts.last().map(|part| part.value.clone()),
                _ => None,
            };
            if let Some(name) = name.filter(|name| columns.iter().any(|(_, column, _)| column.eq_ignore_ascii_case(name))) {
                *item = SelectItem::ExprWithAlias { expr: expr.clone(), alias: sqlparser::ast::Ident::new(name) };
            }
        }
    }
    let _ = rewritten.projection.visit(&mut replace);
    let _ = rewritten.selection.visit(&mut replace);
    let mut order_by = order_by.to_vec();
    let _ = order_by.visit(&mut replace);
    Some((rewritten, order_by))
}

/// Give each unaliased qualified column in the select list (`t.col`) its bare output name
/// (`col`), as PostgreSQL and DuckDB do. A data frame cannot hold two columns of one name,
/// so an item whose bare name another output column also has keeps the qualified name
/// (`SELECT a.id, b.id` outputs `a.id`, `b.id`). A select list with a wildcard is left
/// alone: its expanded names are not known here. `None` when nothing changes.
fn name_qualified_columns_bare(select: &sqlparser::ast::Select) -> Option<sqlparser::ast::Select> {
    use sqlparser::ast::{Expr as Ast, SelectItem};
    if select.projection.iter().any(|item| matches!(item, SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..))) {
        return None;
    }
    let output_name = |item: &SelectItem| -> String {
        match item {
            SelectItem::ExprWithAlias { alias, .. } => alias.value.clone(),
            SelectItem::UnnamedExpr(Ast::Identifier(ident)) => ident.value.clone(),
            SelectItem::UnnamedExpr(Ast::CompoundIdentifier(parts)) => parts.last().map(|part| part.value.clone()).unwrap_or_default(),
            SelectItem::UnnamedExpr(expr) => unnamed_select_alias(expr).unwrap_or_else(|| expr.to_string()),
            _ => String::new(),
        }
    };
    let names: Vec<String> = select.projection.iter().map(output_name).collect();
    let mut renamed = select.clone();
    let mut changed = false;
    for (index, item) in renamed.projection.iter_mut().enumerate() {
        let SelectItem::UnnamedExpr(expr @ Ast::CompoundIdentifier(_)) = item else { continue };
        let name = &names[index];
        let unique = names.iter().enumerate().all(|(other, other_name)| other == index || !other_name.eq_ignore_ascii_case(name));
        if unique && !name.is_empty() {
            *item = SelectItem::ExprWithAlias { expr: expr.clone(), alias: sqlparser::ast::Ident::new(name.clone()) };
            changed = true;
        }
    }
    changed.then_some(renamed)
}
