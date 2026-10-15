/// Apply plain SELECT (no aggregation).
fn apply_select(
    lazy: LazyFrame,
    projection: &[sqlparser::ast::SelectItem],
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    debug_assert!(!projection.is_empty(), "projection should not be empty");
    debug_assert!(
        projection.len() <= MAX_PLAIN_SELECT_PROJECTION_ITEMS,
        "projection should not have excessive items"
    );

    let mut has_wildcard = false;
    let mut select_exprs: Vec<Expr> = Vec::with_capacity(20); // Typical queries select 3-20 columns

    for item in projection {
        match item {
            sqlparser::ast::SelectItem::Wildcard(_) => {
                has_wildcard = true;
            }
            sqlparser::ast::SelectItem::UnnamedExpr(expr) => {
                select_exprs.push(translate_statement_expr(expr, now_utc)?);
            }
            sqlparser::ast::SelectItem::ExprWithAlias { expr, alias } => {
                let polars_expr = translate_statement_expr(expr, now_utc)?;
                select_exprs.push(polars_expr.alias(&alias.value));
            }
            sqlparser::ast::SelectItem::QualifiedWildcard(name, _) => {
                // table.* — expand to all columns with that prefix
                let prefix = name
                    .0
                    .iter()
                    .map(|p| p.value.as_str())
                    .collect::<Vec<_>>()
                    .join(".");
                select_exprs.push(col(format!("{prefix}.*")));
            }
        }
    }

    if has_wildcard && select_exprs.is_empty() {
        // SELECT * — pass through
        Ok(lazy)
    } else if has_wildcard {
        // SELECT *, extra_col — not handled simply, just pass through
        // (extra columns via with_columns would need separate handling)
        Ok(lazy)
    } else {
        // Polars treats a SELECT containing only scalar expressions (for example
        // `SELECT 1 FROM employees`) as a one-row projection. SQL statement
        // semantics require scalar projections to evaluate once per input row,
        // so anchor every plain projection to an internal row index and drop it
        // after projection. Non-scalar projections keep their existing values,
        // while scalar-only projections inherit the input relation's cardinality.
        let mut anchored_select_exprs = Vec::with_capacity(select_exprs.len().saturating_add(1));
        anchored_select_exprs.push(col(SCALAR_PROJECTION_ROW_ANCHOR));
        anchored_select_exprs.extend(select_exprs);
        Ok(lazy
            .with_row_index(SCALAR_PROJECTION_ROW_ANCHOR, None)
            .select(anchored_select_exprs)
            .drop(cols([SCALAR_PROJECTION_ROW_ANCHOR])))
    }
}

fn stable_join_args(join_type: JoinType) -> JoinArgs {
    let mut join_args = JoinArgs::new(join_type);
    join_args.maintain_order = MaintainOrderJoin::Left;
    // Keep both relations' columns addressable after the join. Coalescing
    // drops the right key, so qualified references such as `p.col` on the
    // right side fail and anti-join NULL semantics are lost.
    join_args.coalesce = polars::prelude::JoinCoalesce::KeepColumns;
    join_args
}

/// Execute UNION / INTERSECT / EXCEPT.
fn execute_set_operation(
    op: &sqlparser::ast::SetOperator,
    left: &sqlparser::ast::SetExpr,
    right: &sqlparser::ast::SetExpr,
    set_quantifier: &sqlparser::ast::SetQuantifier,
    qf: &QueryFrame<'_>,
) -> Result<DataFrame> {
    debug_assert!(
        qf.depth <= MAX_SUBQUERY_DEPTH.saturating_add(1),
        "set operation depth should stay within recursion bound"
    );
    debug_assert!(
        qf.tables.len() <= MAX_TABLE_REGISTRY_ENTRIES,
        "set operation table registry should not be excessively large"
    );

    let left_df = execute_set_expr(left, qf.tables, qf.depth, qf.now_utc)?;
    let right_df = execute_set_expr(right, qf.tables, qf.depth, qf.now_utc)?;

    let result = match op {
        sqlparser::ast::SetOperator::Union => {
            // vstack requires matching schemas
            let mut combined = left_df.clone();
            combined
                .vstack_mut(&right_df)
                .map_err(|e| ExpressionError::EvaluationError(format!("UNION failed: {e}")))?;

            // UNION (without ALL) removes duplicates
            match set_quantifier {
                sqlparser::ast::SetQuantifier::All => combined,
                _ => combined
                    .unique_stable(None, UniqueKeepStrategy::First, None)
                    .map_err(|e| {
                        ExpressionError::EvaluationError(format!("UNION DISTINCT failed: {e}"))
                    })?,
            }
        }
        sqlparser::ast::SetOperator::Intersect => {
            // INTERSECT: rows in both — use inner join on all columns
            let col_names: Vec<String> = left_df
                .get_column_names()
                .iter()
                .map(|n| n.to_string())
                .collect();
            let join_cols: Vec<Expr> = col_names.iter().map(|c| col(c.as_str())).collect();

            left_df
                .lazy()
                .join(
                    right_df.lazy(),
                    join_cols.clone(),
                    join_cols,
                    JoinArgs::new(JoinType::Inner),
                )
                .collect_in_memory()
                .map_err(|e| ExpressionError::EvaluationError(format!("INTERSECT failed: {e}")))?
        }
        sqlparser::ast::SetOperator::Except => {
            // EXCEPT: rows in left but not in right — use anti join
            let col_names: Vec<String> = left_df
                .get_column_names()
                .iter()
                .map(|n| n.to_string())
                .collect();
            let join_cols: Vec<Expr> = col_names.iter().map(|c| col(c.as_str())).collect();

            left_df
                .lazy()
                .join(
                    right_df.lazy(),
                    join_cols.clone(),
                    join_cols,
                    JoinArgs::new(JoinType::Anti),
                )
                .collect_in_memory()
                .map_err(|e| ExpressionError::EvaluationError(format!("EXCEPT failed: {e}")))?
        }
    };

    Ok(result)
}

/// Execute a SetExpr (used recursively for set operations).
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "set execution dispatches through non-const Polars and recursive query APIs"
    )
)]
fn execute_set_expr(
    set_expr: &sqlparser::ast::SetExpr,
    tables: &HashMap<String, DataFrame>,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<DataFrame> {
    match set_expr {
        sqlparser::ast::SetExpr::Select(select) => {
            execute_select(select, tables, depth, now_utc, &[])
        }
        sqlparser::ast::SetExpr::SetOperation {
            op,
            left,
            right,
            set_quantifier,
            ..
        } => {
            let qf = QueryFrame {
                tables,
                depth,
                now_utc,
            };
            execute_set_operation(op, left, right, set_quantifier, &qf)
        }
        sqlparser::ast::SetExpr::Query(query) => execute_query(query, tables, depth, now_utc),
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "unsupported set expression: {set_expr}"
        ))),
    }
}

/// Evaluate a literal expression to u32 (for LIMIT/OFFSET).
fn eval_literal_u32(expr: &sqlparser::ast::Expr) -> Result<u32> {
    match expr {
        sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(n, _)) => {
            n.parse::<u32>().map_err(|_| {
                ExpressionError::InvalidNumber(format!(
                    "expected positive integer for LIMIT/OFFSET, got: {n}"
                ))
            })
        }
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "LIMIT/OFFSET must be a literal number, got: {expr}"
        ))),
    }
}
