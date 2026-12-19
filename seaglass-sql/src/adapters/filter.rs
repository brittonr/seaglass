//! Functional core: WHERE clause parsing adapter.
//!
//! Uses the new sqlparser-based engine for parsing and translating
//! SQL expressions to Polars. The public API is unchanged — consumers
//! call the same methods as before.
//!
//! r[impl expressions.trait-seams.sql-engine-injection]
//! r[impl expressions.trait-seams.sql-engine-injection.explicit]
//! r[verify expressions.trait-seams.sql-engine-injection.default-parity]
//! r[verify expressions.trait-seams.sql-engine-injection.failure]

use polars::prelude::*;

/// Adapter for parsing WHERE clause strings into Polars expressions.
///
/// Uses the sqlparser-based engine internally. All Seaglass dialect
/// extensions (MATCHES, ==, IN [...]) are normalized before parsing.
pub struct WhereClauseAdapter {
    engine: crate::engine::WasmEngine,
}

impl WhereClauseAdapter {
    /// Create a new WHERE clause adapter.
    pub fn new() -> Self {
        Self::with_engine(crate::engine::create_engine())
    }

    /// Create a WHERE clause adapter from an explicit engine.
    pub fn with_engine(engine: crate::engine::WasmEngine) -> Self {
        Self { engine }
    }

    /// Parse a WHERE clause string into a Polars expression.
    pub fn parse_condition(&self, condition: &str) -> crate::error::Result<Expr> {
        parse_condition_with_engine(&self.engine, condition)
    }

    /// Parse a WHERE clause and extract column names.
    /// Results are sorted and deduplicated for consistency.
    pub fn extract_columns(&self, where_clause: &str) -> crate::error::Result<Vec<String>> {
        extract_columns_with_engine(&self.engine, where_clause)
    }

    /// Validate a WHERE clause without executing it.
    pub fn validate(&self, where_clause: &str) -> crate::error::Result<()> {
        validate_with_engine(&self.engine, where_clause)
    }

    /// Parse complex WHERE clause with proper operator precedence.
    ///
    /// Handles AND/OR/NOT, comparison operators, IN, BETWEEN, LIKE,
    /// IS NULL/IS NOT NULL, and MATCHES (regex).
    pub fn parse_where_clause(&self, where_clause: &str) -> crate::error::Result<Expr> {
        self.parse_condition(where_clause)
    }

    /// Normalize Seaglass dialect extensions to standard SQL.
    pub fn normalize_operators(&self, condition: &str) -> String {
        crate::engine::normalizer::normalize(condition)
    }
}

impl Default for WhereClauseAdapter {
    fn default() -> Self {
        Self::new()
    }
}

/// A rule `condition` limited to the rows `scope` selects: a row the scope does not
/// select (false or NULL) passes without evaluating the condition. The executor and
/// the synthetic-data verifier share this so a validation `where_clause` means one thing.
pub fn scoped_condition(condition: Expr, scope: Expr) -> Expr {
    when(scope.fill_null(lit(false)))
        .then(condition)
        .otherwise(lit(true))
}

/// Parse a WHERE clause string with an explicit SQL engine.
pub fn parse_condition_with_engine<E: crate::engine::SqlEngine + ?Sized>(
    sql_engine: &E,
    condition: &str,
) -> crate::error::Result<Expr> {
    if condition.trim().is_empty() {
        return Ok(lit(true));
    }
    sql_engine.parse_to_polars(condition)
}

/// Parse a WHERE clause and extract sorted, deduplicated column names with an explicit SQL engine.
pub fn extract_columns_with_engine<E: crate::engine::SqlEngine + ?Sized>(
    sql_engine: &E,
    where_clause: &str,
) -> crate::error::Result<Vec<String>> {
    if where_clause.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut cols = sql_engine.extract_columns(where_clause)?;
    cols.sort();
    cols.dedup();
    Ok(cols)
}

/// Validate a WHERE clause with an explicit SQL engine.
pub fn validate_with_engine<E: crate::engine::SqlEngine + ?Sized>(
    sql_engine: &E,
    where_clause: &str,
) -> crate::error::Result<()> {
    if where_clause.trim().is_empty() {
        return Ok(());
    }
    sql_engine.validate(where_clause)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAILING_ENGINE_MESSAGE: &str = "injected SQL engine failure";
    const VALID_WHERE_CLAUSE: &str = "price > 10 AND status = 'active'";
    const FIRST_SORTED_COLUMN: &str = "price";
    const SECOND_SORTED_COLUMN: &str = "status";

    #[test]
    fn explicit_engine_helpers_accept_default_engine() {
        let sql_engine = crate::engine::create_engine();
        let parsed = parse_condition_with_engine(&sql_engine, VALID_WHERE_CLAUSE);
        let columns = extract_columns_with_engine(&sql_engine, VALID_WHERE_CLAUSE)
            .expect("default engine should extract columns");
        let validation = validate_with_engine(&sql_engine, VALID_WHERE_CLAUSE);

        assert!(
            parsed.is_ok(),
            "default engine should parse WHERE clause: {parsed:?}"
        );
        assert_eq!(
            columns,
            vec![
                FIRST_SORTED_COLUMN.to_string(),
                SECOND_SORTED_COLUMN.to_string()
            ]
        );
        assert!(
            validation.is_ok(),
            "default engine should validate WHERE clause: {validation:?}"
        );
    }

    #[test]
    fn default_adapter_uses_same_engine_path_as_explicit_adapter() {
        let default_adapter = WhereClauseAdapter::new();
        let explicit_adapter = WhereClauseAdapter::with_engine(crate::engine::create_engine());

        assert!(default_adapter.parse_condition(VALID_WHERE_CLAUSE).is_ok());
        assert!(explicit_adapter.parse_condition(VALID_WHERE_CLAUSE).is_ok());
    }

    #[test]
    fn validation_compiles_match_patterns_instead_of_waiting_for_a_row() {
        // Validation parsed the expression but never translated it, so a bad `MATCHES` pattern
        // was refused only when the condition evaluated on a row.
        let adapter = WhereClauseAdapter::new();
        assert!(adapter.validate("email MATCHES '^[^@]+@'").is_ok());
        let error = adapter
            .validate("email MATCHES '('")
            .expect_err("an invalid pattern must fail validation");
        assert!(
            error.to_string().contains("Invalid regex pattern"),
            "{error}"
        );
    }

    #[test]
    fn failing_engine_errors_propagate_from_explicit_helpers() {
        let sql_engine = FailingSqlEngine;

        assert_error_contains(parse_condition_with_engine(&sql_engine, VALID_WHERE_CLAUSE));
        assert_error_contains(extract_columns_with_engine(&sql_engine, VALID_WHERE_CLAUSE));
        assert_error_contains(validate_with_engine(&sql_engine, VALID_WHERE_CLAUSE));
    }

    fn assert_error_contains<T>(result: crate::error::Result<T>) {
        let error = match result {
            Ok(_) => panic!("failing engine should return an error"),
            Err(error) => error,
        };

        assert!(
            error.to_string().contains(FAILING_ENGINE_MESSAGE),
            "error should include injected failure: {error}"
        );
    }

    struct FailingSqlEngine;

    impl crate::engine::SqlEngine for FailingSqlEngine {
        fn parse_expression(&self, _sql: &str) -> crate::error::Result<crate::engine::ParsedExpr> {
            Err(failing_engine_error())
        }

        fn to_polars_expr(
            &self,
            _parsed: &crate::engine::ParsedExpr,
        ) -> crate::error::Result<Expr> {
            Err(failing_engine_error())
        }

        fn parse_to_polars(&self, _sql: &str) -> crate::error::Result<Expr> {
            Err(failing_engine_error())
        }

        fn extract_columns(&self, _sql: &str) -> crate::error::Result<Vec<String>> {
            Err(failing_engine_error())
        }

        fn validate(&self, _sql: &str) -> crate::error::Result<()> {
            Err(failing_engine_error())
        }

        fn register_table(
            &mut self,
            _name: &str,
            _df: &polars::prelude::DataFrame,
        ) -> crate::error::Result<()> {
            Err(failing_engine_error())
        }

        fn execute_sql(&self, _sql: &str) -> crate::error::Result<polars::prelude::DataFrame> {
            Err(failing_engine_error())
        }
    }

    fn failing_engine_error() -> crate::error::ExpressionError {
        crate::error::ExpressionError::SyntaxError(FAILING_ENGINE_MESSAGE.to_string())
    }
}
