// Bare column names over aliased relations.
//
// `alias_relation` renames every column of an aliased table or derived table to
// `alias.col`, so `SELECT id FROM input t` would look up a column `id` that no
// longer exists. Standard SQL resolves an unqualified name against every
// relation in FROM; this pass rewrites such a name to the qualified form when
// exactly one FROM column ends in `.name` and no column is called `name`.
// Ambiguous names (`id` after `JOIN ... ON i.id = o.id`) are refused with the
// candidate qualified names instead of picking a side.

/// Unqualified-name lookup over the FROM relation's column names.
struct BareColumnResolver {
    /// Bare name -> every qualifier that carries it.
    qualified: HashMap<String, Vec<String>>,
    /// First bare name that matched more than one qualifier, if any.
    ambiguous_used: Option<String>,
    /// Names that resolve as written (unaliased tables, lateral view outputs).
    direct: std::collections::HashSet<String>,
    /// SELECT-list aliases; ORDER BY, HAVING, GROUP BY, and QUALIFY may name them.
    output_aliases: std::collections::HashSet<String>,
    honor_output_aliases: bool,
    /// Subquery nesting under the clause being rewritten; inner names keep their own scope.
    query_depth: u32,
}

impl BareColumnResolver {
    fn new(
        schema_names: &[String],
        relation_aliases: &std::collections::HashSet<String>,
        projection: &[sqlparser::ast::SelectItem],
    ) -> Self {
        let mut qualified: HashMap<String, Vec<String>> = HashMap::new();
        let mut direct = std::collections::HashSet::new();
        for name in schema_names {
            match name.split_once('.') {
                Some((qualifier, bare)) if relation_aliases.contains(qualifier) => {
                    qualified
                        .entry(bare.to_string())
                        .or_default()
                        .push(qualifier.to_string());
                }
                _ => {
                    direct.insert(name.clone());
                }
            }
        }
        let output_aliases = projection
            .iter()
            .filter_map(|item| match item {
                sqlparser::ast::SelectItem::ExprWithAlias { alias, .. } => {
                    Some(alias.value.clone())
                }
                _ => None,
            })
            .collect();
        Self {
            qualified,
            ambiguous_used: None,
            direct,
            output_aliases,
            honor_output_aliases: false,
            query_depth: 0,
        }
    }

    fn has_work(&self) -> bool {
        !self.qualified.is_empty()
    }

    fn qualifier_for(&mut self, name: &str) -> Option<&str> {
        if self.direct.contains(name)
            || (self.honor_output_aliases && self.output_aliases.contains(name))
        {
            return None;
        }
        let qualifiers = self.qualified.get(name)?;
        match qualifiers.as_slice() {
            [qualifier] => Some(qualifier.as_str()),
            _ => {
                if self.ambiguous_used.is_none() {
                    self.ambiguous_used = Some(name.to_string());
                }
                None
            }
        }
    }

    fn ambiguous_error(&self) -> Option<ExpressionError> {
        let name = self.ambiguous_used.as_ref()?;
        let qualifiers = self.qualified.get(name)?;
        let candidates: Vec<String> = qualifiers
            .iter()
            .map(|qualifier| format!("{qualifier}.{name}"))
            .collect();
        Some(ExpressionError::UnsupportedOperation(format!(
            "Ambiguous column reference '{name}'; qualify it ({})",
            candidates.join(" or ")
        )))
    }

    fn rewrite<T: sqlparser::ast::VisitMut>(&mut self, node: &mut T, honor_output_aliases: bool) {
        self.honor_output_aliases = honor_output_aliases;
        let _ = node.visit(self);
    }
}

impl sqlparser::ast::VisitorMut for BareColumnResolver {
    type Break = ();

    fn pre_visit_expr(
        &mut self,
        expr: &mut sqlparser::ast::Expr,
    ) -> std::ops::ControlFlow<Self::Break> {
        if is_subquery_expr(expr) {
            self.query_depth = self.query_depth.saturating_add(1);
        } else if self.query_depth == 0 {
            if let sqlparser::ast::Expr::Identifier(ident) = expr {
                if let Some(qualifier) = self.qualifier_for(&ident.value) {
                    *expr = sqlparser::ast::Expr::CompoundIdentifier(vec![
                        sqlparser::ast::Ident::new(qualifier),
                        ident.clone(),
                    ]);
                }
            }
        }
        std::ops::ControlFlow::Continue(())
    }

    fn post_visit_expr(
        &mut self,
        expr: &mut sqlparser::ast::Expr,
    ) -> std::ops::ControlFlow<Self::Break> {
        if is_subquery_expr(expr) {
            self.query_depth = self.query_depth.saturating_sub(1);
        }
        std::ops::ControlFlow::Continue(())
    }
}

/// Expressions that open a nested query scope with its own FROM.
const fn is_subquery_expr(expr: &sqlparser::ast::Expr) -> bool {
    matches!(
        expr,
        sqlparser::ast::Expr::Subquery(_)
            | sqlparser::ast::Expr::InSubquery { .. }
            | sqlparser::ast::Expr::Exists { .. }
            | sqlparser::ast::Expr::ArraySubquery(_)
    )
}

/// Aliases that `alias_relation` prefixed onto FROM columns.
fn from_relation_aliases(from: &[sqlparser::ast::TableWithJoins]) -> std::collections::HashSet<String> {
    let alias_of = |factor: &sqlparser::ast::TableFactor| match factor {
        sqlparser::ast::TableFactor::Table { alias, .. }
        | sqlparser::ast::TableFactor::Derived { alias, .. } => {
            alias.as_ref().map(|alias| alias.name.value.clone())
        }
        _ => None,
    };
    from.iter()
        .flat_map(|item| {
            std::iter::once(&item.relation).chain(item.joins.iter().map(|join| &join.relation))
        })
        .filter_map(alias_of)
        .collect()
}

/// Qualify bare column names in `select` and `order_by` against the FROM
/// relation. Returns `None` when nothing in FROM is aliased.
fn resolve_bare_columns(
    lazy: &mut LazyFrame,
    select: &sqlparser::ast::Select,
    order_by: &[sqlparser::ast::OrderByExpr],
) -> Result<Option<(sqlparser::ast::Select, Vec<sqlparser::ast::OrderByExpr>)>> {
    let relation_aliases = from_relation_aliases(&select.from);
    if relation_aliases.is_empty() {
        return Ok(None);
    }
    let schema_names: Vec<String> = lazy
        .collect_schema()
        .map_err(query_execution_error)?
        .iter_names()
        .map(|name| name.as_str().to_string())
        .collect();
    let mut resolver = BareColumnResolver::new(&schema_names, &relation_aliases, &select.projection);
    if !resolver.has_work() {
        return Ok(None);
    }

    let mut select = select.clone();
    let mut order_by = order_by.to_vec();
    // WHERE and the SELECT list see only FROM columns. A bare projected name keeps
    // its spelling as the output column (`SELECT name` publishes `name`).
    for item in &mut select.projection {
        if let sqlparser::ast::SelectItem::UnnamedExpr(sqlparser::ast::Expr::Identifier(ident)) = item {
            if resolver.qualifier_for(&ident.value).is_some() {
                let alias = ident.clone();
                let expr = sqlparser::ast::Expr::Identifier(ident.clone());
                *item = sqlparser::ast::SelectItem::ExprWithAlias { expr, alias };
            }
        }
    }
    // GROUP BY runs before the projection, so only an alias the query wrote may
    // shadow a FROM column there.
    resolver.rewrite(&mut select.group_by, true);
    // Later clauses see the projected names, including the ones kept above.
    for item in &select.projection {
        if let sqlparser::ast::SelectItem::ExprWithAlias { alias, .. } = item {
            resolver.output_aliases.insert(alias.value.clone());
        }
    }
    resolver.rewrite(&mut select.projection, false);
    resolver.rewrite(&mut select.selection, false);
    if let Some(sqlparser::ast::Distinct::On(expressions)) = &mut select.distinct {
        resolver.rewrite(expressions, false);
    }
    // These clauses may also name a SELECT alias, which wins over a FROM column.
    resolver.rewrite(&mut select.having, true);
    resolver.rewrite(&mut select.qualify, true);
    resolver.rewrite(&mut order_by, true);
    if let Some(error) = resolver.ambiguous_error() {
        return Err(error);
    }
    Ok(Some((select, order_by)))
}

/// `SELECT *` over an aliased relation publishes `alias.col`; SQL names those
/// columns `col`. Drop the prefix when the bare name stays unique, and keep the
/// qualified name where two relations share it (`i.id` / `o.id` after a join).
fn strip_wildcard_qualifiers(
    lazy: LazyFrame,
    schema: &Schema,
    select: &sqlparser::ast::Select,
) -> LazyFrame {
    let has_wildcard = select.projection.iter().any(|item| {
        matches!(
            item,
            sqlparser::ast::SelectItem::Wildcard(_)
                | sqlparser::ast::SelectItem::QualifiedWildcard(_, _)
        )
    });
    if !has_wildcard {
        return lazy;
    }
    let aliases = from_relation_aliases(&select.from);
    let bare_of = |name: &str| -> Option<String> {
        let (qualifier, bare) = name.split_once('.')?;
        aliases.contains(qualifier).then(|| bare.to_string())
    };
    let mut counts: HashMap<String, usize> = HashMap::new();
    for name in schema.iter_names() {
        let key = bare_of(name.as_str()).unwrap_or_else(|| name.to_string());
        *counts.entry(key).or_insert(0) += 1;
    }
    let (existing, new): (Vec<String>, Vec<String>) = schema
        .iter_names()
        .filter_map(|name| {
            let bare = bare_of(name.as_str())?;
            (counts.get(&bare) == Some(&1)).then(|| (name.to_string(), bare))
        })
        .unzip();
    if existing.is_empty() {
        return lazy;
    }
    lazy.rename(existing, new, true)
}

/// Collects facts that decide whether table names may act as aliases.
#[derive(Default)]
struct QualifierScan {
    /// First part of every `a.b` reference in the query.
    qualifiers: std::collections::HashSet<String>,
}

impl sqlparser::ast::Visitor for QualifierScan {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
        if let sqlparser::ast::Expr::CompoundIdentifier(parts) = expr {
            if let [qualifier, _] = parts.as_slice() {
                self.qualifiers.insert(qualifier.value.clone());
            }
        }
        std::ops::ControlFlow::Continue(())
    }
}

/// SQL lets a table name qualify its columns (`SELECT input.id FROM input`), but
/// only aliased relations carry `alias.col` names here. When the query writes
/// such a qualifier, alias each unaliased table by its own name. Queries that
/// would read differently under aliases keep their current plan: self-joins.
fn alias_tables_named_as_qualifiers(
    select: &sqlparser::ast::Select,
) -> Option<sqlparser::ast::Select> {
    let unaliased_name = |factor: &sqlparser::ast::TableFactor| match factor {
        sqlparser::ast::TableFactor::Table { name, alias: None, .. } => {
            name.0.last().map(|part| part.value.clone())
        }
        _ => None,
    };
    let mut scan = QualifierScan::default();
    let _ = sqlparser::ast::Visit::visit(select, &mut scan);
    let mut seen = std::collections::HashSet::new();
    let mut needed = false;
    for item in &select.from {
        for factor in std::iter::once(&item.relation).chain(item.joins.iter().map(|join| &join.relation)) {
            if let Some(name) = unaliased_name(factor) {
                // A table joined to itself needs explicit aliases to tell the sides apart.
                if !seen.insert(name.clone()) {
                    return None;
                }
                needed |= scan.qualifiers.contains(&name);
            }
        }
    }
    if !needed {
        return None;
    }
    let mut select = select.clone();
    let alias_factor = |factor: &mut sqlparser::ast::TableFactor| {
        if let sqlparser::ast::TableFactor::Table { name, alias, .. } = factor {
            if alias.is_none() {
                if let Some(last) = name.0.last() {
                    *alias = Some(sqlparser::ast::TableAlias {
                        name: last.clone(),
                        columns: Vec::new(),
                    });
                }
            }
        }
    };
    for item in &mut select.from {
        alias_factor(&mut item.relation);
        for join in &mut item.joins {
            alias_factor(&mut join.relation);
        }
    }
    Some(select)
}

/// `GROUP BY u` where `u` is a SELECT alias (`SELECT UPPER(name) AS u`) groups by
/// the aliased expression. A FROM column of the same name wins, as in
/// PostgreSQL, and an alias of an aggregate stays refused.
fn substitute_group_by_aliases(
    lazy: &mut LazyFrame,
    select: &sqlparser::ast::Select,
) -> Result<Option<sqlparser::ast::Select>> {
    let sqlparser::ast::GroupByExpr::Expressions(keys) = &select.group_by else {
        return Ok(None);
    };
    let aliased = |name: &str| {
        select.projection.iter().find_map(|item| match item {
            sqlparser::ast::SelectItem::ExprWithAlias { expr, alias }
                if alias.value.eq_ignore_ascii_case(name) && !expr_contains_aggregate(expr) =>
            {
                Some(expr.clone())
            }
            _ => None,
        })
    };
    let candidates: Vec<usize> = keys
        .iter()
        .enumerate()
        .filter(|(_, key)| {
            matches!(key, sqlparser::ast::Expr::Identifier(ident) if aliased(&ident.value).is_some())
        })
        .map(|(position, _)| position)
        .collect();
    if candidates.is_empty() {
        return Ok(None);
    }
    let schema = lazy.collect_schema().map_err(query_execution_error)?;
    let mut keys = keys.clone();
    let mut changed = false;
    for position in candidates {
        if let Some(sqlparser::ast::Expr::Identifier(ident)) = keys.get(position) {
            if schema.get(ident.value.as_str()).is_some() {
                continue;
            }
            if let Some(expr) = aliased(&ident.value) {
                if let Some(slot) = keys.get_mut(position) {
                    *slot = expr;
                    changed = true;
                }
            }
        }
    }
    if !changed {
        return Ok(None);
    }
    let mut select = select.clone();
    select.group_by = sqlparser::ast::GroupByExpr::Expressions(keys);
    Ok(Some(select))
}

/// Relations whose USING keys equal the merged keys on every joined row, or
/// `None` for join kinds this does not model.
fn preserved_relations(
    item: &sqlparser::ast::TableWithJoins,
) -> Option<std::collections::HashSet<String>> {
    let alias_of = |factor: &sqlparser::ast::TableFactor| match factor {
        sqlparser::ast::TableFactor::Table { alias, .. }
        | sqlparser::ast::TableFactor::Derived { alias, .. } => {
            alias.as_ref().map(|alias| alias.name.value.clone())
        }
        _ => None,
    };
    let mut preserved: std::collections::HashSet<String> =
        alias_of(&item.relation).into_iter().collect();
    for join in &item.joins {
        let right = alias_of(&join.relation);
        match &join.join_operator {
            sqlparser::ast::JoinOperator::Inner(_) | sqlparser::ast::JoinOperator::CrossJoin => {
                preserved.extend(right);
            }
            sqlparser::ast::JoinOperator::LeftOuter(_) => {}
            sqlparser::ast::JoinOperator::RightOuter(_) => preserved = right.into_iter().collect(),
            sqlparser::ast::JoinOperator::FullOuter(..) => preserved.clear(),
            _ => return None,
        }
    }
    Some(preserved)
}

/// After `JOIN ... USING` or `NATURAL JOIN`, SQL still accepts the qualified
/// key (`i.id`). The merged join keeps only `id`, so rewrite `i.id` to `id`
/// when `i.id` is not a column, `id` is, and `i` is a relation whose key equals
/// the merged key on every row: both sides of an inner join, the left side of a
/// LEFT join, the right side of a RIGHT join. The other side of an outer join
/// reads NULL where it supplied no row, which the merged key cannot express.
fn merge_using_key_references(
    lazy: &mut LazyFrame,
    select: &sqlparser::ast::Select,
    order_by: &[sqlparser::ast::OrderByExpr],
) -> Result<Option<(sqlparser::ast::Select, Vec<sqlparser::ast::OrderByExpr>)>> {
    let joins: Vec<&sqlparser::ast::Join> = select.from.iter().flat_map(|item| item.joins.iter()).collect();
    let merges_keys = joins.iter().any(|join| {
        matches!(
            &join.join_operator,
            sqlparser::ast::JoinOperator::Inner(
                sqlparser::ast::JoinConstraint::Using(_) | sqlparser::ast::JoinConstraint::Natural
            )
        )
    });
    let merges_keys = merges_keys
        || joins.iter().any(|join| {
            matches!(
                &join.join_operator,
                sqlparser::ast::JoinOperator::LeftOuter(
                    sqlparser::ast::JoinConstraint::Using(_) | sqlparser::ast::JoinConstraint::Natural
                ) | sqlparser::ast::JoinOperator::RightOuter(
                    sqlparser::ast::JoinConstraint::Using(_) | sqlparser::ast::JoinConstraint::Natural
                )
            )
        });
    if !merges_keys {
        return Ok(None);
    }
    // Comma-separated FROM items are cross joined, which preserves every side.
    let mut aliases = std::collections::HashSet::new();
    for item in &select.from {
        let Some(preserved) = preserved_relations(item) else {
            return Ok(None);
        };
        aliases.extend(preserved);
    }
    let schema = lazy.collect_schema().map_err(query_execution_error)?;
    struct Merge<'m> {
        aliases: &'m std::collections::HashSet<String>,
        schema: &'m Schema,
        query_depth: u32,
        changed: bool,
    }
    impl sqlparser::ast::VisitorMut for Merge<'_> {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &mut sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if is_subquery_expr(expr) {
                self.query_depth = self.query_depth.saturating_add(1);
            } else if self.query_depth == 0 {
                if let sqlparser::ast::Expr::CompoundIdentifier(parts) = expr {
                    if let [qualifier, column] = parts.as_slice() {
                        let qualified = format!("{}.{}", qualifier.value, column.value);
                        if self.aliases.contains(&qualifier.value)
                            && self.schema.get(qualified.as_str()).is_none()
                            && self.schema.get(column.value.as_str()).is_some()
                        {
                            *expr = sqlparser::ast::Expr::Identifier(column.clone());
                            self.changed = true;
                        }
                    }
                }
            }
            std::ops::ControlFlow::Continue(())
        }
        fn post_visit_expr(&mut self, expr: &mut sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if is_subquery_expr(expr) {
                self.query_depth = self.query_depth.saturating_sub(1);
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut merge = Merge { aliases: &aliases, schema: &schema, query_depth: 0, changed: false };
    let mut select = select.clone();
    let mut order_by = order_by.to_vec();
    // A rewritten SELECT item keeps its written name (`i.id`) as the output name.
    for item in &mut select.projection {
        if let sqlparser::ast::SelectItem::UnnamedExpr(expr) = item {
            let alias = sqlparser::ast::Ident::new(expr.to_string());
            let mut rewritten = expr.clone();
            let _ = sqlparser::ast::VisitMut::visit(&mut rewritten, &mut merge);
            if &rewritten != expr {
                *item = sqlparser::ast::SelectItem::ExprWithAlias { expr: rewritten, alias };
            }
        } else {
            let _ = sqlparser::ast::VisitMut::visit(item, &mut merge);
        }
    }
    let _ = sqlparser::ast::VisitMut::visit(&mut select.selection, &mut merge);
    let _ = sqlparser::ast::VisitMut::visit(&mut select.group_by, &mut merge);
    let _ = sqlparser::ast::VisitMut::visit(&mut select.having, &mut merge);
    let _ = sqlparser::ast::VisitMut::visit(&mut select.qualify, &mut merge);
    for item in &mut order_by {
        let _ = sqlparser::ast::VisitMut::visit(item, &mut merge);
    }
    Ok(merge.changed.then_some((select, order_by)))
}
