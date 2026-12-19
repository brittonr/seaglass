use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;

type DateTimeUtc = chrono::DateTime<chrono::Utc>;
type ExpressionError = crate::error::ExpressionError;
type HashMap<K, V> = std::collections::HashMap<K, V>;
type JoinExprs = Vec<Expr>;
type Result<T> = crate::error::Result<T>;
/// Registered relations, keyed by lowercase table name. Every relation stays
/// lazy until the statement's single collect.
type TableMap = HashMap<String, LazyFrame>;

/// Maximum nesting depth for subqueries to prevent unbounded recursion.
const MAX_SUBQUERY_DEPTH: u32 = 8;

/// Maximum SQL statement size accepted by the statement boundary.
const MAX_SQL_STATEMENT_BYTES: usize = 1_000_000;

/// Maximum table registry entries expected during statement translation.
const MAX_TABLE_REGISTRY_ENTRIES: usize = 1_000;

/// Maximum SELECT projection items accepted by parser-derived plans.
const MAX_SELECT_PROJECTION_ITEMS: usize = 1_000;

/// Maximum plain SELECT projection items expected in non-aggregate plans.
const MAX_PLAIN_SELECT_PROJECTION_ITEMS: usize = 500;

/// Internal row anchor used so scalar-only SELECT projections preserve FROM cardinality.
const SCALAR_PROJECTION_ROW_ANCHOR: &str = "__seaglass_internal_scalar_projection_row_anchor";

/// Internal per-group row number used by `LIMIT n BY expr`.
const LIMIT_BY_ROW_NUMBER: &str = "__seaglass_internal_limit_by_row_number";

/// Maximum equality pairs expected in a JOIN ON condition tree.
const MAX_JOIN_EQUALITY_CONDITIONS: usize = 1_000;

/// Bundles the repeated query execution parameters (tables, depth, timestamp)
/// to keep recursive helpers under the 5-parameter limit.
struct QueryFrame<'a> {
    tables: &'a TableMap,
    depth: u32,
    now_utc: Option<&'a DateTimeUtc>,
}

/// Cross join two LazyFrames.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Polars lazy-frame construction is not a const-compatible external API"
    )
)]
fn cross_join_lazy(left: LazyFrame, right: LazyFrame) -> Result<LazyFrame> {
    Ok(left.cross_join(right, None))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "SQL translation invokes non-const Polars expression APIs"
    )
)]
fn translate_statement_expr(
    expr: &sqlparser::ast::Expr,
    now_utc: Option<&DateTimeUtc>,
) -> Result<polars::prelude::Expr> {
    let translated = match now_utc {
        Some(now_utc) => crate::engine::polars_translator::translate_at(expr, now_utc.clone()),
        None => crate::engine::polars_translator::translate(expr),
    };

    translated.map_err(statement_timestamp_context_error)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "error context rewriting uses non-const owned-string APIs"
    )
)]
fn statement_timestamp_context_error(error: ExpressionError) -> ExpressionError {
    match error {
        ExpressionError::EvaluationError(message)
            if message.contains("requires explicit timestamp context") =>
        {
            ExpressionError::EvaluationError(
                message.replace("translate_at(...)", "execute_at(...)"),
            )
        }
        other => other,
    }
}

/// Execute a SQL SELECT statement against registered tables.
///
/// Deterministic by default: time-dependent SQL functions require
/// `execute_at(...)` with an explicit timestamp.
pub fn execute(sql: &str, tables: &HashMap<String, DataFrame>) -> Result<DataFrame> {
    execute_inner(sql, &lazy_table_map(tables), None)
}

/// Execute a SQL SELECT statement with an explicit wall-clock input.
pub fn execute_at(
    sql: &str,
    tables: &HashMap<String, DataFrame>,
    now_utc: DateTimeUtc,
) -> Result<DataFrame> {
    execute_inner(sql, &lazy_table_map(tables), Some(&now_utc))
}

/// Execute a SQL SELECT statement against lazily registered tables.
///
/// The registered plans are composed into one statement plan and collected
/// once, so upstream work, ORDER BY, and LIMIT/OFFSET are optimized together.
pub fn execute_lazy_at(
    sql: &str,
    tables: &HashMap<String, LazyFrame>,
    now_utc: DateTimeUtc,
) -> Result<DataFrame> {
    execute_inner(sql, tables, Some(&now_utc))
}

fn lazy_table_map(tables: &HashMap<String, DataFrame>) -> TableMap {
    tables
        .iter()
        .map(|(name, df)| (name.clone(), df.clone().lazy()))
        .collect()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::catch_all_on_enum,
        reason = "sqlparser::ast::Statement is a large external enum"
    )
)]
fn execute_inner(sql: &str, tables: &TableMap, now_utc: Option<&DateTimeUtc>) -> Result<DataFrame> {
    let statement = parse_single_statement(sql)?;
    let sqlparser::ast::Statement::Query(query) = statement else {
        return Err(ExpressionError::UnsupportedOperation(
            "only SELECT queries are supported".to_string(),
        ));
    };

    let mut query = query;
    expand_row_order_by(&mut query);
    execute_query(&query, tables, now_utc)
}

/// `ORDER BY (a, b)` sorts lexicographically, one term per field with the written
/// direction/NULL placement; the expression translator has no row-constructor key.
fn expand_row_order_by(query: &mut sqlparser::ast::Query) {
    use sqlparser::ast::{Expr, OrderByExpr, Query, VisitorMut, WindowType};

    fn expand(terms: &mut Vec<OrderByExpr>) {
        if !terms.iter().any(|term| matches!(term.expr, Expr::Tuple(_))) {
            return;
        }
        let mut expanded = Vec::with_capacity(terms.len());
        for term in terms.drain(..) {
            let OrderByExpr { expr, asc, nulls_first } = term;
            match expr {
                Expr::Tuple(fields) => {
                    // Row comparison treats a NULL field as greater than any value in
                    // both directions (DuckDB orders `(NULL, 5)` last ascending and first
                    // descending), so the per-field NULL placement follows the direction
                    // and a written NULLS FIRST/LAST is not used.
                    let tuple_nulls_first = Some(asc == Some(false));
                    for field in fields {
                        expanded.push(OrderByExpr { expr: field, asc, nulls_first: tuple_nulls_first });
                    }
                }
                other => expanded.push(OrderByExpr { expr: other, asc, nulls_first }),
            }
        }
        *terms = expanded;
    }

    struct Expand;
    impl VisitorMut for Expand {
        type Break = ();

        fn pre_visit_expr(&mut self, expr: &mut Expr) -> std::ops::ControlFlow<Self::Break> {
            if let Expr::Function(function) = expr {
                expand(&mut function.order_by);
                if let Some(WindowType::WindowSpec(spec)) = &mut function.over {
                    expand(&mut spec.order_by);
                }
            }
            let nested: Option<&mut Query> = match expr {
                Expr::Subquery(query) | Expr::ArraySubquery(query) => Some(query),
                Expr::InSubquery { subquery, .. } | Expr::Exists { subquery, .. } => Some(subquery),
                _ => None,
            };
            if let Some(query) = nested {
                expand(&mut query.order_by);
            }
            std::ops::ControlFlow::Continue(())
        }
    }

    expand(&mut query.order_by);
    let _ = sqlparser::ast::VisitMut::visit(query, &mut Expand);
}

/// Parse one SQL statement, enforcing the statement boundary before the parser runs.
fn parse_single_statement(sql: &str) -> Result<sqlparser::ast::Statement> {
    let trimmed = sql.trim();
    if trimmed.is_empty() {
        return Err(ExpressionError::BoundaryViolation(
            "SQL statement must not be empty".to_string(),
        ));
    }
    if sql.len() > MAX_SQL_STATEMENT_BYTES {
        return Err(ExpressionError::BoundaryViolation(format!(
            "SQL statement exceeds {MAX_SQL_STATEMENT_BYTES} byte limit"
        )));
    }
    debug_assert!(
        !trimmed.is_empty(),
        "SQL statement should be non-empty after validation"
    );
    debug_assert!(
        sql.len() <= MAX_SQL_STATEMENT_BYTES,
        "SQL statement size should be bounded after validation"
    );

    // Rewrite keywords the pinned parser treats as bare expressions, then the
    // aggregate FILTER clauses it cannot read.
    let current_catalog = crate::engine::normalizer::rewrite_current_catalog(sql);
    let sql = crate::engine::normalizer::rewrite_aggregate_filters(&current_catalog);
    let statements =
        sqlparser::parser::Parser::parse_sql(&sqlparser::dialect::GenericDialect {}, &sql)
            .map_err(|e| ExpressionError::SyntaxError(format!("SQL parse error: {e}")))?;

    if statements.len() != 1 {
        return Err(ExpressionError::BoundaryViolation(format!(
            "expected exactly 1 SQL statement, got {}",
            statements.len()
        )));
    }

    statements
        .into_iter()
        .next()
        .ok_or_else(|| ExpressionError::BoundaryViolation("no statement parsed".to_string()))
}

/// Parse a SQL statement and check the clauses the engine refuses, without tables.
///
/// `validate` runs this so a syntactically invalid `SqlQuery` fails at load time instead of
/// at execution. Table resolution and expression translation still happen when the node runs.
pub fn validate_query(sql: &str) -> Result<()> {
    let statement = parse_single_statement(sql)?;
    let sqlparser::ast::Statement::Query(query) = statement else {
        return Err(ExpressionError::UnsupportedOperation(
            "only SELECT queries are supported".to_string(),
        ));
    };
    reject_unsupported_query_clauses(&query)?;
    match query.body.as_ref() {
        sqlparser::ast::SetExpr::Select(select) => {
            reject_unsupported_select_clauses(select)?;
        }
        // The planner handles these bodies; `Table` and a parenthesized `Query` were
        // accepted here and refused when the node ran.
        sqlparser::ast::SetExpr::SetOperation { .. } | sqlparser::ast::SetExpr::Values(_) => {}
        _ => {
            return Err(ExpressionError::UnsupportedOperation(
                "only SELECT, VALUES, and UNION/INTERSECT/EXCEPT queries are supported".to_string(),
            ));
        }
    }
    Ok(())
}
