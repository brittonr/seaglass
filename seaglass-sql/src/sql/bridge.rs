//! sqlparser bridge — parses SQL expressions via sqlparser-rs.
//!
//! # FCIS: Functional Core
//!
//! Pure parsing with no I/O. Takes a SQL string, returns a sqlparser AST.
//! The input should already be normalized (no Seaglass dialect extensions).

/// Maximum expression size accepted by the sqlparser bridge.
const MAX_EXPRESSION_SQL_BYTES: usize = 1_000_000;

/// Parse a SQL expression string into a ParsedExpr.
///
/// Wraps the expression as a SELECT WHERE clause so sqlparser can parse it,
/// then extracts the WHERE expression from the resulting AST.
///
/// The input should already be normalized via `normalizer::normalize()`.
pub fn parse_expression(sql: &str) -> crate::error::Result<crate::engine::ParsedExpr> {
    debug_assert!(sql.is_char_boundary(sql.len()));

    let trimmed = sql.trim();
    debug_assert!(trimmed.len() <= sql.len());
    if trimmed.is_empty() {
        return Err(crate::error::ExpressionError::BoundaryViolation(
            "SQL expression must not be empty".to_string(),
        ));
    }
    if trimmed.len() > MAX_EXPRESSION_SQL_BYTES {
        return Err(crate::error::ExpressionError::BoundaryViolation(format!(
            "SQL expression exceeds {MAX_EXPRESSION_SQL_BYTES} byte limit"
        )));
    }

    // Wrap as a SELECT statement so sqlparser can parse the expression
    let trimmed = crate::engine::normalizer::rewrite_aggregate_filters(trimmed);
    let wrapped = format!("SELECT * FROM _t WHERE {trimmed}");

    let statements =
        sqlparser::parser::Parser::parse_sql(&sqlparser::dialect::GenericDialect {}, &wrapped)
            .map_err(|error| crate::error::ExpressionError::SyntaxError(format!("{error}")))?;

    if statements.len() != 1 {
        return Err(crate::error::ExpressionError::BoundaryViolation(format!(
            "expected exactly 1 wrapped SQL statement, got {}",
            statements.len()
        )));
    }

    // Extract the WHERE clause from the parsed SELECT
    let statement = statements.into_iter().next().ok_or_else(|| {
        crate::error::ExpressionError::BoundaryViolation("no statement parsed".to_string())
    })?;

    let sqlparser::ast::Statement::Query(query) = statement else {
        return Err(crate::error::ExpressionError::SyntaxError(
            "expected SELECT statement".to_string(),
        ));
    };

    if let sqlparser::ast::SetExpr::Select(select) = *query.body {
        return select
            .selection
            .ok_or_else(|| {
                crate::error::ExpressionError::SyntaxError(
                    "WHERE clause not found in parsed statement".to_string(),
                )
            })
            .map(crate::engine::ParsedExpr::new);
    }

    Err(crate::error::ExpressionError::SyntaxError(
        "expected SELECT statement".to_string(),
    ))
}
