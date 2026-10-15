//! SqlEngine trait — the core abstraction for SQL parsing and evaluation.
//!
//! # FCIS: Functional Core
//!
//! Pure trait definition with no side effects. Single implementation
//! handles all targets (native + WASM) using sqlparser + Polars lazy ops.

/// Platform-agnostic SQL engine for parsing expressions, converting
/// them to Polars lazy expressions, and executing full SQL queries.
///
/// Use `create_engine()` from the factory module to get an instance.
pub trait SqlEngine: Send + Sync {
    /// Parse a SQL expression string into a `ParsedExpr`.
    ///
    /// The input is a WHERE-clause fragment, not a full SELECT statement.
    /// Seaglass dialect extensions (MATCHES, ==) are normalized before parsing.
    fn parse_expression(&self, sql: &str) -> crate::error::Result<super::ParsedExpr>;

    /// Convert a parsed expression to a Polars lazy expression.
    ///
    /// The resulting `polars::prelude::Expr` can be used with `LazyFrame::filter()`,
    /// `LazyFrame::with_column()`, etc.
    fn to_polars_expr(
        &self,
        parsed: &super::ParsedExpr,
    ) -> crate::error::Result<polars::prelude::Expr>;

    /// Parse and convert in one step.
    fn parse_to_polars(&self, sql: &str) -> crate::error::Result<polars::prelude::Expr>;

    /// Extract column names referenced in a SQL expression.
    fn extract_columns(&self, sql: &str) -> crate::error::Result<Vec<String>>;

    /// Validate a SQL expression without converting it.
    /// Returns `Ok(())` if the expression is syntactically valid.
    fn validate(&self, sql: &str) -> crate::error::Result<()>;

    /// Register a Polars DataFrame as a named table for SQL queries.
    fn register_table(
        &mut self,
        name: &str,
        df: &polars::prelude::DataFrame,
    ) -> crate::error::Result<()>;

    /// Execute a full SQL query against registered tables.
    ///
    /// Tables must be registered first via `register_table()`.
    /// Supports SELECT, WHERE, GROUP BY, HAVING, ORDER BY, LIMIT,
    /// JOIN, CTEs, and UNION/INTERSECT/EXCEPT.
    fn execute_sql(&self, sql: &str) -> crate::error::Result<polars::prelude::DataFrame>;
}
