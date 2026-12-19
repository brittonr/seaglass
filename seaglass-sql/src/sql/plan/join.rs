/// Functional core: whether an unresolved join key is the unaliased-qualified shape.
///
/// A qualified name such as `input.id` is not resolved when its relation has no alias, so
/// `FROM input JOIN b ON input.id = b.id` failed as if both keys named one relation. Both root
/// names carry a qualifier whose bare column exists on each side in that shape; a genuinely
/// missing column does not.
fn unaliased_qualified_join_hint(
    first: &[PlSmallStr],
    second: &[PlSmallStr],
    left: &Schema,
    right: &Schema,
) -> bool {
    let qualified_column_in_both = |names: &[PlSmallStr]| {
        !names.is_empty()
            && names.iter().all(|name| {
                name.rsplit_once('.').is_some_and(|(_, column)| {
                    left.get(column).is_some() && right.get(column).is_some()
                })
            })
    };
    qualified_column_in_both(first) && qualified_column_in_both(second)
}

/// Apply a JOIN to an existing LazyFrame.
fn apply_join(
    left: LazyFrame,
    join: &sqlparser::ast::Join,
    tables: &TableMap,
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
            apply_join_with_constraint(left, right, constraint, JoinType::Inner, false, now_utc)
        }
        sqlparser::ast::JoinOperator::LeftOuter(constraint) => {
            apply_join_with_constraint(left, right, constraint, JoinType::Left, false, now_utc)
        }
        sqlparser::ast::JoinOperator::RightOuter(constraint) => {
            // A left join with reversed operands preserves the SQL right relation.
            // The swap puts the right relation's columns first, so project the join back
            // into the SQL layout: the left relation's columns (sourced from the swapped
            // join's right side, which Polars suffixes `_right` on a name collision), then
            // the right relation's non-key columns. Reordering by name alone would pick the
            // swapped side's duplicate and read the wrong relation's value.
            let left_names = relation_column_names(&left)?;
            let right_names = relation_column_names(&right)?;
            let using_keys = match constraint {
                sqlparser::ast::JoinConstraint::Using(columns) => {
                    columns.iter().map(|column| column.value.clone()).collect::<Vec<_>>()
                }
                sqlparser::ast::JoinConstraint::Natural => natural_join_columns(&left, &right)?,
                _ => Vec::new(),
            };
            let joined =
                apply_join_with_constraint(right, left, constraint, JoinType::Left, true, now_utc)?;
            project_right_join_columns(joined, &left_names, &right_names, &using_keys)
        }
        sqlparser::ast::JoinOperator::FullOuter(constraint, ..) => {
            apply_join_with_constraint(left, right, constraint, JoinType::Full, false, now_utc)
        }
        sqlparser::ast::JoinOperator::CrossJoin => cross_join_lazy(left, right),
        // `a SEMI JOIN b ON ...` keeps each left row with at least one match (once), and
        // `ANTI JOIN` each left row with none; only left columns remain. Matching runs as
        // an inner join over numbered left rows, so any ON condition works.
        sqlparser::ast::JoinOperator::LeftSemi(constraint) | sqlparser::ast::JoinOperator::LeftAnti(constraint) => {
            const ROW: &str = "__seaglass_semi_join_row";
            let numbered = left.with_row_index(ROW, None);
            let matched = apply_join_with_constraint(numbered.clone(), right, constraint, JoinType::Inner, false, now_utc)?
                .select([col(ROW)]);
            let kind = if matches!(join.join_operator, sqlparser::ast::JoinOperator::LeftSemi(_)) {
                JoinType::Semi
            } else {
                JoinType::Anti
            };
            Ok(numbered.join(matched, [col(ROW)], [col(ROW)], stable_join_args(kind)).drop(cols([ROW])))
        }
        _ => Err(ExpressionError::UnsupportedOperation(format!(
            "unsupported join type: {:?}",
            join.join_operator
        ))),
    }
}

/// Suffix Polars gives a right-side column whose name already exists on the left.
const USING_KEY_SUFFIX: &str = "_right";

/// Column names a relation produces, in its own order.
fn relation_column_names(frame: &LazyFrame) -> Result<Vec<String>> {
    let mut frame = frame.clone();
    let schema = frame.collect_schema().map_err(|error| {
        ExpressionError::EvaluationError(format!("JOIN schema: {error}"))
    })?;
    Ok(schema
        .iter_names()
        .map(|name| name.as_str().to_string())
        .collect())
}

/// A relation-qualified column name without its qualifier.
fn bare_join_name(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(_, bare)| bare)
}

/// Project a swapped (right join runs as a left join with reversed operands) result into
/// the SQL right-join layout: left relation columns first, then right non-key columns.
/// Only a USING key is named once; a name both relations carry keeps the left value and
/// suffixes the right one.
fn project_right_join_columns(
    mut joined: LazyFrame,
    left_names: &[String],
    right_names: &[String],
    using_keys: &[String],
) -> Result<LazyFrame> {
    let schema = joined.collect_schema().map_err(|error| {
        ExpressionError::EvaluationError(format!("JOIN schema: {error}"))
    })?;
    let has = |name: &str| schema.get(name).is_some();
    // An aliased relation keeps `alias.key` internally; USING names the bare key.
    let is_using_key = |name: &str| using_keys.iter().any(|key| bare_join_name(name) == key);
    let mut selection: Vec<(String, String)> = Vec::new();
    for name in left_names {
        if is_using_key(name) && has(bare_join_name(name)) {
            selection.push((bare_join_name(name).to_string(), bare_join_name(name).to_string()));
            continue;
        }
        let suffixed = format!("{name}{USING_KEY_SUFFIX}");
        let source = if right_names.contains(name) && has(&suffixed) {
            suffixed
        } else if has(name) {
            name.clone()
        } else if has(&suffixed) {
            suffixed
        } else {
            continue;
        };
        selection.push((name.clone(), source));
    }
    for name in right_names {
        if is_using_key(name) {
            continue;
        }
        let source = if has(name) {
            name.clone()
        } else if has(bare_join_name(name)) {
            bare_join_name(name).to_string()
        } else {
            continue;
        };
        let output = if left_names.iter().any(|left| left == name) {
            format!("{}{USING_KEY_SUFFIX}", bare_join_name(name))
        } else {
            name.clone()
        };
        selection.push((output, source));
    }
    let projection: Vec<Expr> = selection
        .iter()
        .map(|(output, source)| col(source.as_str()).alias(output.as_str()))
        .collect();
    Ok(joined.select(projection))
}

/// Apply a JOIN with an ON or USING constraint.
fn apply_join_with_constraint(
    left: LazyFrame,
    right: LazyFrame,
    constraint: &sqlparser::ast::JoinConstraint,
    join_type: JoinType,
    reverse_on_keys: bool,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    match constraint {
        sqlparser::ast::JoinConstraint::On(expr) => {
            // Each equality compares keys from opposite input relations. SQL does
            // not prescribe which operand must be written first.
            let left_schema = left.clone().collect_schema().map_err(|error| {
                ExpressionError::EvaluationError(format!("JOIN left schema: {error}"))
            })?;
            let right_schema = right.clone().collect_schema().map_err(|error| {
                ExpressionError::EvaluationError(format!("JOIN right schema: {error}"))
            })?;
            let expr = &qualify_bare_on_names(expr, &left_schema, &right_schema);
            if matches!(join_type, JoinType::Inner | JoinType::Left | JoinType::Full) {
                if let Some(joined) = join_with_residual(
                    (&left, &right),
                    expr,
                    (&left_schema, &right_schema),
                    join_type.clone(),
                    now_utc,
                )? {
                    return Ok(joined);
                }
            }
            let mut left_on = Vec::with_capacity(4);
            let mut right_on = Vec::with_capacity(4);
            extract_join_equalities(expr, &mut left_on, &mut right_on, now_utc)?;
            if left_on.is_empty() {
                return Err(ExpressionError::SyntaxError(
                    "JOIN ON clause must contain at least one equality condition (a = b)"
                        .to_string(),
                ));
            }
            for (first, second) in left_on.iter_mut().zip(right_on.iter_mut()) {
                let first_columns = first.clone().meta().root_names();
                let second_columns = second.clone().meta().root_names();
                let belongs_to = |names: &[PlSmallStr], schema: &Schema| {
                    names.iter().all(|name| schema.get(name.as_str()).is_some())
                };
                let forward = belongs_to(&first_columns, &left_schema)
                    && belongs_to(&second_columns, &right_schema);
                let reversed = belongs_to(&first_columns, &right_schema)
                    && belongs_to(&second_columns, &left_schema);
                if reversed && (!forward || reverse_on_keys) {
                    std::mem::swap(first, second);
                } else if !forward {
                    let alias_hint = if unaliased_qualified_join_hint(
                        &first_columns,
                        &second_columns,
                        &left_schema,
                        &right_schema,
                    ) {
                        "; alias both relations and qualify the keys \
                         (`FROM input AS l JOIN b AS r ON l.id = r.id`)"
                    } else {
                        ""
                    };
                    return Err(ExpressionError::SyntaxError(format!(
                        "JOIN ON equality must compare keys from opposite relations: {expr}{alias_hint}"
                    )));
                }
            }
            Ok(left.join(right, left_on, right_on, stable_join_args(join_type)))
        }
        sqlparser::ast::JoinConstraint::Using(columns) => {
            let names: Vec<String> = columns.iter().map(|c| c.value.clone()).collect();
            // An aliased relation names its key `alias.id`; USING joins on the bare name.
            let left = rename_using_keys(left, &names, "left")?;
            let right = rename_using_keys(right, &names, "right")?;
            let using_exprs: Vec<Expr> = names.iter().map(|name| col(name.as_str())).collect();
            let mut joined = left.join(
                right,
                using_exprs.clone(),
                using_exprs,
                stable_join_args(join_type),
            );
            // SQL names a USING key once. Polars keeps both sides (the right one suffixed),
            // so a right or full join left the unsuffixed key NULL for right-only rows and
            // `SELECT *` carried a duplicate key. Coalesce the pair into the left's name and
            // drop the suffixed copy.
            let schema = joined.collect_schema().map_err(|error| {
                ExpressionError::EvaluationError(format!("JOIN schema: {error}"))
            })?;
            let mut merged_keys = Vec::with_capacity(names.len());
            let mut duplicate_keys = Vec::with_capacity(names.len());
            for name in &names {
                let suffixed = format!("{name}{USING_KEY_SUFFIX}");
                if schema.get(suffixed.as_str()).is_some() {
                    merged_keys.push(
                        coalesce(&[col(name.as_str()), col(suffixed.as_str())]).alias(name.as_str()),
                    );
                    duplicate_keys.push(suffixed);
                }
            }
            if !merged_keys.is_empty() {
                joined = joined.with_columns(merged_keys);
                joined = joined.drop(cols(duplicate_keys));
            }
            Ok(joined)
        }
        sqlparser::ast::JoinConstraint::Natural => {
            // NATURAL is USING over every column name both relations share; with
            // none in common it is a cross join, as in SQL.
            let shared = natural_join_columns(&left, &right)?;
            if shared.is_empty() {
                return cross_join_lazy(left, right);
            }
            let using = sqlparser::ast::JoinConstraint::Using(
                shared.into_iter().map(sqlparser::ast::Ident::new).collect(),
            );
            apply_join_with_constraint(left, right, &using, join_type, reverse_on_keys, now_utc)
        }
        sqlparser::ast::JoinConstraint::None => {
            // Implicit cross join
            cross_join_lazy(left, right)
        }
    }
}

/// Column names, without alias prefixes, that appear exactly once on each side,
/// in the left relation's order.
fn natural_join_columns(left: &LazyFrame, right: &LazyFrame) -> Result<Vec<String>> {
    let bare_names = |frame: &LazyFrame| -> Result<Vec<String>> {
        Ok(relation_column_names(frame)?
            .into_iter()
            .map(|name| name.split_once('.').map_or(name.clone(), |(_, bare)| bare.to_string()))
            .collect())
    };
    let left_names = bare_names(left)?;
    let right_names = bare_names(right)?;
    let once = |names: &[String], name: &String| names.iter().filter(|other| *other == name).count() == 1;
    Ok(left_names
        .iter()
        .filter(|name| once(&left_names, name) && once(&right_names, name))
        .cloned()
        .collect())
}

/// A join whose ON condition is not all key equalities. The equalities that
/// compare one column set from each side become join keys. For an INNER join
/// every other conjunct filters the joined rows (with no keys, a cross join).
/// For a LEFT join (and a RIGHT join, which arrives here swapped) a conjunct
/// reading only the right input filters that input before the join, and one
/// reading only the left input nulls that row's keys (NULL keys never match);
/// a FULL join gates each side's keys the same way. An outer join with no keys,
/// or with a conjunct mixing both sides, goes through `outer_join_from_matches`.
/// `None` when the condition is all key equalities.
fn join_with_residual(
    (left, right): (&LazyFrame, &LazyFrame),
    expr: &sqlparser::ast::Expr,
    (left_schema, right_schema): (&Schema, &Schema),
    join_type: JoinType,
    now_utc: Option<&DateTimeUtc>,
) -> Result<Option<LazyFrame>> {
    fn conjuncts(expr: &sqlparser::ast::Expr, out: &mut Vec<sqlparser::ast::Expr>) {
        match expr {
            sqlparser::ast::Expr::BinaryOp { left, op: sqlparser::ast::BinaryOperator::And, right } => {
                conjuncts(left, out);
                conjuncts(right, out);
            }
            sqlparser::ast::Expr::Nested(inner)
                if matches!(**inner, sqlparser::ast::Expr::BinaryOp { op: sqlparser::ast::BinaryOperator::And, .. }) =>
            {
                conjuncts(inner, out);
            }
            other => out.push(other.clone()),
        }
    }
    let mut parts = Vec::new();
    conjuncts(expr, &mut parts);
    let within = |expr: &Expr, schema: &Schema| {
        let names = expr.clone().meta().root_names();
        !names.is_empty() && names.iter().all(|name| schema.get(name.as_str()).is_some())
    };
    let mut left_on = Vec::new();
    let mut right_on = Vec::new();
    let mut residual = Vec::new();
    for part in parts {
        if let sqlparser::ast::Expr::BinaryOp { left: a, op: sqlparser::ast::BinaryOperator::Eq, right: b } = &part {
            let (a_expr, b_expr) = (translate_statement_expr(a, now_utc)?, translate_statement_expr(b, now_utc)?);
            if within(&a_expr, left_schema) && within(&b_expr, right_schema) {
                left_on.push(a_expr);
                right_on.push(b_expr);
                continue;
            }
            if within(&a_expr, right_schema) && within(&b_expr, left_schema) {
                left_on.push(b_expr);
                right_on.push(a_expr);
                continue;
            }
        }
        let condition = translate_statement_expr(&part, now_utc)?;
        // A condition naming a column neither side has keeps the key-equality
        // path, whose errors explain the alias requirement.
        let resolvable = condition.clone().meta().root_names().iter().all(|name| {
            left_schema.get(name.as_str()).is_some() || right_schema.get(name.as_str()).is_some()
        });
        if !resolvable {
            return Ok(None);
        }
        residual.push(condition);
    }
    if residual.is_empty() {
        return Ok(None);
    }
    if join_type == JoinType::Full {
        // Both sides are preserved: a row failing its own side's condition gets
        // NULL keys, so it matches nothing and appears once with NULLs.
        let (right_conditions, left_conditions): (Vec<Expr>, Vec<Expr>) =
            residual.into_iter().partition(|condition| within(condition, right_schema));
        let mixed = left_conditions.iter().any(|condition| !within(condition, left_schema));
        if left_on.is_empty() || mixed {
            let condition = left_conditions.into_iter().chain(right_conditions).reduce(|a, b| a.and(b));
            return outer_join_from_matches(
                (left, right),
                (left_on, right_on),
                condition,
                (left_schema, right_schema),
                join_type,
            )
            .map(Some);
        }
        let gate = |keys: Vec<Expr>, conditions: Vec<Expr>| match conditions.into_iter().reduce(|a, b| a.and(b)) {
            Some(condition) => keys
                .into_iter()
                .map(|key| when(condition.clone()).then(key).otherwise(lit(NULL)))
                .collect(),
            None => keys,
        };
        let left_on = gate(left_on, left_conditions);
        let right_on = gate(right_on, right_conditions);
        return Ok(Some(left.clone().join(right.clone(), left_on, right_on, stable_join_args(JoinType::Full))));
    }
    if join_type == JoinType::Left {
        // A condition on the joined table filters it before matching. A condition
        // on the preserved table nulls that row's keys: NULL keys never match, so
        // the row appears once with NULLs, as SQL requires.
        let (right_conditions, left_conditions): (Vec<Expr>, Vec<Expr>) =
            residual.into_iter().partition(|condition| within(condition, right_schema));
        let mixed = left_conditions.iter().any(|condition| !within(condition, left_schema));
        if left_on.is_empty() || mixed {
            let condition = left_conditions.into_iter().chain(right_conditions).reduce(|a, b| a.and(b));
            return outer_join_from_matches(
                (left, right),
                (left_on, right_on),
                condition,
                (left_schema, right_schema),
                join_type,
            )
            .map(Some);
        }
        let right = match right_conditions.into_iter().reduce(|a, b| a.and(b)) {
            Some(condition) => right.clone().filter(condition),
            None => right.clone(),
        };
        let left_on = match left_conditions.into_iter().reduce(|a, b| a.and(b)) {
            Some(condition) => left_on
                .into_iter()
                .map(|key| when(condition.clone()).then(key).otherwise(lit(NULL)))
                .collect(),
            None => left_on,
        };
        return Ok(Some(left.clone().join(right, left_on, right_on, stable_join_args(JoinType::Left))));
    }
    let Some(filter) = residual.into_iter().reduce(|a, b| a.and(b)) else {
        return Ok(None);
    };
    let joined = if left_on.is_empty() {
        cross_join_lazy(left.clone(), right.clone())?
    } else {
        left.clone().join(right.clone(), left_on, right_on, stable_join_args(JoinType::Inner))
    };
    Ok(Some(joined.filter(filter)))
}

/// Hidden row positions for `outer_join_from_matches`.
const OUTER_LEFT_ROW: &str = "__seaglass_outer_left_row";
const OUTER_RIGHT_ROW: &str = "__seaglass_outer_right_row";

/// An outer join with any ON condition, built from its definition: the inner
/// join's matched pairs, plus each preserved row no pair used, with NULLs for
/// the other table, in the preserved table's row order (unmatched right rows
/// of a FULL join last).
fn outer_join_from_matches(
    (left, right): (&LazyFrame, &LazyFrame),
    (left_on, right_on): (Vec<Expr>, Vec<Expr>),
    condition: Option<Expr>,
    (left_schema, right_schema): (&Schema, &Schema),
    join_type: JoinType,
) -> Result<LazyFrame> {
    let left_rows = left.clone().with_row_index(OUTER_LEFT_ROW, None);
    let right_rows = right.clone().with_row_index(OUTER_RIGHT_ROW, None);
    let pairs = if left_on.is_empty() {
        cross_join_lazy(left_rows.clone(), right_rows.clone())?
    } else {
        left_rows.clone().join(right_rows.clone(), left_on, right_on, stable_join_args(JoinType::Inner))
    };
    let matched = match condition {
        Some(condition) => pairs.filter(condition),
        None => pairs,
    }
    .cache();
    let mut matched_for_schema = matched.clone();
    let schema = matched_for_schema.collect_schema().map_err(|error| {
        ExpressionError::EvaluationError(format!("JOIN schema: {error}"))
    })?;
    // One unmatched side, padded with typed NULLs to the matched layout.
    let unmatched = |rows: LazyFrame, row: &str, own: &Schema| {
        let used = matched.clone().select([col(row)]);
        let alone = rows.join(used, [col(row)], [col(row)], stable_join_args(JoinType::Anti));
        let layout: Vec<Expr> = schema
            .iter()
            .map(|(name, dtype)| {
                if own.get(name.as_str()).is_some() || name.as_str() == row {
                    col(name.as_str())
                } else {
                    lit(NULL).cast(dtype.clone()).alias(name.as_str())
                }
            })
            .collect();
        alone.select(layout)
    };
    let mut parts = vec![matched.clone(), unmatched(left_rows, OUTER_LEFT_ROW, left_schema)];
    if join_type == JoinType::Full {
        parts.push(unmatched(right_rows, OUTER_RIGHT_ROW, right_schema));
    }
    let combined = concat(parts, UnionArgs { maintain_order: true, ..UnionArgs::default() })
        .map_err(|error| ExpressionError::EvaluationError(format!("JOIN failed: {error}")))?;
    Ok(combined
        .sort(
            [OUTER_LEFT_ROW, OUTER_RIGHT_ROW],
            SortMultipleOptions::default().with_nulls_last(true).with_maintain_order(true),
        )
        .drop(cols([OUTER_LEFT_ROW, OUTER_RIGHT_ROW])))
}

/// Qualify an ON condition's bare names that exist only as `alias.name` on one
/// side (`ON id = oid` between `input i` and `other o`), as the SELECT clauses do.
fn qualify_bare_on_names(
    expr: &sqlparser::ast::Expr,
    left_schema: &Schema,
    right_schema: &Schema,
) -> sqlparser::ast::Expr {
    let names: Vec<String> = left_schema
        .iter_names()
        .chain(right_schema.iter_names())
        .map(|name| name.as_str().to_string())
        .collect();
    let qualifiers: std::collections::HashSet<String> = names
        .iter()
        .filter_map(|name| name.split_once('.').map(|(qualifier, _)| qualifier.to_string()))
        .collect();
    let mut expr = expr.clone();
    let mut resolver = BareColumnResolver::new(&names, &qualifiers, &[]);
    if resolver.has_work() {
        resolver.rewrite(&mut expr, false);
    }
    expr
}

/// Give each USING key its bare name on one side of the join. A relation keeps
/// a column already called `name`; otherwise the one `alias.name` column becomes
/// `name`. SQL then shows the key once, as `name`.
fn rename_using_keys(mut side: LazyFrame, names: &[String], label: &str) -> Result<LazyFrame> {
    let schema = side.collect_schema().map_err(|error| {
        ExpressionError::EvaluationError(format!("JOIN {label} schema: {error}"))
    })?;
    let mut existing = Vec::new();
    let mut renamed = Vec::new();
    for name in names {
        if schema.get(name.as_str()).is_some() {
            continue;
        }
        let qualified: Vec<&str> = schema
            .iter_names()
            .map(PlSmallStr::as_str)
            .filter(|column| column.split_once('.').is_some_and(|(_, bare)| bare == name))
            .collect();
        match qualified.as_slice() {
            [column] => {
                existing.push((*column).to_string());
                renamed.push(name.clone());
            }
            [] => {
                return Err(ExpressionError::EvaluationError(format!(
                    "JOIN USING column '{name}' is not in the {label} relation"
                )));
            }
            _ => {
                return Err(ExpressionError::EvaluationError(format!(
                    "JOIN USING column '{name}' is ambiguous in the {label} relation: {}",
                    qualified.join(", ")
                )));
            }
        }
    }
    if existing.is_empty() {
        return Ok(side);
    }
    Ok(side.rename(existing, renamed, true))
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
/// Most grouping levels `ROLLUP`, `CUBE`, and `GROUPING SETS` may expand to.
const MAX_GROUPING_LEVELS: usize = 64;

fn apply_group_by_and_select(
    lazy: LazyFrame,
    projection: &[sqlparser::ast::SelectItem],
    group_by: &sqlparser::ast::GroupByExpr,
    now_utc: Option<&DateTimeUtc>,
    hidden: &[(String, Expr)],
) -> Result<LazyFrame> {
    match grouping_levels(group_by)? {
        Some(levels) => apply_grouping_levels(lazy, projection, &levels, now_utc, hidden),
        None => {
            let projection: Vec<sqlparser::ast::SelectItem> =
                projection.iter().map(|item| with_grouping_flags(item, &[])).collect();
            apply_plain_group_by_and_select(lazy, &projection, group_by, now_utc, hidden)
        }
    }
}

/// The key list of each grouping level `ROLLUP`, `CUBE`, and `GROUPING SETS`
/// expand to, crossed with each other and prefixed by plain keys, as SQL does:
/// `GROUP BY a, ROLLUP (b)` is `GROUPING SETS ((a, b), (a))`. `None` for a
/// plain GROUP BY.
fn grouping_levels(
    group_by: &sqlparser::ast::GroupByExpr,
) -> Result<Option<Vec<Vec<sqlparser::ast::Expr>>>> {
    let sqlparser::ast::GroupByExpr::Expressions(keys) = group_by else {
        return Ok(None);
    };
    let mut levels: Vec<Vec<sqlparser::ast::Expr>> = vec![Vec::new()];
    let mut expanded = false;
    for key in keys {
        let choices: Vec<Vec<sqlparser::ast::Expr>> = match key {
            sqlparser::ast::Expr::Rollup(sets) => {
                expanded = true;
                (0..=sets.len()).rev().map(|kept| sets.iter().take(kept).flatten().cloned().collect()).collect()
            }
            sqlparser::ast::Expr::Cube(sets) => {
                expanded = true;
                if sets.len() >= MAX_GROUPING_LEVELS.trailing_zeros() as usize {
                    return Err(ExpressionError::UnsupportedOperation(format!(
                        "CUBE has {} sets; at most {} are supported",
                        sets.len(),
                        MAX_GROUPING_LEVELS.trailing_zeros()
                    )));
                }
                // Masks from all sets down to none; the first set is the highest bit,
                // so `CUBE (a, b)` lists (a, b), (a), (b), ().
                let count = sets.len();
                (0..1_usize << count)
                    .rev()
                    .map(|mask| {
                        sets.iter()
                            .enumerate()
                            .filter(|(position, _)| mask & (1 << (count - 1 - position)) != 0)
                            .flat_map(|(_, set)| set.iter().cloned())
                            .collect()
                    })
                    .collect()
            }
            sqlparser::ast::Expr::GroupingSets(sets) => {
                expanded = true;
                sets.clone()
            }
            other => vec![vec![other.clone()]],
        };
        let mut crossed = Vec::with_capacity(levels.len().saturating_mul(choices.len()));
        for level in &levels {
            for choice in &choices {
                let mut keys = level.clone();
                for expr in choice {
                    if !keys.contains(expr) {
                        keys.push(expr.clone());
                    }
                }
                crossed.push(keys);
            }
        }
        if crossed.len() > MAX_GROUPING_LEVELS {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "GROUP BY expands to {} grouping sets; at most {MAX_GROUPING_LEVELS} are supported",
                crossed.len()
            )));
        }
        levels = crossed;
    }
    Ok(expanded.then_some(levels))
}

/// A GROUP BY with several grouping levels is the union of one ordinary GROUP BY
/// per level; a key a level does not group by reads NULL in that level's rows.
/// Every level is cast and renamed, by column position, to the schema of a
/// reference plan that groups by all keys, so the levels stack.
fn apply_grouping_levels(
    lazy: LazyFrame,
    projection: &[sqlparser::ast::SelectItem],
    levels: &[Vec<sqlparser::ast::Expr>],
    now_utc: Option<&DateTimeUtc>,
    hidden: &[(String, Expr)],
) -> Result<LazyFrame> {
    let mut all_keys: Vec<sqlparser::ast::Expr> = Vec::new();
    for key in levels.iter().flatten() {
        if !all_keys.contains(key) {
            all_keys.push(key.clone());
        }
    }
    let reference_projection: Vec<sqlparser::ast::SelectItem> =
        projection.iter().map(|item| with_grouping_flags(item, &[])).collect();
    let schema = apply_plain_group_by_and_select(
        lazy.clone(),
        &reference_projection,
        &sqlparser::ast::GroupByExpr::Expressions(all_keys.clone()),
        now_utc,
        hidden,
    )?
    .collect_schema()
    .map_err(query_execution_error)?;
    let mut planned = Vec::with_capacity(levels.len());
    for keys in levels {
        let dropped: Vec<&sqlparser::ast::Expr> =
            all_keys.iter().filter(|key| !keys.contains(key)).collect();
        let level_projection: Vec<sqlparser::ast::SelectItem> = projection
            .iter()
            .map(|item| null_dropped_key_item(&with_grouping_flags(item, &dropped), &dropped))
            .collect();
        let mut level = apply_plain_group_by_and_select(
            lazy.clone(),
            &level_projection,
            &sqlparser::ast::GroupByExpr::Expressions(keys.clone()),
            now_utc,
            hidden,
        )?;
        let level_schema = level.collect_schema().map_err(query_execution_error)?;
        let aligned: Vec<Expr> = level_schema
            .iter_names()
            .zip(schema.iter())
            .map(|(name, (full_name, dtype))| {
                col(name.as_str()).cast(dtype.clone()).alias(full_name.as_str())
            })
            .collect();
        planned.push(level.select(aligned));
    }
    concat(planned, UnionArgs { maintain_order: true, ..UnionArgs::default() })
        .map_err(query_execution_error)
}

/// Replace `GROUPING(a, b, ...)` with this level's bit mask: bit 1 for each
/// argument the level does not group by, the first argument highest, as in SQL.
fn with_grouping_flags(
    item: &sqlparser::ast::SelectItem,
    dropped: &[&sqlparser::ast::Expr],
) -> sqlparser::ast::SelectItem {
    struct Flags<'d>(&'d [&'d sqlparser::ast::Expr]);
    impl sqlparser::ast::VisitorMut for Flags<'_> {
        type Break = ();
        fn pre_visit_expr(
            &mut self,
            expr: &mut sqlparser::ast::Expr,
        ) -> std::ops::ControlFlow<()> {
            let sqlparser::ast::Expr::Function(function) = expr else {
                return std::ops::ControlFlow::Continue(());
            };
            let function_name = function.name.to_string();
            if !function_name.eq_ignore_ascii_case("grouping")
                && !function_name.eq_ignore_ascii_case("grouping_id")
            {
                return std::ops::ControlFlow::Continue(());
            }
            let mask = function.args.iter().fold(0_u64, |mask, arg| {
                let rolled_up = matches!(
                    arg,
                    sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(key))
                        if self.0.contains(&key)
                );
                mask.saturating_mul(2).saturating_add(u64::from(rolled_up))
            });
            *expr = sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(mask.to_string(), false));
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut item = item.clone();
    if let sqlparser::ast::SelectItem::UnnamedExpr(expr) = &item {
        // Keep the written spelling as the output name once the call is replaced.
        let alias = sqlparser::ast::Ident::new(expr.to_string());
        let mut replaced = expr.clone();
        let _ = sqlparser::ast::VisitMut::visit(&mut replaced, &mut Flags(dropped));
        if &replaced != expr {
            item = sqlparser::ast::SelectItem::ExprWithAlias { expr: replaced, alias };
        }
        return item;
    }
    let _ = sqlparser::ast::VisitMut::visit(&mut item, &mut Flags(dropped));
    item
}

/// In a level that does not group by some keys, those keys read NULL inside
/// each non-aggregate select item (`COALESCE(r, 'All')` becomes `'All'`); the
/// output name stays the written one. Aggregates still read every row.
fn null_dropped_key_item(
    item: &sqlparser::ast::SelectItem,
    dropped: &[&sqlparser::ast::Expr],
) -> sqlparser::ast::SelectItem {
    let (expr, alias) = match item {
        sqlparser::ast::SelectItem::UnnamedExpr(expr) => (expr, None),
        sqlparser::ast::SelectItem::ExprWithAlias { expr, alias } => (expr, Some(alias)),
        _ => return item.clone(),
    };
    if expr_contains_aggregate(expr) {
        return item.clone();
    }
    struct NullKeys<'d>(&'d [&'d sqlparser::ast::Expr]);
    impl sqlparser::ast::VisitorMut for NullKeys<'_> {
        type Break = ();
        fn pre_visit_expr(
            &mut self,
            expr: &mut sqlparser::ast::Expr,
        ) -> std::ops::ControlFlow<()> {
            if self.0.contains(&&*expr) {
                *expr = sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null);
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut replaced = expr.clone();
    let _ = sqlparser::ast::VisitMut::visit(&mut replaced, &mut NullKeys(dropped));
    if &replaced == expr {
        return item.clone();
    }
    // The level's column is renamed to the reference plan's name afterwards, so
    // any unique alias works here.
    let alias = alias.cloned().unwrap_or_else(|| sqlparser::ast::Ident::new(expr.to_string()));
    sqlparser::ast::SelectItem::ExprWithAlias { expr: replaced, alias }
}

fn apply_plain_group_by_and_select(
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
    let (mut items, mut agg_exprs) = classify_grouped_projection(projection, now_utc, &hidden_exprs)?;
    if group_keys.is_empty() {
        // Whole-table aggregation permits aggregates and constants. Row-dependent
        // expressions need a grouping key rather than silently broadcasting.
        if let Some(rendered) = first_group_reference(&items) {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "non-aggregate select item '{rendered}' needs a GROUP BY; without one select items must be aggregates or row-independent constants"
            )));
        }
        // Whole-table aggregation: agg expressions already follow SELECT order.
        return Ok(lazy.select(agg_exprs));
    }

    // `SELECT SUM(n) AS g ... GROUP BY g`: the aggregate's name equals a key's, which
    // the grouped frame cannot hold twice. Compute it under an internal name and give it
    // the alias in the final projection.
    let key_names: Vec<String> = group_keys
        .iter()
        .filter_map(|key| key.clone().meta().output_name().ok().map(|name| name.to_string()))
        .collect();
    let mut shadowed: Vec<(String, String)> = Vec::new();
    let mut aggregate_index = 0;
    for item in &mut items {
        let GroupedProjectionItem::Aggregate { alias } = item else { continue };
        if let Some(name) = alias.as_mut().filter(|name| key_names.contains(name)) {
            let internal = format!("__seaglass_grouped_alias_{aggregate_index}");
            if let Some(expr) = agg_exprs.get_mut(aggregate_index) {
                *expr = expr.clone().alias(internal.as_str());
            }
            shadowed.push((internal.clone(), std::mem::replace(name, internal)));
        }
        aggregate_index += 1;
    }
    let aggregated = lazy.group_by_stable(&group_keys).agg(agg_exprs);
    let restored = restore_grouped_projection_order(aggregated, &group_keys, &items, &marker_names)?;
    if shadowed.is_empty() {
        return Ok(restored);
    }
    let (internal, aliases): (Vec<String>, Vec<String>) = shadowed.into_iter().unzip();
    Ok(restored.rename(internal, aliases, true))
}

/// First select item that is not an aggregate, as the translator renders it.
fn first_group_reference(items: &[GroupedProjectionItem]) -> Option<&str> {
    items.iter().find_map(|item| match item {
        GroupedProjectionItem::GroupReference { sql, .. } => Some(sql.as_str()),
        GroupedProjectionItem::Aggregate { .. } => None,
    })
}
