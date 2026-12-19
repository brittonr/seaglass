/// The output name of an unnamed select item.
///
/// A bare column keeps its name; any other expression takes its SQL text, because the
/// translator otherwise names it after the expression's root column: `SELECT n + 1` used to
/// publish the computed values under the source column's name `n`, where a later filter or rule
/// read them as the original column.
pub(crate) fn unnamed_select_alias(expr: &sqlparser::ast::Expr) -> Option<String> {
    match expr {
        sqlparser::ast::Expr::Identifier(_) | sqlparser::ast::Expr::CompoundIdentifier(_) => None,
        _ => Some(expr.to_string()),
    }
}

/// Apply plain SELECT (no aggregation).
fn apply_select(
    mut lazy: LazyFrame,
    projection: &[sqlparser::ast::SelectItem],
    now_utc: Option<&DateTimeUtc>,
    unaliased_tables: &[String],
) -> Result<LazyFrame> {
    debug_assert!(!projection.is_empty(), "projection should not be empty");
    debug_assert!(
        projection.len() <= MAX_PLAIN_SELECT_PROJECTION_ITEMS,
        "projection should not have excessive items"
    );

    let mut has_wildcard = false;
    let mut qualified_wildcards: Vec<String> = Vec::new();
    let mut select_exprs: Vec<Expr> = Vec::with_capacity(20); // Typical queries select 3-20 columns

    for item in projection {
        match item {
            sqlparser::ast::SelectItem::Wildcard(_) => {
                has_wildcard = true;
            }
            sqlparser::ast::SelectItem::UnnamedExpr(expr) => {
                let polars_expr = translate_statement_expr(expr, now_utc)?;
                select_exprs.push(match unnamed_select_alias(expr) {
                    Some(alias) => polars_expr.alias(&alias),
                    None => polars_expr,
                });
            }
            sqlparser::ast::SelectItem::ExprWithAlias { expr, alias } => {
                let polars_expr = translate_statement_expr(expr, now_utc)?;
                select_exprs.push(polars_expr.alias(&alias.value));
            }
            sqlparser::ast::SelectItem::QualifiedWildcard(name, options) => {
                if *options != sqlparser::ast::WildcardAdditionalOptions::default() {
                    return Err(ExpressionError::UnsupportedOperation(
                        "SELECT table.* options are not supported".to_string(),
                    ));
                }
                qualified_wildcards.push(
                    name.0
                        .iter()
                        .map(|part| part.value.as_str())
                        .collect::<Vec<_>>()
                        .join("."),
                );
            }
        }
    }

    // Planner helper columns (`__seaglass_...`, such as the values a decorrelated scalar
    // subquery joins in) are not part of the relation `*` names.
    let internal = |name: &str| name.starts_with("__seaglass_");
    let has_internal = (has_wildcard || !qualified_wildcards.is_empty())
        && lazy
            .collect_schema()
            .map_err(|error| ExpressionError::EvaluationError(format!("SELECT * schema failed: {error}")))?
            .iter_names()
            .any(|name| internal(name.as_str()));
    if has_wildcard && qualified_wildcards.is_empty() && select_exprs.is_empty() && !has_internal {
        // SELECT * — pass through
        Ok(lazy)
    } else if has_wildcard || !qualified_wildcards.is_empty() {
        // Expand `*` and `alias.*` against the input schema, preserving relation
        // column order before the extra projections.
        let schema = lazy.collect_schema().map_err(|error| {
            ExpressionError::EvaluationError(format!("SELECT * schema failed: {error}"))
        })?;
        let names: Vec<String> = schema
            .iter_names()
            .filter(|name| !internal(name.as_str()))
            .map(|name| name.to_string())
            .collect();
        let mut expanded: Vec<Expr> = Vec::new();
        if has_wildcard {
            expanded.extend(names.iter().map(|name| col(name.as_str())));
        }
        for prefix in &qualified_wildcards {
            let marker = format!("{prefix}.");
            let matching: Vec<&String> = names
                .iter()
                .filter(|name| name.starts_with(&marker))
                .collect();
            if matching.is_empty() {
                let single_unaliased = unaliased_tables
                    .iter()
                    .filter(|table| table.eq_ignore_ascii_case(prefix))
                    .count()
                    == 1
                    && unaliased_tables.len() == 1;
                if single_unaliased {
                    expanded.extend(names.iter().map(|name| col(name.as_str())));
                } else {
                    return Err(ExpressionError::UnsupportedOperation(format!(
                        "SELECT {prefix}.* is not supported; use an aliased relation or name the columns"
                    )));
                }
            } else {
                expanded.extend(matching.into_iter().map(|name| {
                    col(name.as_str()).alias(name[marker.len()..].to_string())
                }));
            }
        }
        expanded.extend(select_exprs);
        Ok(lazy.select(expanded))
    } else if !has_wildcard
        && !select_exprs
            .iter()
            .all(|expr| expr.clone().meta().root_names().is_empty())
    {
        // A projection that reads at least one column keeps the input relation's
        // cardinality on its own. Only scalar-only projections need the row anchor, and
        // adding it here put the internal column in every "unable to find column" list.
        Ok(lazy.select(select_exprs))
    } else {
        // Polars treats a SELECT containing only scalar expressions (for example
        // `SELECT 1 FROM employees`) as a one-row projection. SQL statement
        // semantics require scalar projections to evaluate once per input row,
        // so anchor those projections to an internal row index and drop it after
        // projection.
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

/// Plan UNION / INTERSECT / EXCEPT.
fn plan_set_operation(
    op: &sqlparser::ast::SetOperator,
    left: &sqlparser::ast::SetExpr,
    right: &sqlparser::ast::SetExpr,
    set_quantifier: &sqlparser::ast::SetQuantifier,
    qf: &QueryFrame<'_>,
) -> Result<LazyFrame> {
    debug_assert!(
        qf.depth <= MAX_SUBQUERY_DEPTH.saturating_add(1),
        "set operation depth should stay within recursion bound"
    );
    debug_assert!(
        qf.tables.len() <= MAX_TABLE_REGISTRY_ENTRIES,
        "set operation table registry should not be excessively large"
    );

    let left_lazy = plan_set_expr(left, qf.tables, qf.depth, qf.now_utc)?;
    let right_lazy = plan_set_expr(right, qf.tables, qf.depth, qf.now_utc)?;
    let operation = match op {
        sqlparser::ast::SetOperator::Union => "UNION",
        sqlparser::ast::SetOperator::Intersect => "INTERSECT",
        sqlparser::ast::SetOperator::Except => "EXCEPT",
    };
    let by_name = matches!(
        set_quantifier,
        sqlparser::ast::SetQuantifier::ByName
            | sqlparser::ast::SetQuantifier::AllByName
            | sqlparser::ast::SetQuantifier::DistinctByName
    );
    let (left_lazy, right_lazy) = if by_name {
        if !matches!(op, sqlparser::ast::SetOperator::Union) {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "{operation} BY NAME is not supported; only UNION BY NAME is implemented"
            )));
        }
        align_union_by_name(left_lazy, right_lazy, operation)?
    } else {
        align_set_operation_columns(left_lazy, right_lazy, operation)?
    };

    match op {
        sqlparser::ast::SetOperator::Union => {
            let combined = plan_union(UnionBranches {
                left: left_lazy,
                right: right_lazy,
                left_requests_temporal_parse: set_expr_requests_temporal_parse(left),
                right_requests_temporal_parse: set_expr_requests_temporal_parse(right),
            })?;
            // UNION (without ALL) removes duplicates
            match set_quantifier {
                sqlparser::ast::SetQuantifier::All | sqlparser::ast::SetQuantifier::AllByName => Ok(combined),
                _ => {
                    let mut distinct = combined.unique_stable(None, UniqueKeepStrategy::First);
                    distinct.collect_schema().map_err(|e| {
                        ExpressionError::EvaluationError(format!("UNION DISTINCT failed: {e}"))
                    })?;
                    Ok(distinct)
                }
            }
        }
        sqlparser::ast::SetOperator::Intersect | sqlparser::ast::SetOperator::Except
            if matches!(set_quantifier, sqlparser::ast::SetQuantifier::All) =>
        {
            // Multiset forms: number each copy of a row within its duplicates, so the
            // k-th copy on the left pairs with the k-th copy on the right. INTERSECT ALL
            // keeps min(m, n) copies; EXCEPT ALL keeps max(m - n, 0).
            let join_type = if matches!(op, sqlparser::ast::SetOperator::Intersect) {
                JoinType::Inner
            } else {
                JoinType::Anti
            };
            let joined = plan_set_join(
                numbered_set_branch(left_lazy)?,
                numbered_set_branch(right_lazy)?,
                join_type,
                &format!("{operation} ALL"),
            )?;
            Ok(joined.drop(cols([SET_COPY_COLUMN])))
        }
        sqlparser::ast::SetOperator::Intersect => {
            // INTERSECT is a set operation: both branches are distinct before they meet, so a
            // value present three times on each side appears once. Joining the raw branches
            // multiplied them (`Eng` appeared nine times).
            plan_set_join(
                distinct_set_branch(left_lazy)?,
                distinct_set_branch(right_lazy)?,
                JoinType::Inner,
                "INTERSECT",
            )
        }
        sqlparser::ast::SetOperator::Except => {
            // EXCEPT is a set operation too: duplicates in the left branch collapse before the
            // anti join, so the result never repeats a value the right branch lacks.
            plan_set_join(
                distinct_set_branch(left_lazy)?,
                distinct_set_branch(right_lazy)?,
                JoinType::Anti,
                "EXCEPT",
            )
        }
    }
}

/// Hidden copy number of a row within its duplicates, for multiset operations.
const SET_COPY_COLUMN: &str = "__seaglass_set_copy";

/// A branch with each row's copy number among identical rows (1, 2, ...).
fn numbered_set_branch(mut frame: LazyFrame) -> Result<LazyFrame> {
    let schema = frame.collect_schema().map_err(|error| {
        ExpressionError::EvaluationError(format!("set operation branch failed: {error}"))
    })?;
    let row: Vec<Expr> = schema.iter_names().map(|name| col(name.as_str())).collect();
    let copy = polars_lazy::dsl::int_range(lit(1_i64), len().cast(DataType::Int64) + lit(1_i64), 1, DataType::Int64)
        .over(row)
        .map_err(|error| ExpressionError::EvaluationError(format!("set operation branch failed: {error}")))?;
    Ok(frame.with_column(copy.alias(SET_COPY_COLUMN)))
}

/// One distinct-branch view for a set operation, keeping first-seen row order.
fn distinct_set_branch(frame: LazyFrame) -> Result<LazyFrame> {
    let mut distinct = frame.unique_stable(None, UniqueKeepStrategy::First);
    distinct.collect_schema().map_err(|error| {
        ExpressionError::EvaluationError(format!("set operation branch failed: {error}"))
    })?;
    Ok(distinct)
}

/// Planned UNION inputs plus the temporal error mapping of each branch.
struct UnionBranches {
    left: LazyFrame,
    right: LazyFrame,
    left_requests_temporal_parse: bool,
    right_requests_temporal_parse: bool,
}

/// Stack UNION branches lazily when their schemas match exactly.
///
/// Mismatched schemas keep the eager `vstack` semantics (null-typed columns
/// cast to the left dtype, otherwise the vstack error), so results and error
/// text match a materialized append.
fn plan_union(branches: UnionBranches) -> Result<LazyFrame> {
    let UnionBranches {
        mut left,
        mut right,
        left_requests_temporal_parse,
        right_requests_temporal_parse,
    } = branches;
    let union_error =
        |e: PolarsError| ExpressionError::EvaluationError(format!("UNION failed: {e}"));
    let left_schema = left.collect_schema().map_err(union_error)?;
    let right_schema = right.collect_schema().map_err(union_error)?;
    if left_schema.iter().eq(right_schema.iter()) {
        return concat([left, right], UnionArgs::default()).map_err(union_error);
    }

    let mut combined = left
        .collect_in_memory()
        .map_err(|error| temporal_aware_execution_error(left_requests_temporal_parse, error))?;
    let right_df = right
        .collect_in_memory()
        .map_err(|error| temporal_aware_execution_error(right_requests_temporal_parse, error))?;
    combined.vstack_mut(&right_df).map_err(union_error)?;
    Ok(combined.lazy())
}

/// Pair set-operation branches by position, naming the right branch after the left.
///
/// SQL matches `UNION`/`INTERSECT`/`EXCEPT` columns by position and names the result after
/// the left branch, so `SELECT name FROM a UNION SELECT dept FROM b` is valid. Matching by
/// name instead made that pair fail with vstack's column error, and a join on the left's
/// names could not resolve them at all.
fn align_set_operation_columns(
    mut left: LazyFrame,
    mut right: LazyFrame,
    operation: &str,
) -> Result<(LazyFrame, LazyFrame)> {
    let schema_error = |error: PolarsError| {
        ExpressionError::EvaluationError(format!("{operation} failed: {error}"))
    };
    let left_schema = left.collect_schema().map_err(schema_error)?;
    let mut right_schema = right.collect_schema().map_err(schema_error)?;
    if left_schema.len() != right_schema.len() {
        return Err(ExpressionError::EvaluationError(format!(
            "{operation} branches must have the same number of columns (left {}, right {})",
            left_schema.len(),
            right_schema.len()
        )));
    }
    if left_schema.iter_names().ne(right_schema.iter_names()) {
        let existing: Vec<String> = right_schema
            .iter_names()
            .map(|name| name.as_str().to_string())
            .collect();
        let names: Vec<String> = left_schema
            .iter_names()
            .map(|name| name.as_str().to_string())
            .collect();
        right = right.rename(existing, names, true);
        right_schema = right.collect_schema().map_err(schema_error)?;
    }
    // SQL coerces both branches to a common column type (an integer branch beside a float
    // one becomes float), so a numeric mismatch is not an error. Columns with no common
    // type keep their own dtypes and reach the operator's existing mismatch error.
    let branch_cast = |name: &str, dtype: &DataType, common: DataType| {
        if matches!(common, DataType::Decimal(..)) && matches!(dtype, DataType::Boolean) {
            // Polars refuses Boolean -> Decimal directly; go through Int64.
            col(name).cast(DataType::Int64).cast(common)
        } else {
            col(name).cast(common)
        }
    };
    let mut left_casts: Vec<Expr> = Vec::new();
    let mut right_casts: Vec<Expr> = Vec::new();
    for ((name, left_dtype), (_, right_dtype)) in left_schema.iter().zip(right_schema.iter()) {
        let Some(common) = common_set_operation_dtype(left_dtype, right_dtype) else {
            continue;
        };
        if &common != left_dtype {
            left_casts.push(branch_cast(name.as_str(), left_dtype, common.clone()));
        }
        if &common != right_dtype {
            right_casts.push(branch_cast(name.as_str(), right_dtype, common));
        }
    }
    let left = if left_casts.is_empty() {
        left
    } else {
        left.with_columns(left_casts)
    };
    let right = if right_casts.is_empty() {
        right
    } else {
        right.with_columns(right_casts)
    };
    Ok((left, right))
}

fn align_union_by_name(
    mut left: LazyFrame,
    mut right: LazyFrame,
    operation: &str,
) -> Result<(LazyFrame, LazyFrame)> {
    let schema_error = |error: PolarsError| {
        ExpressionError::EvaluationError(format!("{operation} BY NAME failed: {error}"))
    };
    let left_schema = left.collect_schema().map_err(schema_error)?;
    let right_schema = right.collect_schema().map_err(schema_error)?;
    let mut order: Vec<String> = left_schema.iter_names().map(|name| name.as_str().to_string()).collect();
    for name in right_schema.iter_names() {
        let name = name.as_str();
        if !order.iter().any(|existing| existing == name) {
            order.push(name.to_string());
        }
    }
    let cast_column = |name: &str, dtype: &DataType, common: DataType| {
        if matches!(common, DataType::Decimal(..)) && matches!(dtype, DataType::Boolean) {
            col(name).cast(DataType::Int64).cast(common)
        } else {
            col(name).cast(common)
        }
    };
    let mut left_columns = Vec::with_capacity(order.len());
    let mut right_columns = Vec::with_capacity(order.len());
    for name in &order {
        let left_dtype = left_schema.get(name.as_str());
        let right_dtype = right_schema.get(name.as_str());
        let common = match (left_dtype, right_dtype) {
            (Some(left_dtype), Some(right_dtype)) => common_set_operation_dtype(left_dtype, right_dtype)
                .ok_or_else(|| {
                    ExpressionError::EvaluationError(format!(
                        "{operation} BY NAME column '{name}' has incompatible types: {left_dtype:?} and {right_dtype:?}"
                    ))
                })?,
            (Some(dtype), None) | (None, Some(dtype)) => dtype.clone(),
            (None, None) => {
                return Err(ExpressionError::EvaluationError(format!(
                    "{operation} BY NAME lost column '{name}'"
                )))
            }
        };
        let column = |dtype: Option<&DataType>| match dtype {
            Some(dtype) if dtype != &common => cast_column(name, dtype, common.clone()).alias(name),
            Some(_) => col(name).alias(name),
            None => lit(NULL).cast(common.clone()).alias(name),
        };
        left_columns.push(column(left_dtype));
        right_columns.push(column(right_dtype));
    }
    let left = left.select(left_columns);
    let right = right.select(right_columns);
    Ok((left, right))
}

/// Common type for one set-operation column position, `None` when the branches cannot meet.
fn common_set_operation_dtype(left: &DataType, right: &DataType) -> Option<DataType> {
    if left == right {
        return Some(left.clone());
    }
    if let Some(decimal) = set_operation_decimal_dtype(left, right) {
        return Some(decimal);
    }
    match (left, right) {
        (DataType::Null, other) | (other, DataType::Null) => Some(other.clone()),
        (DataType::Date, DataType::Datetime(unit, time_zone))
        | (DataType::Datetime(unit, time_zone), DataType::Date) => {
            Some(DataType::Datetime(*unit, time_zone.clone()))
        }
        _ if left.is_integer() && right.is_float() => Some(DataType::Float64),
        _ if left.is_float() && right.is_integer() => Some(DataType::Float64),
        (DataType::Float32, DataType::Float64) | (DataType::Float64, DataType::Float32) => {
            Some(DataType::Float64)
        }
        _ if left.is_integer() && right.is_integer() => {
            // Wider integer types promote to Int64. UInt64 values above i64::MAX do not
            // survive that cast, so a UInt64 branch keeps the engine's mismatch error.
            if matches!(left, DataType::UInt64) || matches!(right, DataType::UInt64) {
                None
            } else {
                Some(DataType::Int64)
            }
        }
        _ => None,
    }
}

/// Common type for a DECIMAL branch beside another numeric branch.
///
/// Decimal+decimal widens to the larger scale and enough integer digits (DuckDB's rule);
/// a decimal with an integer keeps its scale and grows by the integer width; a decimal
/// with a float becomes Float64, as DuckDB casts to DOUBLE. Returns `None` at the 38-digit
/// ceiling or for non-numeric pairs, leaving the existing mismatch error.
fn set_operation_decimal_dtype(left: &DataType, right: &DataType) -> Option<DataType> {
    const MAX_PRECISION: usize = 38;
    let integer_digits = |dtype: &DataType| -> Option<usize> {
        Some(match dtype {
            DataType::Int8 | DataType::UInt8 => 3,
            DataType::Int16 | DataType::UInt16 => 5,
            DataType::Int32 | DataType::UInt32 => 10,
            DataType::Int64 => 19,
            DataType::UInt64 => 20,
            DataType::Int128 | DataType::UInt128 => MAX_PRECISION,
            _ => return None,
        })
    };
    match (left, right) {
        (DataType::Decimal(p1, s1), DataType::Decimal(p2, s2)) => {
            let scale = (*s1).max(*s2);
            let integers = (*p1).saturating_sub(*s1).max((*p2).saturating_sub(*s2));
            let precision = integers.saturating_add(scale);
            (precision <= MAX_PRECISION).then_some(DataType::Decimal(precision, scale))
        }
        (DataType::Decimal(precision, scale), other) | (other, DataType::Decimal(precision, scale)) => {
            if other.is_float() {
                return Some(DataType::Float64);
            }
            let digits = if matches!(other, DataType::Boolean) {
                1
            } else {
                integer_digits(other)?
            };
            let precision = (*precision).max(digits.saturating_add(*scale)).min(MAX_PRECISION);
            Some(DataType::Decimal(precision, *scale))
        }
        _ => None,
    }
}

/// Plan INTERSECT / EXCEPT as a join on every output column.
fn plan_set_join(
    mut left: LazyFrame,
    right: LazyFrame,
    join_type: JoinType,
    operation: &str,
) -> Result<LazyFrame> {
    let set_error =
        |e: PolarsError| ExpressionError::EvaluationError(format!("{operation} failed: {e}"));
    let left_schema = left.collect_schema().map_err(set_error)?;
    let join_cols: Vec<Expr> = left_schema
        .iter_names()
        .map(|name| col(name.as_str()))
        .collect();

    let mut joined = left.join(
        right,
        join_cols.clone(),
        join_cols,
        {
            // Set operations compare rows as values: NULL equals NULL, as in SQL.
            let mut args = JoinArgs::new(join_type);
            args.nulls_equal = true;
            // Rows keep the left branch's order; an unpinned hash join may probe
            // either side and emit the right branch's order instead.
            args.maintain_order = MaintainOrderJoin::Left;
            args
        },
    );
    joined.collect_schema().map_err(set_error)?;
    Ok(joined)
}

/// Plan a SetExpr (used recursively for set operations).
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "set execution dispatches through non-const Polars and recursive query APIs"
    )
)]
fn plan_set_expr(
    set_expr: &sqlparser::ast::SetExpr,
    tables: &TableMap,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    match set_expr {
        sqlparser::ast::SetExpr::Select(select) => plan_select(select, tables, depth, now_utc, &[]),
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
            plan_set_operation(op, left, right, set_quantifier, &qf)
        }
        sqlparser::ast::SetExpr::Query(query) => plan_query(query, tables, depth, now_utc),
        sqlparser::ast::SetExpr::Values(values) => plan_values(values, now_utc),
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "unsupported set expression: {set_expr}"
        ))),
    }
}

/// `LIMIT NULL` / `OFFSET NULL`: NULL means the clause is absent, as in PostgreSQL
/// and DuckDB (both return every row, and an offset of zero).
fn eval_optional_limit(expr: &sqlparser::ast::Expr) -> Result<Option<u32>> {
    if matches!(expr, sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null)) {
        return Ok(None);
    }
    eval_literal_u32(expr).map(Some)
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
