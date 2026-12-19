// Correlated EXISTS / NOT EXISTS as semi / anti joins.
//
// `WHERE EXISTS (SELECT 1 FROM other o WHERE o.id = i.id AND o.z = 'x')` keeps
// the outer rows that have a match, which is a semi join of the outer relation
// with `SELECT o.id FROM other o WHERE o.z = 'x'` on `i.id = o.id`; NOT EXISTS is
// the anti join. Only top-level WHERE conjuncts are rewritten, and only when
// every outer reference in the subquery is a qualified `outer.col = inner_expr`
// equality; anything else stays in place and fails as a correlated subquery.

/// Output name of the n-th inner correlation key.
const EXISTS_KEY_PREFIX: &str = "__seaglass_exists_key_";

/// One correlated EXISTS turned into a join.
struct ExistsJoin {
    kind: CorrelatedJoinKind,
    /// The subquery without its correlation predicates, selecting the inner keys.
    inner: sqlparser::ast::Query,
    /// Outer side of each correlation equality, in key order.
    outer_keys: Vec<sqlparser::ast::Expr>,
    /// Non-equality correlation predicates (`outer <> inner`), applied after the
    /// equality join. Only EXISTS / NOT EXISTS joins carry them.
    residuals: Vec<Residual>,
}

/// One `outer op inner` correlation comparison other than equality.
struct Residual {
    outer: sqlparser::ast::Expr,
    op: sqlparser::ast::BinaryOperator,
    inner: sqlparser::ast::Expr,
}

/// Output name of the n-th inner residual operand.
const EXISTS_RESIDUAL_PREFIX: &str = "__seaglass_exists_residual_";
/// Row number column used to apply residual predicates.
const EXISTS_ROW_COLUMN: &str = "__seaglass_exists_row";

/// The comparison with its operands swapped (`a < b` is `b > a`).
fn mirrored_comparison(op: &sqlparser::ast::BinaryOperator) -> Option<sqlparser::ast::BinaryOperator> {
    use sqlparser::ast::BinaryOperator as Op;
    Some(match op {
        Op::NotEq => Op::NotEq,
        Op::Lt => Op::Gt,
        Op::LtEq => Op::GtEq,
        Op::Gt => Op::Lt,
        Op::GtEq => Op::LtEq,
        _ => return None,
    })
}

/// How a decorrelated subquery joins the outer relation.
enum CorrelatedJoinKind {
    /// EXISTS / IN: keep outer rows with a match.
    Semi,
    /// NOT EXISTS: keep outer rows without one.
    Anti,
    /// A scalar subquery: a left join adding the value column `value`; COUNT
    /// reads 0, not NULL, for an outer row with no matching inner rows.
    Scalar { value: String, count: bool },
}

/// Names that qualify columns of the relations in a FROM clause.
fn relation_qualifiers(from: &[sqlparser::ast::TableWithJoins]) -> std::collections::HashSet<String> {
    from.iter()
        .flat_map(|item| std::iter::once(&item.relation).chain(item.joins.iter().map(|join| &join.relation)))
        .filter_map(|factor| match factor {
            sqlparser::ast::TableFactor::Table { name, alias, .. } => alias
                .as_ref()
                .map(|alias| alias.name.value.clone())
                .or_else(|| name.0.last().map(|part| part.value.clone())),
            sqlparser::ast::TableFactor::Derived { alias, .. } => {
                alias.as_ref().map(|alias| alias.name.value.clone())
            }
            _ => None,
        })
        .collect()
}

fn split_conjuncts(expr: &sqlparser::ast::Expr, out: &mut Vec<sqlparser::ast::Expr>) {
    match expr {
        sqlparser::ast::Expr::BinaryOp { left, op: sqlparser::ast::BinaryOperator::And, right } => {
            split_conjuncts(left, out);
            split_conjuncts(right, out);
        }
        sqlparser::ast::Expr::Nested(inner) if matches!(**inner, sqlparser::ast::Expr::BinaryOp { op: sqlparser::ast::BinaryOperator::And, .. }) => {
            split_conjuncts(inner, out);
        }
        other => out.push(other.clone()),
    }
}

fn join_conjuncts(conjuncts: Vec<sqlparser::ast::Expr>) -> Option<sqlparser::ast::Expr> {
    conjuncts.into_iter().reduce(|left, right| sqlparser::ast::Expr::BinaryOp {
        left: Box::new(left),
        op: sqlparser::ast::BinaryOperator::And,
        right: Box::new(right),
    })
}

/// Whether `expr` names a column through one of `outer` and not `inner`.
fn reads_outer(
    expr: &sqlparser::ast::Expr,
    outer: &std::collections::HashSet<String>,
    inner: &std::collections::HashSet<String>,
) -> bool {
    struct Scan<'s>(&'s std::collections::HashSet<String>, &'s std::collections::HashSet<String>, bool);
    impl sqlparser::ast::Visitor for Scan<'_> {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if let sqlparser::ast::Expr::CompoundIdentifier(parts) = expr {
                if let [qualifier, _] = parts.as_slice() {
                    if self.0.contains(&qualifier.value) && !self.1.contains(&qualifier.value) {
                        self.2 = true;
                        return std::ops::ControlFlow::Break(());
                    }
                }
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut scan = Scan(outer, inner, false);
    let _ = sqlparser::ast::Visit::visit(expr, &mut scan);
    scan.2
}

/// Turn one WHERE conjunct into a join when it is a correlated EXISTS of the
/// supported shape.
fn exists_join(
    conjunct: &sqlparser::ast::Expr,
    outer: &std::collections::HashSet<String>,
) -> Option<ExistsJoin> {
    // `x IN (SELECT y ...)` is EXISTS with the extra pair `x = y`. NOT IN is not
    // an anti join when the subquery returns NULL, so it stays unsupported.
    let mut membership: Option<sqlparser::ast::Expr> = None;
    let (subquery, anti) = match conjunct {
        sqlparser::ast::Expr::Exists { subquery, negated } => (subquery, *negated),
        sqlparser::ast::Expr::InSubquery { expr, subquery, negated: false } => {
            membership = Some((**expr).clone());
            (subquery, false)
        }
        sqlparser::ast::Expr::UnaryOp { op: sqlparser::ast::UnaryOperator::Not, expr } => {
            match &**expr {
                sqlparser::ast::Expr::Exists { subquery, negated } => (subquery, !*negated),
                sqlparser::ast::Expr::Nested(inner) => match &**inner {
                    sqlparser::ast::Expr::Exists { subquery, negated } => (subquery, !*negated),
                    _ => return None,
                },
                _ => return None,
            }
        }
        _ => return None,
    };
    let sqlparser::ast::SetExpr::Select(select) = subquery.body.as_ref() else {
        return None;
    };
    if subquery.with.is_some()
        || subquery.limit.is_some()
        || subquery.offset.is_some()
        || subquery.fetch.is_some()
        || select.having.is_some()
        || query_has_group_by(&select.group_by)
        || projection_has_aggregates(&select.projection)
    {
        return None;
    }
    let membership_inner = match (&membership, select.projection.as_slice()) {
        (None, _) => None,
        (
            Some(_),
            [sqlparser::ast::SelectItem::UnnamedExpr(expr)
            | sqlparser::ast::SelectItem::ExprWithAlias { expr, .. }],
        ) => Some(expr.clone()),
        (Some(_), _) => return None,
    };
    // An uncorrelated `x IN (SELECT y ...)` is a semi join on `x = y` alone; planning
    // it as a join avoids turning a large result into a literal IN list.
    let inner_qualifiers = relation_qualifiers(&select.from);
    let uncorrelated_membership = membership.is_some()
        && select.selection.as_ref().is_none_or(|selection| !reads_outer(selection, outer, &inner_qualifiers));
    let (mut outer_keys, mut inner_keys, remaining, residuals) = if uncorrelated_membership {
        let mut conjuncts = Vec::new();
        if let Some(selection) = &select.selection {
            split_conjuncts(selection, &mut conjuncts);
        }
        (Vec::new(), Vec::new(), conjuncts, Vec::new())
    } else {
        split_correlation(select, outer)?
    };
    if let (Some(outer_expr), Some(inner_expr)) = (membership, membership_inner) {
        outer_keys.push(outer_expr);
        inner_keys.push(inner_expr);
    }
    let mut inner_select = select.as_ref().clone();
    inner_select.selection = join_conjuncts(remaining);
    inner_select.distinct = None;
    inner_select.projection = inner_keys
        .into_iter()
        .enumerate()
        .map(|(index, expr)| sqlparser::ast::SelectItem::ExprWithAlias {
            expr,
            alias: sqlparser::ast::Ident::new(format!("{EXISTS_KEY_PREFIX}{index}")),
        })
        .chain(residuals.iter().enumerate().map(|(index, residual)| sqlparser::ast::SelectItem::ExprWithAlias {
            expr: residual.inner.clone(),
            alias: sqlparser::ast::Ident::new(format!("{EXISTS_RESIDUAL_PREFIX}{index}")),
        }))
        .collect();
    let mut inner_query = subquery.as_ref().clone();
    inner_query.order_by = Vec::new();
    inner_query.body = Box::new(sqlparser::ast::SetExpr::Select(Box::new(inner_select)));
    let kind = if anti { CorrelatedJoinKind::Anti } else { CorrelatedJoinKind::Semi };
    Some(ExistsJoin { kind, inner: inner_query, outer_keys, residuals })
}

/// Split a subquery's WHERE into `outer = inner` correlation pairs and the
/// predicates that read only inner columns, plus `outer <> inner`-style
/// comparisons. `None` when it reads the outer row any other way, or has no
/// equality pair (an uncorrelated subquery is planned once).
#[allow(clippy::type_complexity)]
fn split_correlation(
    select: &sqlparser::ast::Select,
    outer: &std::collections::HashSet<String>,
) -> Option<(Vec<sqlparser::ast::Expr>, Vec<sqlparser::ast::Expr>, Vec<sqlparser::ast::Expr>, Vec<Residual>)> {
    let inner = relation_qualifiers(&select.from);
    let mut conjuncts = Vec::new();
    if let Some(selection) = &select.selection {
        split_conjuncts(selection, &mut conjuncts);
    }
    let mut outer_keys = Vec::new();
    let mut inner_keys = Vec::new();
    let mut remaining = Vec::new();
    let mut residuals = Vec::new();
    for predicate in conjuncts {
        if !reads_outer(&predicate, outer, &inner) {
            remaining.push(predicate);
            continue;
        }
        let sqlparser::ast::Expr::BinaryOp { left, op, right } = &predicate else {
            return None;
        };
        let (left_outer, right_outer) = (reads_outer(left, outer, &inner), reads_outer(right, outer, &inner));
        if *op != sqlparser::ast::BinaryOperator::Eq {
            let mirrored = mirrored_comparison(op)?;
            // The inner side must not read the outer row either.
            match (left_outer, right_outer) {
                (true, false) => residuals.push(Residual { outer: (**left).clone(), op: op.clone(), inner: (**right).clone() }),
                (false, true) => residuals.push(Residual { outer: (**right).clone(), op: mirrored, inner: (**left).clone() }),
                _ => return None,
            }
            continue;
        }
        match (left_outer, right_outer) {
            (true, false) => {
                outer_keys.push((**left).clone());
                inner_keys.push((**right).clone());
            }
            (false, true) => {
                outer_keys.push((**right).clone());
                inner_keys.push((**left).clone());
            }
            _ => return None,
        }
    }
    if outer_keys.is_empty() {
        // Uncorrelated: the planner evaluates it once instead.
        return None;
    }
    Some((outer_keys, inner_keys, remaining, residuals))
}

/// Pull correlated EXISTS conjuncts out of the WHERE clause.
fn extract_correlated_exists(
    select: &sqlparser::ast::Select,
) -> Option<(sqlparser::ast::Select, Vec<ExistsJoin>)> {
    let (select, mut joins) = match extract_correlated_conjuncts(select) {
        Some((select, joins)) => (select, joins),
        None => (select.clone(), Vec::new()),
    };
    let select = extract_correlated_scalars(&select, &mut joins).unwrap_or(select);
    (!joins.is_empty()).then_some((select, joins))
}

/// Pull correlated EXISTS / IN conjuncts out of the WHERE clause.
fn extract_correlated_conjuncts(
    select: &sqlparser::ast::Select,
) -> Option<(sqlparser::ast::Select, Vec<ExistsJoin>)> {
    let selection = select.selection.as_ref()?;
    let outer = relation_qualifiers(&select.from);
    let mut conjuncts = Vec::new();
    split_conjuncts(selection, &mut conjuncts);
    let mut joins = Vec::new();
    let mut kept = Vec::new();
    for conjunct in conjuncts {
        match exists_join(&conjunct, &outer) {
            Some(join) => joins.push(join),
            None => kept.push(conjunct),
        }
    }
    if joins.is_empty() {
        return None;
    }
    let mut select = select.clone();
    select.selection = join_conjuncts(kept);
    Some((select, joins))
}

/// Apply the extracted joins of one phase: scalar joins (`scalars`) add columns
/// that WHERE reads, so they run before it; EXISTS / IN joins only drop rows and
/// run after WHERE, which keeps WHERE's join predicates next to a comma FROM's
/// cross join where Polars can turn them into equi joins.
fn apply_exists_joins(
    mut lazy: LazyFrame,
    joins: &[ExistsJoin],
    scalars: bool,
    tables: &TableMap,
    depth: u32,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    if joins.is_empty() {
        return Ok(lazy);
    }
    // Outer keys may name a column without its alias (`fav IN (...)`).
    let schema = lazy.collect_schema().map_err(query_execution_error)?;
    let empty = Schema::default();
    for (number, join) in joins.iter().enumerate() {
        if matches!(join.kind, CorrelatedJoinKind::Scalar { .. }) != scalars {
            continue;
        }
        let inner = plan_query(&join.inner, tables, depth.saturating_add(1), now_utc)?;
        let outer_keys = join
            .outer_keys
            .iter()
            .map(|expr| translate_statement_expr(&qualify_bare_on_names(expr, &schema, &empty), now_utc))
            .collect::<Result<Vec<_>>>()?;
        // Distinct key names per join, so several joins keep separate columns.
        let key_names: Vec<String> = (0..outer_keys.len())
            .map(|index| format!("{EXISTS_KEY_PREFIX}{number}_{index}"))
            .collect();
        let renamed: Vec<String> = (0..outer_keys.len())
            .map(|index| format!("{EXISTS_KEY_PREFIX}{index}"))
            .collect();
        let inner = inner.rename(renamed, key_names.clone(), true);
        let inner_keys: Vec<Expr> = key_names.iter().map(|name| col(name.as_str())).collect();
        if !join.residuals.is_empty() {
            lazy = apply_residual_join(lazy, inner, join, outer_keys, inner_keys, &schema, now_utc)?;
            continue;
        }
        lazy = match &join.kind {
            CorrelatedJoinKind::Semi => {
                lazy.join(inner, outer_keys, inner_keys, stable_join_args(JoinType::Semi))
            }
            CorrelatedJoinKind::Anti => {
                lazy.join(inner, outer_keys, inner_keys, stable_join_args(JoinType::Anti))
            }
            CorrelatedJoinKind::Scalar { value, count } => {
                let joined = lazy
                    .join(inner, outer_keys, inner_keys, stable_join_args(JoinType::Left))
                    .drop(cols(key_names));
                if *count {
                    joined.with_column(col(value.as_str()).fill_null(lit(0_i64)))
                } else {
                    joined
                }
            }
        };
    }
    Ok(lazy)
}

/// EXISTS / NOT EXISTS with non-equality correlation: inner-join the outer rows
/// (numbered) on the equality keys, keep pairs passing every residual
/// comparison, then semi / anti join the outer rows on the surviving numbers.
fn apply_residual_join(
    lazy: LazyFrame,
    inner: LazyFrame,
    join: &ExistsJoin,
    outer_keys: Vec<Expr>,
    inner_keys: Vec<Expr>,
    schema: &Schema,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    let empty = Schema::default();
    let numbered = lazy.with_row_index(EXISTS_ROW_COLUMN, None);
    let outer_names: Vec<String> =
        (0..join.residuals.len()).map(|index| format!("{EXISTS_RESIDUAL_PREFIX}outer_{index}")).collect();
    let mut probe_columns = vec![col(EXISTS_ROW_COLUMN)];
    probe_columns.extend(outer_keys.iter().zip(&inner_keys).map(|(outer, inner)| {
        let name = inner.clone().meta().output_name().map(|name| name.to_string()).unwrap_or_default();
        outer.clone().alias(name)
    }));
    let mut condition: Option<Expr> = None;
    for (index, residual) in join.residuals.iter().enumerate() {
        let outer_value = translate_statement_expr(&qualify_bare_on_names(&residual.outer, schema, &empty), now_utc)?;
        probe_columns.push(outer_value.alias(outer_names[index].as_str()));
        let left = col(outer_names[index].as_str());
        let right = col(format!("{EXISTS_RESIDUAL_PREFIX}{index}"));
        let comparison = match residual.op {
            sqlparser::ast::BinaryOperator::NotEq => left.neq(right),
            sqlparser::ast::BinaryOperator::Lt => left.lt(right),
            sqlparser::ast::BinaryOperator::LtEq => left.lt_eq(right),
            sqlparser::ast::BinaryOperator::Gt => left.gt(right),
            _ => left.gt_eq(right),
        };
        condition = Some(match condition {
            Some(previous) => previous.and(comparison),
            None => comparison,
        });
    }
    let probe = numbered.clone().select(probe_columns);
    let mut matches = probe.join(inner, inner_keys.clone(), inner_keys, stable_join_args(JoinType::Inner));
    if let Some(condition) = condition {
        matches = matches.filter(condition);
    }
    let matches = matches.select([col(EXISTS_ROW_COLUMN)]);
    let kind = match join.kind {
        CorrelatedJoinKind::Anti => JoinType::Anti,
        _ => JoinType::Semi,
    };
    Ok(numbered
        .join(matches, [col(EXISTS_ROW_COLUMN)], [col(EXISTS_ROW_COLUMN)], stable_join_args(kind))
        .drop(cols([EXISTS_ROW_COLUMN])))
}

/// A correlated scalar subquery the planner can join: one aggregate select
/// item (so one value per correlation key) over a plain FROM.
fn scalar_join(
    subquery: &sqlparser::ast::Query,
    outer: &std::collections::HashSet<String>,
    value: String,
) -> Option<ExistsJoin> {
    let sqlparser::ast::SetExpr::Select(select) = subquery.body.as_ref() else {
        return None;
    };
    if subquery.with.is_some()
        || subquery.limit.is_some()
        || subquery.offset.is_some()
        || subquery.fetch.is_some()
        || select.having.is_some()
        || select.distinct.is_some()
        || query_has_group_by(&select.group_by)
    {
        return None;
    }
    let [sqlparser::ast::SelectItem::UnnamedExpr(item) | sqlparser::ast::SelectItem::ExprWithAlias { expr: item, .. }] =
        select.projection.as_slice()
    else {
        return None;
    };
    if !expr_contains_aggregate(item) {
        return None;
    }
    // COUNT over no rows is 0; that is right only when COUNT is the whole item
    // (`COUNT(*) + 1` would need 1). Other aggregates over no rows are NULL.
    let is_count = |expr: &sqlparser::ast::Expr| {
        matches!(expr, sqlparser::ast::Expr::Function(function)
            if function.name.to_string().eq_ignore_ascii_case("count"))
    };
    let count = is_count(item);
    if !count && item.to_string().to_ascii_lowercase().contains("count(") {
        return None;
    }
    let (outer_keys, inner_keys, remaining, residuals) = split_correlation(select, outer)?;
    if !residuals.is_empty() {
        return None;
    }
    let mut inner_select = select.as_ref().clone();
    inner_select.selection = join_conjuncts(remaining);
    inner_select.group_by = sqlparser::ast::GroupByExpr::Expressions(inner_keys.clone());
    inner_select.projection = inner_keys
        .into_iter()
        .enumerate()
        .map(|(index, expr)| sqlparser::ast::SelectItem::ExprWithAlias {
            expr,
            alias: sqlparser::ast::Ident::new(format!("{EXISTS_KEY_PREFIX}{index}")),
        })
        .chain(std::iter::once(sqlparser::ast::SelectItem::ExprWithAlias {
            expr: item.clone(),
            alias: sqlparser::ast::Ident::new(value.clone()),
        }))
        .collect();
    let mut inner_query = subquery.clone();
    inner_query.order_by = Vec::new();
    inner_query.body = Box::new(sqlparser::ast::SetExpr::Select(Box::new(inner_select)));
    Some(ExistsJoin {
        kind: CorrelatedJoinKind::Scalar { value, count },
        inner: inner_query,
        outer_keys,
        residuals: Vec::new(),
    })
}

/// Replace correlated scalar subqueries in the SELECT list and WHERE clause
/// with columns that a left join supplies; `*` skips those helper columns. Queries with
/// grouping keep their subqueries, which then fail as correlated.
fn extract_correlated_scalars(
    select: &sqlparser::ast::Select,
    joins: &mut Vec<ExistsJoin>,
) -> Option<sqlparser::ast::Select> {
    let grouped = query_has_group_by(&select.group_by) || projection_has_aggregates(&select.projection);
    struct Scalars<'j> {
        outer: std::collections::HashSet<String>,
        joins: &'j mut Vec<ExistsJoin>,
        replaced: bool,
    }
    impl sqlparser::ast::VisitorMut for Scalars<'_> {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &mut sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if let sqlparser::ast::Expr::Subquery(subquery) = expr {
                let value = format!("__seaglass_scalar_subquery_{}", self.joins.len());
                if let Some(join) = scalar_join(subquery, &self.outer, value.clone()) {
                    self.joins.push(join);
                    self.replaced = true;
                    *expr = sqlparser::ast::Expr::Identifier(sqlparser::ast::Ident::new(value));
                }
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut select = select.clone();
    let mut scalars = Scalars { outer: relation_qualifiers(&select.from), joins, replaced: false };
    // WHERE runs before grouping, so its subqueries can be joined even when the
    // query aggregates; SELECT items of a grouped query keep theirs.
    let projection_items: &mut [sqlparser::ast::SelectItem] = if grouped { &mut [] } else { &mut select.projection };
    // A replaced SELECT item keeps its written text as the output name.
    for item in projection_items {
        if let sqlparser::ast::SelectItem::UnnamedExpr(expr) = item {
            let alias = sqlparser::ast::Ident::new(expr.to_string());
            let mut rewritten = expr.clone();
            let _ = sqlparser::ast::VisitMut::visit(&mut rewritten, &mut scalars);
            if &rewritten != expr {
                *item = sqlparser::ast::SelectItem::ExprWithAlias { expr: rewritten, alias };
            }
        } else {
            let _ = sqlparser::ast::VisitMut::visit(item, &mut scalars);
        }
    }
    let _ = sqlparser::ast::VisitMut::visit(&mut select.selection, &mut scalars);
    scalars.replaced.then_some(select)
}

/// Columns of each plain table in a FROM clause, keyed by the qualifier that names it.
fn relation_columns(
    from: &[sqlparser::ast::TableWithJoins],
    tables: &TableMap,
) -> Vec<(String, std::collections::HashSet<String>)> {
    from.iter()
        .flat_map(|item| std::iter::once(&item.relation).chain(item.joins.iter().map(|join| &join.relation)))
        .filter_map(|factor| {
            let sqlparser::ast::TableFactor::Table { name, alias, .. } = factor else { return None };
            let table = name.0.last()?.value.clone();
            let qualifier = alias.as_ref().map_or_else(|| table.clone(), |alias| alias.name.value.clone());
            let mut lazy = tables.get(&table.to_lowercase()).or_else(|| tables.get(&table))?.clone();
            let schema = lazy.collect_schema().ok()?;
            Some((qualifier, schema.iter_names().map(|column| column.to_string()).collect()))
        })
        .collect()
}

/// Qualify the bare outer-column references in this SELECT's subqueries, as SQL
/// scoping resolves them: a name that no table inside the subquery has, and exactly
/// one table of this FROM has, becomes `outer_table.column`, so the decorrelation
/// below recognizes `WHERE o_custkey = c_custkey` as a correlation. Names inside
/// deeper subqueries are left for their own level. `None` when nothing changes.
fn qualify_outer_references(select: &sqlparser::ast::Select, tables: &TableMap) -> Option<sqlparser::ast::Select> {
    let outer = relation_columns(&select.from, tables);
    if outer.is_empty() {
        return None;
    }
    fn holds_query(expr: &sqlparser::ast::Expr) -> bool {
        matches!(
            expr,
            sqlparser::ast::Expr::Exists { .. } | sqlparser::ast::Expr::InSubquery { .. } | sqlparser::ast::Expr::Subquery(_)
        )
    }
    fn subquery_of(expr: &mut sqlparser::ast::Expr) -> Option<&mut sqlparser::ast::Query> {
        match expr {
            sqlparser::ast::Expr::Exists { subquery, .. }
            | sqlparser::ast::Expr::InSubquery { subquery, .. }
            | sqlparser::ast::Expr::Subquery(subquery) => Some(subquery),
            _ => None,
        }
    }
    struct Qualify<'o> {
        outer: &'o [(String, std::collections::HashSet<String>)],
        inner: std::collections::HashSet<String>,
        depth: usize,
        changed: bool,
    }
    impl sqlparser::ast::VisitorMut for Qualify<'_> {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &mut sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if holds_query(expr) {
                self.depth += 1;
                return std::ops::ControlFlow::Continue(());
            }
            if self.depth > 0 {
                return std::ops::ControlFlow::Continue(());
            }
            let sqlparser::ast::Expr::Identifier(ident) = expr else { return std::ops::ControlFlow::Continue(()) };
            if self.inner.contains(&ident.value) {
                return std::ops::ControlFlow::Continue(());
            }
            let mut owners = self.outer.iter().filter(|(_, columns)| columns.contains(&ident.value));
            if let (Some((qualifier, _)), None) = (owners.next(), owners.next()) {
                *expr = sqlparser::ast::Expr::CompoundIdentifier(vec![sqlparser::ast::Ident::new(qualifier.clone()), ident.clone()]);
                self.changed = true;
            }
            std::ops::ControlFlow::Continue(())
        }
        fn post_visit_expr(&mut self, expr: &mut sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if holds_query(expr) {
                self.depth = self.depth.saturating_sub(1);
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut rewritten = select.clone();
    let mut changed = false;
    let mut qualify_subquery = |query: &mut sqlparser::ast::Query| {
        let sqlparser::ast::SetExpr::Select(inner_select) = query.body.as_mut() else { return };
        let inner: std::collections::HashSet<String> =
            relation_columns(&inner_select.from, tables).into_iter().flat_map(|(_, columns)| columns).collect();
        // Only a FROM of known tables lets us tell outer names from inner ones.
        if inner.is_empty() {
            return;
        }
        let Some(selection) = inner_select.selection.as_mut() else { return };
        let mut visitor = Qualify { outer: &outer, inner, depth: 0, changed: false };
        let _ = sqlparser::ast::VisitMut::visit(selection, &mut visitor);
        changed |= visitor.changed;
    };
    struct Subqueries<'f>(&'f mut dyn FnMut(&mut sqlparser::ast::Query), usize);
    impl sqlparser::ast::VisitorMut for Subqueries<'_> {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &mut sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if holds_query(expr) {
                // Direct children of this SELECT only.
                if self.1 == 0 {
                    if let Some(query) = subquery_of(expr) {
                        (self.0)(query);
                    }
                }
                self.1 += 1;
            }
            std::ops::ControlFlow::Continue(())
        }
        fn post_visit_expr(&mut self, expr: &mut sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if holds_query(expr) {
                self.1 = self.1.saturating_sub(1);
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut walker = Subqueries(&mut qualify_subquery, 0);
    if let Some(selection) = rewritten.selection.as_mut() {
        let _ = sqlparser::ast::VisitMut::visit(selection, &mut walker);
    }
    for item in &mut rewritten.projection {
        if let sqlparser::ast::SelectItem::UnnamedExpr(expr) | sqlparser::ast::SelectItem::ExprWithAlias { expr, .. } = item {
            let _ = sqlparser::ast::VisitMut::visit(expr, &mut walker);
        }
    }
    changed.then_some(rewritten)
}
