/// ORDER BY translation, sorting, and aggregate-path validation.

/// Parse a select-list position shared by ORDER BY and GROUP BY; return a zero-based index.
fn projection_ordinal_index(
    expr: &sqlparser::ast::Expr,
    projection_len: usize,
    clause: &str,
) -> Result<Option<usize>> {
    let mut ordinal = expr;
    while let sqlparser::ast::Expr::Nested(inner) = ordinal {
        ordinal = inner;
    }
    let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) = ordinal else {
        return Ok(None);
    };
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Ok(None);
    }
    let index = text.parse::<usize>().map_err(|_| ExpressionError::UnsupportedOperation(format!(
        "{clause} position is out of range; the result has {projection_len} column(s)"
    )))?;
    if index == 0 {
        return Err(ExpressionError::SyntaxError(format!("{clause} position must be at least 1")));
    }
    if index > projection_len {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "{clause} position {index} is out of range; the result has {projection_len} column(s)"
        )));
    }
    Ok(Some(index - 1))
}

/// Apply ORDER BY clause.
fn apply_order_by(
    lazy: LazyFrame,
    order_by: &[sqlparser::ast::OrderByExpr],
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    let mut sort_exprs: Vec<Expr> = Vec::with_capacity(5); // Typical ORDER BY has 1-5 columns
    let mut descending: Vec<bool> = Vec::with_capacity(5);
    let mut nulls_last: Vec<bool> = Vec::with_capacity(5);

    for order in order_by {
        let expr = translate_statement_expr(&order.expr, now_utc)?;
        sort_exprs.push(expr);
        descending.push(order.asc.map(|asc| !asc).unwrap_or(false));
        nulls_last.push(order.nulls_first.map(|nf| !nf).unwrap_or(true));
    }

    sort_lazy(lazy, sort_exprs, descending, nulls_last)
}

/// Apply ORDER BY to a set-operation result, resolving ordinals against its output columns.
///
/// A set-operation body has no query-level SELECT list, so `ORDER BY 1` names the first
/// output column. Translating the literal instead sorted by a constant and failed with
/// "sort expressions must ...".
fn apply_set_operation_order_by(
    lazy: LazyFrame,
    order_by: &[sqlparser::ast::OrderByExpr],
    column_names: &[String],
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    debug_assert!(!order_by.is_empty(), "set-operation ORDER BY requires terms");
    let mut sort_exprs: Vec<Expr> = Vec::with_capacity(5);
    let mut descending: Vec<bool> = Vec::with_capacity(5);
    let mut nulls_last: Vec<bool> = Vec::with_capacity(5);

    for order in order_by {
        let expr = match set_operation_order_ordinal(&order.expr, column_names)? {
            Some(positioned) => positioned,
            None => translate_statement_expr(&order.expr, now_utc)?,
        };
        sort_exprs.push(expr);
        descending.push(order.asc.map(|asc| !asc).unwrap_or(false));
        nulls_last.push(order.nulls_first.map(|nf| !nf).unwrap_or(true));
    }

    sort_lazy(lazy, sort_exprs, descending, nulls_last)
}

/// Map a 1-based ORDER BY ordinal to the set-operation output column it names.
fn set_operation_order_ordinal(
    expr: &sqlparser::ast::Expr,
    column_names: &[String],
) -> Result<Option<Expr>> {
    let Some(index) = projection_ordinal_index(expr, column_names.len(), "ORDER BY")? else {
        return Ok(None);
    };
    Ok(column_names.get(index).map(|name| col(name.as_str())))
}

/// Functional core: with DISTINCT, a bare ORDER BY column must be published by the projection.
///
/// The plain path sorts over the pre-projection relation, so `SELECT DISTINCT dept FROM input
/// ORDER BY id` ordered the deduplicated rows by the hidden `id`; Postgres and DuckDB refuse that
/// query because the sort column is not in the DISTINCT select list. Ordinals and aliases are
/// accepted, and a wildcard selects every column.
fn reject_unselected_distinct_order_columns(
    projection: &[sqlparser::ast::SelectItem],
    order_by: &[sqlparser::ast::OrderByExpr],
) -> Result<()> {
    let Some(names) = projected_plain_names(projection) else {
        return Ok(());
    };
    for order in order_by {
        if projection_ordinal_index(&order.expr, projection.len(), "ORDER BY")?.is_some() {
            continue;
        }
        // Aliases and expression terms resolve through the projection or sort a computed
        // value; only a bare column can name an unpublished source column.
        // The DISTINCT check has no FROM schema here; a bare alias still resolves, and
        // the later sort applies the column-first rule with the real schema.
        let resolved = resolve_plain_order_term(&order.expr, projection, &[])?;
        let Some(column) =
            bare_order_column(&order.expr).or_else(|| bare_order_column(&resolved))
        else {
            continue;
        };
        if !names.iter().any(|name| name.eq_ignore_ascii_case(column)) {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "ORDER BY column '{column}' is not in the DISTINCT select list; select it or order by a selected column"
            )));
        }
    }
    Ok(())
}

/// The bare column an expression names, ignoring its relation qualifier.
fn bare_order_column(expr: &sqlparser::ast::Expr) -> Option<&str> {
    match expr {
        sqlparser::ast::Expr::Identifier(ident) => Some(ident.value.as_str()),
        sqlparser::ast::Expr::CompoundIdentifier(parts) => {
            parts.last().map(|ident| ident.value.as_str())
        }
        _ => None,
    }
}


/// Output names a plain projection publishes, or `None` when a wildcard or unnamed expression
/// makes the set unknown (the caller must not guess).
fn projected_plain_names(projection: &[sqlparser::ast::SelectItem]) -> Option<Vec<String>> {
    let mut names = Vec::with_capacity(projection.len());
    for item in projection {
        match item {
            sqlparser::ast::SelectItem::UnnamedExpr(expr) => {
                names.push(bare_order_column(expr)?.to_string());
            }
            sqlparser::ast::SelectItem::ExprWithAlias { alias, .. } => {
                names.push(alias.value.clone());
            }
            sqlparser::ast::SelectItem::Wildcard(_)
            | sqlparser::ast::SelectItem::QualifiedWildcard(..) => return None,
        }
    }
    Some(names)
}

/// Apply ORDER BY against the pre-projection relation.
///
/// SELECT aliases are resolved by substituting the aliased expression, so a
/// single mechanism (pre-projection sorting) covers both alias references
/// and direct source-column references. The projection afterwards keeps the
/// output shape identical to an unordered SELECT.
fn apply_plain_order_by(
    mut lazy: LazyFrame,
    order_by: &[sqlparser::ast::OrderByExpr],
    projection: &[sqlparser::ast::SelectItem],
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    debug_assert!(!order_by.is_empty(), "plain ORDER BY requires terms");
    let expanded = expand_order_projection(&mut lazy, projection)?;
    let from_columns: Vec<String> = lazy
        .collect_schema()
        .map_err(|error| ExpressionError::EvaluationError(format!("ORDER BY schema failed: {error}")))?
        .iter_names()
        .map(|name| name.as_str().to_string())
        .collect();
    let mut sort_exprs: Vec<Expr> = Vec::with_capacity(5); // Typical ORDER BY has 1-5 columns
    let mut descending: Vec<bool> = Vec::with_capacity(5);
    let mut nulls_last: Vec<bool> = Vec::with_capacity(5);

    for order in order_by {
        let resolved = resolve_plain_order_term(&order.expr, &expanded, &from_columns)?;
        let expr = translate_statement_expr(&resolved, now_utc)?;
        let expr = if crate::engine::polars_translator::expression_is_constant(&resolved) {
            polars_lazy::dsl::repeat(
                expr.map(Ok, |_, field| crate::engine::polars_translator::materialized_output_field(field)),
                polars_lazy::dsl::len(),
            )
        } else {
            expr
        };
        sort_exprs.push(expr);
        descending.push(order.asc.map(|asc| !asc).unwrap_or(false));
        nulls_last.push(order.nulls_first.map(|nf| !nf).unwrap_or(true));
    }

    sort_lazy(lazy, sort_exprs, descending, nulls_last)
}

/// Expand a bare `*` into the input schema so ORDER BY ordinals refer to the
/// columns the wildcard publishes. Wildcard options are left unexpanded; their
/// final shape depends on the later exclusion/replacement step.
fn expand_order_projection(
    lazy: &mut LazyFrame,
    projection: &[sqlparser::ast::SelectItem],
) -> Result<Vec<sqlparser::ast::SelectItem>> {
    let has_plain_wildcard = projection.iter().any(|item| {
        matches!(
            item,
            sqlparser::ast::SelectItem::Wildcard(options)
                if *options == sqlparser::ast::WildcardAdditionalOptions::default()
        )
    });
    if !has_plain_wildcard {
        return Ok(projection.to_vec());
    }
    let schema = lazy.collect_schema().map_err(|error| {
        ExpressionError::EvaluationError(format!("ORDER BY schema failed: {error}"))
    })?;
    let mut expanded: Vec<sqlparser::ast::SelectItem> = schema
        .iter_names()
        .map(|name| {
            sqlparser::ast::SelectItem::UnnamedExpr(sqlparser::ast::Expr::Identifier(
                sqlparser::ast::Ident::new(name.as_str()),
            ))
        })
        .collect();
    expanded.extend(projection.iter().filter_map(|item| match item {
        sqlparser::ast::SelectItem::Wildcard(_)
        | sqlparser::ast::SelectItem::QualifiedWildcard(_, _) => None,
        other => Some(other.clone()),
    }));
    Ok(expanded)
}

/// Resolve a plain SELECT ORDER BY term: 1-based ordinals and a bare alias first,
/// then alias names inside a larger expression that no FROM column supplies. Sorting
/// still runs against the pre-projection relation.
fn resolve_plain_order_term(
    expr: &sqlparser::ast::Expr,
    projection: &[sqlparser::ast::SelectItem],
    from_columns: &[String],
) -> Result<sqlparser::ast::Expr> {
    if let Some(index) = projection_ordinal_index(expr, projection.len(), "ORDER BY")? {
        return match projection.get(index) {
            Some(sqlparser::ast::SelectItem::UnnamedExpr(inner))
            | Some(sqlparser::ast::SelectItem::ExprWithAlias { expr: inner, .. }) => Ok(inner.clone()),
            _ => Err(ExpressionError::UnsupportedOperation(
                "ORDER BY positions require an expanded SELECT item".to_string(),
            )),
        };
    }
    // A bare name carried by two relations (`a.id`, `b.id`) is ambiguous, as in SQL;
    // report it instead of letting the sort fail with a column-not-found plan dump.
    if let sqlparser::ast::Expr::Identifier(identifier) = expr {
        let matching: Vec<&String> = from_columns
            .iter()
            .filter(|column| {
                column.rsplit_once('.').map_or(column.as_str(), |(_, bare)| bare)
                    == identifier.value
            })
            .collect();
        let aliased = resolve_order_alias(expr, projection);
        // An exact unqualified column (`k` after `USING (k)` beside `c.k`) is a
        // definite reference, not an ambiguity.
        let exact = from_columns.iter().any(|column| column == &identifier.value);
        if matching.len() > 1 && !exact && std::ptr::eq(aliased, expr) {
            return Err(ExpressionError::UnsupportedOperation(format!(
                "Ambiguous ORDER BY column '{}'; qualify it ({})",
                identifier.value,
                matching.iter().map(|column| column.as_str()).collect::<Vec<_>>().join(" or ")
            )));
        }
    }
    // A bare alias keeps winning over a same-named FROM column (`ORDER BY n`); inside a
    // larger expression the FROM column wins, and the alias only fills a name no column
    // has, as DuckDB resolves `ORDER BY x + 1` beside `SELECT k AS x`.
    let aliased = resolve_order_alias(expr, projection);
    if !std::ptr::eq(aliased, expr) {
        return Ok(aliased.clone());
    }
    let mut rewritten = expr.clone();
    let mut visitor = UnknownAliasTerms { from_columns, projection };
    let _ = sqlparser::ast::VisitMut::visit(&mut rewritten, &mut visitor);
    Ok(rewritten)
}

/// Replaces an identifier inside an ORDER BY expression with its SELECT alias when no
/// FROM column has that name.
struct UnknownAliasTerms<'a> {
    from_columns: &'a [String],
    projection: &'a [sqlparser::ast::SelectItem],
}

impl sqlparser::ast::VisitorMut for UnknownAliasTerms<'_> {
    type Break = ();

    fn pre_visit_expr(
        &mut self,
        expr: &mut sqlparser::ast::Expr,
    ) -> std::ops::ControlFlow<Self::Break> {
        let sqlparser::ast::Expr::Identifier(identifier) = expr else {
            return std::ops::ControlFlow::Continue(());
        };
        if self
            .from_columns
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&identifier.value))
        {
            return std::ops::ControlFlow::Continue(());
        }
        for item in self.projection {
            if let sqlparser::ast::SelectItem::ExprWithAlias { expr: aliased, alias } = item {
                if alias.value.eq_ignore_ascii_case(&identifier.value) {
                    *expr = aliased.clone();
                    return std::ops::ControlFlow::Continue(());
                }
            }
        }
        std::ops::ControlFlow::Continue(())
    }
}

/// Resolve an aggregate-path ORDER BY ordinal to the projected output name.
/// Both explicit aliases and unnamed expression labels refer to published output columns.
fn resolve_aggregate_order_term(
    expr: &sqlparser::ast::Expr,
    projection: &[sqlparser::ast::SelectItem],
) -> Result<sqlparser::ast::Expr> {
    let Some(index) = projection_ordinal_index(expr, projection.len(), "ORDER BY")? else {
        // A term written like an aliased SELECT expression (`ORDER BY o_orderdate`
        // beside `o_orderdate AS d`) sorts by that output column; after
        // aggregation only the alias exists.
        if let sqlparser::ast::Expr::Identifier(ident) = expr {
            let alias = projection.iter().find_map(|item| match item {
                sqlparser::ast::SelectItem::ExprWithAlias { alias, .. }
                    if alias.value.eq_ignore_ascii_case(&ident.value) =>
                {
                    Some(sqlparser::ast::Expr::Identifier(alias.clone()))
                }
                _ => None,
            });
            if let Some(canonical) = alias {
                return Ok(canonical);
            }
        }
        let aliased = projection.iter().find_map(|item| match item {
            sqlparser::ast::SelectItem::ExprWithAlias { expr: projected, alias }
                if projected == expr && !alias.value.eq_ignore_ascii_case(&expr.to_string()) =>
            {
                Some(sqlparser::ast::Expr::Identifier(alias.clone()))
            }
            _ => None,
        });
        return Ok(aliased.unwrap_or_else(|| expr.clone()));
    };
    match projection.get(index) {
        Some(sqlparser::ast::SelectItem::ExprWithAlias { alias, .. }) => {
            Ok(sqlparser::ast::Expr::Identifier(alias.clone()))
        }
        Some(sqlparser::ast::SelectItem::UnnamedExpr(inner)) => Ok(match unnamed_select_alias(inner) {
            Some(name) => sqlparser::ast::Expr::Identifier(sqlparser::ast::Ident::new(name)),
            None => inner.clone(),
        }),
        _ => Err(ExpressionError::UnsupportedOperation(
            "ORDER BY positions require an expanded SELECT item".to_string(),
        )),
    }
}

/// Returns the aliased expression when the term is a bare identifier that
/// names a SELECT alias; otherwise returns the term unchanged.
fn resolve_order_alias<'a>(
    expr: &'a sqlparser::ast::Expr,
    projection: &'a [sqlparser::ast::SelectItem],
) -> &'a sqlparser::ast::Expr {
    if let sqlparser::ast::Expr::Identifier(identifier) = expr {
        for item in projection {
            if let sqlparser::ast::SelectItem::ExprWithAlias {
                expr: aliased,
                alias,
            } = item
            {
                if alias.value.eq_ignore_ascii_case(&identifier.value) {
                    return aliased;
                }
            }
        }
    }
    expr
}

fn sort_lazy(
    lazy: LazyFrame,
    sort_exprs: Vec<Expr>,
    descending: Vec<bool>,
    nulls_last: Vec<bool>,
) -> Result<LazyFrame> {
    debug_assert_eq!(
        sort_exprs.len(),
        descending.len(),
        "every sort expression needs a direction"
    );
    debug_assert_eq!(
        sort_exprs.len(),
        nulls_last.len(),
        "every sort expression needs a null placement"
    );

    let sort_options = SortMultipleOptions::new()
        .with_order_descending_multi(descending)
        .with_nulls_last_multi(nulls_last)
        .with_maintain_order(true);

    Ok(lazy.sort_by_exprs(&sort_exprs, sort_options))
}

/// Validates aggregate-path ORDER BY terms against the post-aggregation
/// schema. Terms that contain aggregates or name SELECT aliases are left to
/// the query-level sort over projected columns; plain identifiers that do
/// not resolve after aggregation get the dedicated unsupported error.
fn validate_aggregate_order_by(
    lazy: &LazyFrame,
    order_by: &[sqlparser::ast::OrderByExpr],
    projection: &[sqlparser::ast::SelectItem],
) -> Result<()> {
    debug_assert!(!order_by.is_empty(), "aggregate validation needs terms");
    let schema = lazy.clone().collect_schema().map_err(|error| {
        ExpressionError::EvaluationError(format!("aggregate schema resolution failed: {error}"))
    })?;
    debug_assert!(
        schema.iter_names().count() > 0,
        "post-aggregation schema should expose projected columns"
    );
    for order in order_by {
        if expr_contains_aggregate(&order.expr) || matches_alias(&order.expr, projection) {
            continue;
        }
        if let Some(name) = identifier_name(&order.expr) {
            let is_full_match = schema.iter_names().any(|column| column.as_str() == name.0);
            let is_suffix_match = name
                .1
                .as_ref()
                .is_some_and(|suffix| schema.iter_names().any(|column| column.as_str() == suffix));
            if !is_full_match && !is_suffix_match {
                return Err(ExpressionError::AggregateOrderByNotSupported { term: name.0 });
            }
        }
        // Non-identifier, non-aggregate expressions keep existing behavior:
        // they must resolve against projected columns at the query level.
    }
    Ok(())
}

/// True when the expression is a bare identifier naming a SELECT alias.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "alias matching walks external sqlparser AST types that are not const-compatible"
    )
)]
fn matches_alias(expr: &sqlparser::ast::Expr, projection: &[sqlparser::ast::SelectItem]) -> bool {
    if let sqlparser::ast::Expr::Identifier(identifier) = expr {
        return projection.iter().any(|item| match item {
            sqlparser::ast::SelectItem::ExprWithAlias { alias, .. } => {
                alias.value.eq_ignore_ascii_case(&identifier.value)
            }
            _ => false,
        });
    }
    false
}

/// Extracts the dotted identifier text and its trailing segment, if any.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "identifier extraction allocates Strings from external sqlparser AST types"
    )
)]
fn identifier_name(expr: &sqlparser::ast::Expr) -> Option<(String, Option<String>)> {
    match expr {
        sqlparser::ast::Expr::Identifier(identifier) => Some((identifier.value.clone(), None)),
        sqlparser::ast::Expr::CompoundIdentifier(parts) if !parts.is_empty() => {
            let joined = parts
                .iter()
                .map(|part| part.value.as_str())
                .collect::<Vec<_>>()
                .join(".");
            let last = parts.last().map(|part| part.value.clone());
            Some((joined, last))
        }
        _ => None,
    }
}

/// Maps an aggregate-path sort failure to the dedicated unsupported error
/// when the failing clause orders over an unprojected aggregate.
fn dedicated_aggregate_error(
    order_by: &[sqlparser::ast::OrderByExpr],
    original: ExpressionError,
) -> ExpressionError {
    for order in order_by {
        if expr_contains_aggregate(&order.expr) {
            return ExpressionError::AggregateOrderByNotSupported {
                term: order.expr.to_string(),
            };
        }
    }
    original
}
