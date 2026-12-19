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
        PipelineValidationError::InvalidExpression(format!("{e}; expression: {condition}"))
    })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_syntax_error_is_reported_as_an_invalid_expression() {
        // The condition is a SQL predicate, not a regex: reporting it as `Invalid pattern`
        // pointed the operator at the wrong field.
        let error = validate_condition("MATCHES(name, '^A')")
            .expect_err("the function form is not a predicate");
        assert!(matches!(
            error,
            PipelineValidationError::InvalidExpression(_)
        ));
        assert!(
            error.to_string().contains("Invalid condition expression"),
            "{error}"
        );
        assert!(error.to_string().contains("MATCHES(name"), "{error}");
        // One line: shells escape embedded newlines into a literal `\n`.
        assert!(!error.to_string().contains('\n'), "{error}");
    }

    #[test]
    fn supported_predicates_still_validate() {
        for condition in [
            "amount > 0",
            "name MATCHES '^A'",
            "name IS NULL",
            "amount BETWEEN 1 AND 3",
            "LENGTH(name) > 3",
        ] {
            assert!(validate_condition(condition).is_ok(), "{condition}");
        }
    }
}
