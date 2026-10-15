//! Backend-neutral SQL expression facts for selected adapter paths.
//!
//! This module owns parser-backed semantic facts that do not expose Polars
//! types. Polars translation remains in the expression adapter and translator
//! modules.

type ParsedExpr = crate::engine::ParsedExpr;
type Result<T> = crate::error::Result<T>;

/// Backend-neutral facts derived from a SQL expression before backend lowering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlExpressionFacts {
    normalized_sql: String,
    canonical_sql: String,
    columns: Vec<String>,
}

impl SqlExpressionFacts {
    /// SQL after Seaglass dialect normalization and before backend translation.
    pub fn normalized_sql(&self) -> &str {
        &self.normalized_sql
    }

    /// Parser-rendered SQL expression text.
    pub fn canonical_sql(&self) -> &str {
        &self.canonical_sql
    }

    /// Sorted and deduplicated column names referenced by the expression.
    pub fn columns(&self) -> &[String] {
        &self.columns
    }
}

/// Analyze an expression into backend-neutral facts.
pub fn analyze_expression(expression: &str) -> Result<SqlExpressionFacts> {
    let input = expression_backend_input(expression)?;
    Ok(input.into_facts())
}

pub(crate) struct ExpressionBackendInput {
    facts: SqlExpressionFacts,
    parsed: ParsedExpr,
}

impl ExpressionBackendInput {
    pub(crate) fn facts(&self) -> &SqlExpressionFacts {
        &self.facts
    }

    pub(crate) fn parsed(&self) -> &ParsedExpr {
        &self.parsed
    }

    pub(crate) fn into_facts(self) -> SqlExpressionFacts {
        self.facts
    }

    pub(crate) fn into_parsed(self) -> ParsedExpr {
        self.parsed
    }
}

pub(crate) fn expression_backend_input(expression: &str) -> Result<ExpressionBackendInput> {
    let normalized_sql = crate::engine::normalizer::normalize(expression);
    let parsed = crate::engine::sqlparser_bridge::parse_expression(&normalized_sql)?;
    let facts = facts_from_parts(normalized_sql, &parsed);
    Ok(ExpressionBackendInput { facts, parsed })
}

fn facts_from_parts(normalized_sql: String, parsed: &ParsedExpr) -> SqlExpressionFacts {
    let canonical_sql = parsed.to_string();
    let columns = sorted_unique_columns(parsed.extract_columns());
    SqlExpressionFacts {
        normalized_sql,
        canonical_sql,
        columns,
    }
}

fn sorted_unique_columns(mut columns: Vec<String>) -> Vec<String> {
    columns.sort();
    columns.dedup();
    columns
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIALECT_EXPRESSION: &str = "status == 'active' AND price > tax";
    const NORMALIZED_EXPRESSION: &str = "status = 'active' AND price > tax";
    const FIRST_COLUMN: &str = "price";
    const SECOND_COLUMN: &str = "status";
    const THIRD_COLUMN: &str = "tax";
    const MALFORMED_EXPRESSION: &str = ">>>";

    #[test]
    fn analyze_expression_returns_backend_neutral_facts() {
        let facts = analyze_expression(DIALECT_EXPRESSION)
            .expect("valid expression should produce backend-neutral facts");

        assert_eq!(facts.normalized_sql(), NORMALIZED_EXPRESSION);
        assert!(
            facts.canonical_sql().contains("status"),
            "canonical SQL should describe the parsed expression: {facts:?}"
        );
        assert_eq!(
            facts.columns(),
            &[
                FIRST_COLUMN.to_string(),
                SECOND_COLUMN.to_string(),
                THIRD_COLUMN.to_string(),
            ]
        );
    }

    #[test]
    fn analyze_expression_rejects_malformed_sql() {
        let result = analyze_expression(MALFORMED_EXPRESSION);

        assert!(result.is_err(), "malformed SQL should fail explicitly");
    }
}
