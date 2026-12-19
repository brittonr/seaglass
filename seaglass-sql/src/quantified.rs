//! Quantified comparisons `x op ANY (SELECT ...)` / `x op ALL (SELECT ...)`.
//!
//! The pinned parser cannot read them, so the normalizer spells the quantifier as a
//! marker call (`x > __SEAGLASS_ANY__((SELECT ...))`) and [`expand_quantified`] rewrites
//! that into SQL the planner already runs: `IN` / `NOT IN` for `= ANY` / `<> ALL`, and a
//! `CASE` over uncorrelated scalar subqueries otherwise. The `CASE` keeps SQL's
//! three-valued result: an empty set gives FALSE for ANY and TRUE for ALL, a NULL left
//! operand gives NULL, and NULL members make an otherwise undecided result NULL.

use sqlparser::ast::{BinaryOperator, Expr, FunctionArg, FunctionArgExpr};

pub(crate) const ANY_MARKER: &str = "__SEAGLASS_ANY__";
pub(crate) const ALL_MARKER: &str = "__SEAGLASS_ALL__";

fn quantified_subquery(expr: &Expr) -> Option<(bool, &sqlparser::ast::Query)> {
    let Expr::Function(function) = expr else { return None };
    let name = function.name.to_string();
    let all = match name.as_str() {
        ANY_MARKER => false,
        ALL_MARKER => true,
        _ => return None,
    };
    match function.args.as_slice() {
        [FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Subquery(query)))] => Some((all, query)),
        _ => None,
    }
}

fn parse(text: &str) -> crate::error::Result<Expr> {
    sqlparser::parser::Parser::new(&sqlparser::dialect::GenericDialect {})
        .try_with_sql(text)
        .and_then(|mut parser| parser.parse_expr())
        .map_err(|error| crate::error::ExpressionError::SyntaxError(error.to_string()))
}

/// The SQL for `left op ANY|ALL (subquery)`.
fn expansion(left: &Expr, op: &BinaryOperator, all: bool, query: &sqlparser::ast::Query) -> crate::error::Result<Expr> {
    let set = format!("({query}) AS __seaglass_quantified(__seaglass_value)");
    let count = format!("(SELECT COUNT(*) FROM {set})");
    let nulls = format!("(SELECT COUNT(*) - COUNT(__seaglass_value) FROM {set})");
    let minimum = format!("(SELECT MIN(__seaglass_value) FROM {set})");
    let maximum = format!("(SELECT MAX(__seaglass_value) FROM {set})");
    let x = format!("({left})");
    let text = match (op, all) {
        (BinaryOperator::Eq, false) => format!("{x} IN ({query})"),
        (BinaryOperator::NotEq, true) => format!("{x} NOT IN ({query})"),
        // Some non-NULL member differs from x: the set is not all x.
        (BinaryOperator::NotEq, false) => format!(
            "CASE WHEN {count} = 0 THEN FALSE WHEN {x} IS NULL THEN NULL WHEN {minimum} <> {x} OR {maximum} <> {x} THEN TRUE WHEN {nulls} > 0 THEN NULL ELSE FALSE END"
        ),
        (BinaryOperator::Eq, true) => format!(
            "CASE WHEN {count} = 0 THEN TRUE WHEN {x} IS NULL THEN NULL WHEN {minimum} <> {x} OR {maximum} <> {x} THEN FALSE WHEN {nulls} > 0 THEN NULL ELSE TRUE END"
        ),
        (BinaryOperator::Gt | BinaryOperator::GtEq | BinaryOperator::Lt | BinaryOperator::LtEq, _) => {
            // ANY needs the bound easiest to satisfy, ALL the hardest one.
            let greater = matches!(op, BinaryOperator::Gt | BinaryOperator::GtEq);
            let bound = if greater != all { &minimum } else { &maximum };
            if all {
                format!(
                    "CASE WHEN {count} = 0 THEN TRUE WHEN {x} IS NULL THEN NULL WHEN NOT ({x} {op} {bound}) THEN FALSE WHEN {nulls} > 0 THEN NULL ELSE TRUE END"
                )
            } else {
                format!(
                    "CASE WHEN {count} = 0 THEN FALSE WHEN {x} IS NULL THEN NULL WHEN {x} {op} {bound} THEN TRUE WHEN {nulls} > 0 THEN NULL ELSE FALSE END"
                )
            }
        }
        _ => {
            return Err(crate::error::ExpressionError::UnsupportedOperation(format!(
                "{op} {} (SELECT ...) is not supported; use =, <>, <, <=, >, or >=",
                if all { "ALL" } else { "ANY" }
            )))
        }
    };
    parse(&text)
}

/// Rewrite every quantified comparison in `expr`. Returns whether anything changed.
pub(crate) fn expand_quantified(expr: &mut Expr) -> crate::error::Result<bool> {
    struct Expand {
        changed: bool,
        error: Option<crate::error::ExpressionError>,
    }
    impl sqlparser::ast::VisitorMut for Expand {
        type Break = ();
        fn post_visit_expr(&mut self, expr: &mut Expr) -> std::ops::ControlFlow<()> {
            let Expr::BinaryOp { left, op, right } = expr else { return std::ops::ControlFlow::Continue(()) };
            let Some((all, query)) = quantified_subquery(right) else { return std::ops::ControlFlow::Continue(()) };
            match expansion(left, op, all, query) {
                Ok(expanded) => {
                    *expr = Expr::Nested(Box::new(expanded));
                    self.changed = true;
                    std::ops::ControlFlow::Continue(())
                }
                Err(error) => {
                    self.error = Some(error);
                    std::ops::ControlFlow::Break(())
                }
            }
        }
    }
    let mut expand = Expand { changed: false, error: None };
    let _ = sqlparser::ast::VisitMut::visit(expr, &mut expand);
    match expand.error {
        Some(error) => Err(error),
        None => Ok(expand.changed),
    }
}
