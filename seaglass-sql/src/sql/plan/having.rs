// HAVING over per-group aggregates.
//
// HAVING filters groups, so the aggregates it names must be computed per
// group. The filter runs after the grouped projection, where the source
// columns are gone: an aggregate left in the predicate would be evaluated
// over the aggregated frame instead (`COUNT(*)` would count groups and
// `SUM(x)` would not find `x`). Each aggregate-bearing operand therefore
// becomes a hidden marker column computed inside the group-by, the predicate
// refers to the markers, and the markers are dropped after the filter.
// --------------------------------------------------------------------------

/// Marker prefix for hidden aggregate columns requested by HAVING.
const HIDDEN_HAVING_AGG_PREFIX: &str = "__seaglass_having_agg_";

/// A HAVING predicate rewritten to filter an aggregated frame.
struct HavingPlan {
    /// HAVING with each aggregate-bearing operand replaced by its marker.
    predicate: sqlparser::ast::Expr,
    /// Marker alias and translated aggregate, computed with the projection.
    markers: Vec<(String, Expr)>,
}

/// Rewrite `having` so every aggregate it uses is a hidden per-group marker.
fn plan_having(having: &sqlparser::ast::Expr, now_utc: Option<&DateTimeUtc>) -> Result<HavingPlan> {
    let mut markers = Vec::new();
    let predicate = rewrite_having_aggregates(having, now_utc, &mut markers)?;
    if markers.len() > MAX_HIDDEN_AGGREGATES {
        return Err(ExpressionError::UnsupportedOperation(format!(
            "HAVING uses more than {MAX_HIDDEN_AGGREGATES} aggregate expressions"
        )));
    }
    Ok(HavingPlan { predicate, markers })
}

/// Rewrite identifiers that name a SELECT alias with different case to the alias's
/// own spelling, so `HAVING C > 1` finds `COUNT(*) AS c` after projection. Column
/// names keep their exact spelling rule; only aliases match case-insensitively, like
/// ORDER BY and GROUP BY alias references.
fn canonicalize_alias_case(
    expr: &sqlparser::ast::Expr,
    projection: &[sqlparser::ast::SelectItem],
) -> sqlparser::ast::Expr {
    struct Canonical<'p> {
        aliases: &'p [sqlparser::ast::Ident],
    }
    impl sqlparser::ast::VisitorMut for Canonical<'_> {
        type Break = ();

        fn pre_visit_expr(
            &mut self,
            expr: &mut sqlparser::ast::Expr,
        ) -> std::ops::ControlFlow<Self::Break> {
            if let sqlparser::ast::Expr::Identifier(ident) = expr {
                if let Some(alias) = self
                    .aliases
                    .iter()
                    .find(|alias| alias.value.eq_ignore_ascii_case(&ident.value))
                {
                    ident.value = alias.value.clone();
                }
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let aliases: Vec<sqlparser::ast::Ident> = projection
        .iter()
        .filter_map(|item| match item {
            sqlparser::ast::SelectItem::ExprWithAlias { alias, .. } => Some(alias.clone()),
            _ => None,
        })
        .collect();
    let mut rewritten = expr.clone();
    let _ = sqlparser::ast::VisitMut::visit(&mut rewritten, &mut Canonical { aliases: &aliases });
    rewritten
}

/// Keep the groups whose aggregates satisfy `plan`, then drop its markers.
fn apply_having(
    lazy: LazyFrame,
    plan: &HavingPlan,
    now_utc: Option<&DateTimeUtc>,
) -> Result<LazyFrame> {
    let filtered = lazy.filter(super::translator::condition_expression(
        &plan.predicate,
        translate_statement_expr(&plan.predicate, now_utc)?,
    ));
    if plan.markers.is_empty() {
        return Ok(filtered);
    }
    let markers = plan
        .markers
        .iter()
        .map(|(marker, _)| marker.as_str())
        .collect::<Vec<_>>();
    Ok(filtered.drop(cols(markers)))
}

/// True for operators that combine or compare operands without changing which
/// operand holds the aggregate.
const fn is_having_connective(op: &sqlparser::ast::BinaryOperator) -> bool {
    use sqlparser::ast::BinaryOperator;
    matches!(
        op,
        BinaryOperator::And
            | BinaryOperator::Or
            | BinaryOperator::Eq
            | BinaryOperator::NotEq
            | BinaryOperator::Gt
            | BinaryOperator::Lt
            | BinaryOperator::GtEq
            | BinaryOperator::LtEq
    )
}

/// Walk boolean connectives and comparisons, replacing each aggregate-bearing
/// operand with a marker identifier and recording its translated aggregate.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::no_recursion,
        reason = "HAVING predicate walk bounded by SQL expression depth"
    )
)]
fn rewrite_having_aggregates(
    expr: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
    markers: &mut Vec<(String, Expr)>,
) -> Result<sqlparser::ast::Expr> {
    use sqlparser::ast::{Expr as Ast, UnaryOperator};
    let mut rewrite = |inner: &sqlparser::ast::Expr| -> Result<Box<Ast>> {
        rewrite_having_aggregates(inner, now_utc, markers).map(Box::new)
    };
    match expr {
        Ast::BinaryOp { left, op, right } if is_having_connective(op) => Ok(Ast::BinaryOp {
            left: rewrite(left)?,
            op: op.clone(),
            right: rewrite(right)?,
        }),
        Ast::UnaryOp {
            op: UnaryOperator::Not,
            expr: inner,
        } => Ok(Ast::UnaryOp {
            op: UnaryOperator::Not,
            expr: rewrite(inner)?,
        }),
        Ast::Nested(inner) => Ok(Ast::Nested(rewrite(inner)?)),
        Ast::IsNull(inner) => Ok(Ast::IsNull(rewrite(inner)?)),
        Ast::IsNotNull(inner) => Ok(Ast::IsNotNull(rewrite(inner)?)),
        Ast::Between {
            expr: operand,
            negated,
            low,
            high,
        } => Ok(Ast::Between {
            expr: rewrite(operand)?,
            negated: *negated,
            low: rewrite(low)?,
            high: rewrite(high)?,
        }),
        Ast::InList {
            expr: operand,
            list,
            negated,
        } => Ok(Ast::InList {
            expr: rewrite(operand)?,
            list: list
                .iter()
                .map(|item| rewrite(item).map(|boxed| *boxed))
                .collect::<Result<Vec<_>>>()?,
            negated: *negated,
        }),
        other if expr_contains_aggregate(other) => {
            let marker = format!("{HIDDEN_HAVING_AGG_PREFIX}{}", markers.len());
            markers.push((marker.clone(), translate_statement_expr(other, now_utc)?));
            Ok(Ast::Identifier(sqlparser::ast::Ident::new(marker)))
        }
        other => Ok(other.clone()),
    }
}

/// Wrap each GROUP BY key that HAVING reads outside an aggregate, and that the SELECT
/// list does not output, in `ANY_VALUE(...)`: the key is constant within its group, and
/// as an aggregate it becomes a hidden per-group marker like the others
/// (`GROUP BY g, h HAVING h IS NULL` with only `g` selected). `None` when nothing changes.
fn having_with_grouping_keys(
    having: &sqlparser::ast::Expr,
    group_by: &sqlparser::ast::GroupByExpr,
    projection: &[sqlparser::ast::SelectItem],
) -> Option<sqlparser::ast::Expr> {
    let sqlparser::ast::GroupByExpr::Expressions(keys) = group_by else { return None };
    let output_names: Vec<String> = projection
        .iter()
        .filter_map(|item| match item {
            sqlparser::ast::SelectItem::ExprWithAlias { alias, .. } => Some(alias.value.clone()),
            sqlparser::ast::SelectItem::UnnamedExpr(sqlparser::ast::Expr::Identifier(ident)) => Some(ident.value.clone()),
            sqlparser::ast::SelectItem::UnnamedExpr(sqlparser::ast::Expr::CompoundIdentifier(parts)) => {
                parts.last().map(|part| part.value.clone())
            }
            _ => None,
        })
        .collect();
    struct Wrap<'k> {
        keys: &'k [sqlparser::ast::Expr],
        outputs: &'k [String],
        aggregate_depth: usize,
        changed: bool,
    }
    impl sqlparser::ast::VisitorMut for Wrap<'_> {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &mut sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if matches!(expr, sqlparser::ast::Expr::Function(_)) && expr_contains_aggregate(expr) {
                self.aggregate_depth += 1;
                return std::ops::ControlFlow::Continue(());
            }
            let name = match &*expr {
                sqlparser::ast::Expr::Identifier(ident) => Some(ident.value.clone()),
                sqlparser::ast::Expr::CompoundIdentifier(parts) => parts.last().map(|part| part.value.clone()),
                _ => None,
            };
            if self.aggregate_depth == 0
                && name.is_some_and(|name| !self.outputs.contains(&name))
                && self.keys.contains(expr)
            {
                let key = expr.clone();
                *expr = sqlparser::ast::Expr::Function(sqlparser::ast::Function {
                    name: sqlparser::ast::ObjectName(vec![sqlparser::ast::Ident::new("ANY_VALUE")]),
                    args: vec![sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(key))],
                    over: None,
                    distinct: false,
                    special: false,
                    order_by: Vec::new(),
                    filter: None,
                    null_treatment: None,
                });
                self.changed = true;
                // The new call is an aggregate; its post-visit pops this depth.
                self.aggregate_depth += 1;
            }
            std::ops::ControlFlow::Continue(())
        }
        fn post_visit_expr(&mut self, expr: &mut sqlparser::ast::Expr) -> std::ops::ControlFlow<()> {
            if matches!(expr, sqlparser::ast::Expr::Function(_)) && expr_contains_aggregate(expr) {
                self.aggregate_depth = self.aggregate_depth.saturating_sub(1);
            }
            std::ops::ControlFlow::Continue(())
        }
    }
    let mut rewritten = having.clone();
    let mut wrap = Wrap { keys, outputs: &output_names, aggregate_depth: 0, changed: false };
    let _ = sqlparser::ast::VisitMut::visit(&mut rewritten, &mut wrap);
    wrap.changed.then_some(rewritten)
}
