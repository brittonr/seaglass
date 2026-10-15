use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;

type DateTimeUtc = chrono::DateTime<chrono::Utc>;
type ExpressionError = crate::error::ExpressionError;
type HashMap<K, V> = std::collections::HashMap<K, V>;
type JoinExprs = Vec<Expr>;
type Result<T> = crate::error::Result<T>;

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

/// Maximum equality pairs expected in a JOIN ON condition tree.
const MAX_JOIN_EQUALITY_CONDITIONS: usize = 1_000;

/// Bundles the repeated query execution parameters (tables, depth, timestamp)
/// to keep recursive helpers under the 5-parameter limit.
struct QueryFrame<'a> {
    tables: &'a HashMap<String, DataFrame>,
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
    execute_inner(sql, tables, None)
}

/// Execute a SQL SELECT statement with an explicit wall-clock input.
pub fn execute_at(
    sql: &str,
    tables: &HashMap<String, DataFrame>,
    now_utc: DateTimeUtc,
) -> Result<DataFrame> {
    execute_inner(sql, tables, Some(&now_utc))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::catch_all_on_enum,
        reason = "sqlparser::ast::Statement is a large external enum"
    )
)]
fn execute_inner(
    sql: &str,
    tables: &HashMap<String, DataFrame>,
    now_utc: Option<&DateTimeUtc>,
) -> Result<DataFrame> {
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

    let statements =
        sqlparser::parser::Parser::parse_sql(&sqlparser::dialect::GenericDialect {}, sql)
            .map_err(|e| ExpressionError::SyntaxError(format!("SQL parse error: {e}")))?;

    if statements.len() != 1 {
        return Err(ExpressionError::BoundaryViolation(format!(
            "expected exactly 1 SQL statement, got {}",
            statements.len()
        )));
    }

    let statement = statements
        .into_iter()
        .next()
        .ok_or_else(|| ExpressionError::BoundaryViolation("no statement parsed".to_string()))?;

    let sqlparser::ast::Statement::Query(query) = statement else {
        return Err(ExpressionError::UnsupportedOperation(
            "only SELECT queries are supported".to_string(),
        ));
    };

    execute_query(&query, tables, 0, now_utc)
}
