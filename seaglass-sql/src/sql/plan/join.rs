/// Apply a JOIN to an existing LazyFrame.
fn apply_join(
    left: LazyFrame,
    join: &sqlparser::ast::Join,
    tables: &HashMap<String, DataFrame>,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    debug_assert!(
        depth <= MAX_SUBQUERY_DEPTH.saturating_add(1),
        "JOIN depth should stay within recursion bound"
    );
    debug_assert!(
        tables.len() <= MAX_TABLE_REGISTRY_ENTRIES,
        "JOIN table registry should not be excessively large"
    );

    let right = resolve_table_factor(&join.relation, tables, depth, now_utc)?;

    match &join.join_operator {
        sqlparser::ast::JoinOperator::Inner(constraint) => {
            apply_join_with_constraint(left, right, constraint, JoinType::Inner, now_utc)
        }
        sqlparser::ast::JoinOperator::LeftOuter(constraint) => {
            apply_join_with_constraint(left, right, constraint, JoinType::Left, now_utc)
        }
        sqlparser::ast::JoinOperator::RightOuter(constraint) => {
            // Polars 0.38 has no right join — swap frames and do left join
            apply_join_with_constraint(right, left, constraint, JoinType::Left, now_utc)
        }
        sqlparser::ast::JoinOperator::FullOuter(constraint, ..) => {
            apply_join_with_constraint(left, right, constraint, JoinType::Full, now_utc)
        }
        sqlparser::ast::JoinOperator::CrossJoin => cross_join_lazy(left, right),
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "unsupported join type: {:?}",
            join.join_operator
        ))),
    }
}

/// Apply a JOIN with an ON or USING constraint.
fn apply_join_with_constraint(
    left: LazyFrame,
    right: LazyFrame,
    constraint: &sqlparser::ast::JoinConstraint,
    join_type: JoinType,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    match constraint {
        sqlparser::ast::JoinConstraint::On(expr) => {
            // Extract equality conditions from the ON clause.
            // For a = b AND c = d, we extract paired column names.
            let mut left_on = Vec::with_capacity(4); // Typical joins have 1-4 equality conditions
            let mut right_on = Vec::with_capacity(4);
            extract_join_equalities(expr, &mut left_on, &mut right_on, now_utc)?;

            if left_on.is_empty() {
                return Err(ExpressionError::SyntaxError(
                    "JOIN ON clause must contain at least one equality condition (a = b)"
                        .to_string(),
                ));
            }

            Ok(left.join(right, left_on, right_on, stable_join_args(join_type)))
        }
        sqlparser::ast::JoinConstraint::Using(columns) => {
            let cols: Vec<Expr> = columns.iter().map(|c| col(&c.value)).collect();
            Ok(left.join(right, cols.clone(), cols, stable_join_args(join_type)))
        }
        sqlparser::ast::JoinConstraint::Natural => Err(ExpressionError::UnsupportedOperation(
            "NATURAL JOIN not supported; use explicit ON or USING".to_string(),
        )),
        sqlparser::ast::JoinConstraint::None => {
            // Implicit cross join
            cross_join_lazy(left, right)
        }
    }
}

/// Extract equality column pairs from a JOIN ON expression.
///
/// Handles: a.col1 = b.col2 AND a.col3 = b.col4
/// Each side becomes a polars column expression.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "AND-tree walk bounded by SQL expression depth"
    )
)]
fn extract_join_equalities(
    expr: &sqlparser::ast::Expr,
    left_on: &mut JoinExprs,
    right_on: &mut JoinExprs,
    now_utc: Option<&DateTimeUtc>,
) -> Result<()> {
    debug_assert!(
        left_on.len() == right_on.len(),
        "JOIN equality vectors should be paired on entry"
    );
    debug_assert!(
        left_on.len() <= MAX_JOIN_EQUALITY_CONDITIONS,
        "JOIN equality count should stay bounded"
    );

    match expr {
        sqlparser::ast::Expr::BinaryOp {
            left,
            op: sqlparser::ast::BinaryOperator::And,
            right,
        } => {
            extract_join_equalities(left, left_on, right_on, now_utc)?;
            extract_join_equalities(right, left_on, right_on, now_utc)?;
        }
        sqlparser::ast::Expr::BinaryOp {
            left,
            op: sqlparser::ast::BinaryOperator::Eq,
            right,
        } => {
            left_on.push(translate_statement_expr(left, now_utc)?);
            right_on.push(translate_statement_expr(right, now_utc)?);
        }
        sqlparser::ast::Expr::Nested(inner) => {
            extract_join_equalities(inner, left_on, right_on, now_utc)?;
        }
        _ => {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "JOIN ON clause must use equality conditions (=), got: {expr}"
            )));
        }
    }
    debug_assert!(
        left_on.len() == right_on.len(),
        "JOIN equality vectors should be paired on exit"
    );
    Ok(())
}

include!("join/grouped/projection.rs");

/// Apply GROUP BY and SELECT (aggregation path).
///
/// Splits SELECT expressions into grouping keys and aggregates,
/// then calls group_by().agg() and restores SELECT-list column order.
/// `hidden` aggregates are computed for ORDER BY terms that reference
/// aggregates absent from the projection; they stay addressable by their
/// marker alias until the caller drops them after sorting.
fn apply_group_by_and_select(
    lazy: LazyFrame,
    projection: &[sqlparser::ast::SelectItem],
    group_by: &sqlparser::ast::GroupByExpr,
    now_utc: Option<&DateTimeUtc>,
    hidden: &[(String, Expr)],
) -> Result<LazyFrame> {
    debug_assert!(
        !projection.is_empty(),
        "aggregation projection should not be empty"
    );
    debug_assert!(
        projection.len() <= MAX_SELECT_PROJECTION_ITEMS,
        "aggregation projection should not have excessive items"
    );
    debug_assert!(
        hidden.len() <= MAX_HIDDEN_AGGREGATES,
        "hidden sort aggregates should stay bounded"
    );

    let group_keys = collect_group_keys(group_by, projection, now_utc)?;
    let hidden_exprs = hidden
        .iter()
        .map(|(marker, expr)| expr.clone().alias(marker.clone()))
        .collect::<Vec<_>>();
    let marker_names = hidden
        .iter()
        .map(|(marker, _)| marker.clone())
        .collect::<Vec<_>>();
    let (items, agg_exprs) = classify_grouped_projection(projection, now_utc, &hidden_exprs)?;
    if group_keys.is_empty() {
        // Whole-table aggregation: agg expressions already follow SELECT order.
        return Ok(lazy.select(agg_exprs));
    }

    let aggregated = lazy.group_by_stable(&group_keys).agg(agg_exprs);
    restore_grouped_projection_order(aggregated, &group_keys, &items, &marker_names)
}
