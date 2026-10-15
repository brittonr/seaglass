//! Condition expression validation.
//!
//! Delegates to the SQL engine's WhereClauseAdapter for actual parsing.
//! This catches syntax errors at pipeline load time rather than at execution time.

use super::error::PipelineValidationError;

/// Validates a condition expression by parsing it through the SQL engine.
///
/// Supports the full SQL expression grammar: comparisons, BETWEEN, IN (...),
/// IS NULL / IS NOT NULL, MATCHES (regex), LIKE, CAST, LENGTH, CASE WHEN,
/// AND/OR/NOT, and aggregate expressions.
pub fn validate_condition(condition: &str) -> Result<(), PipelineValidationError> {
    // Skip validation for aggregate expressions — they use a different parser path.
    if crate::executor::aggregate_validation::contains_aggregate_expression(condition) {
        return Ok(());
    }

    let adapter = seaglass_sql::WhereClauseAdapter::new();
    let _expr = adapter.parse_where_clause(condition).map_err(|e| {
        PipelineValidationError::InvalidPattern(format!(
            "Invalid condition expression: {e}\n  expression: {condition}"
        ))
    })?;

    Ok(())
}
