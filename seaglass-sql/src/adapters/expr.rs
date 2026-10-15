//! Functional core: adapter converting expressions to Polars.

use polars::prelude::*;

/// Adapter for converting between seaglass-sql and Polars expressions
pub struct ExpressionAdapter;

impl ExpressionAdapter {
    /// Create a new expression adapter
    pub fn new() -> Self {
        Self
    }

    /// Analyze an expression into backend-neutral facts.
    pub fn analyze(
        &self,
        expression: &str,
    ) -> crate::error::Result<crate::engine::expression_core::SqlExpressionFacts> {
        crate::engine::expression_core::analyze_expression(expression)
    }

    /// Parse an expression string into a ParsedExpr.
    /// Tiger Style: No memory leaks - proper lifetime management.
    pub fn parse(&self, expression: &str) -> crate::error::Result<crate::engine::ParsedExpr> {
        crate::engine::expression_core::expression_backend_input(expression)
            .map(|input| input.into_parsed())
    }

    /// Convert a ParsedExpr to a Polars expression.
    ///
    /// Deterministic by default: time-dependent SQL functions require
    /// `to_polars_expr_at(...)`.
    pub fn to_polars_expr(&self, expr: &crate::engine::ParsedExpr) -> crate::error::Result<Expr> {
        crate::engine::polars_translator::translate(expr.as_sqlparser_expr())
    }

    /// Convert a ParsedExpr to a Polars expression with an explicit timestamp input.
    pub fn to_polars_expr_at(
        &self,
        expr: &crate::engine::ParsedExpr,
        now_utc: chrono::DateTime<chrono::Utc>,
    ) -> crate::error::Result<Expr> {
        crate::engine::polars_translator::translate_at(expr.as_sqlparser_expr(), now_utc)
    }

    /// Parse and convert an expression string directly to Polars.
    pub fn parse_to_polars(&self, expression: &str) -> crate::error::Result<Expr> {
        let input = crate::engine::expression_core::expression_backend_input(expression)?;
        debug_assert!(!input.facts().canonical_sql().is_empty());
        self.to_polars_expr(input.parsed())
    }

    /// Parse and convert an expression string directly to Polars with an explicit timestamp input.
    pub fn parse_to_polars_at(
        &self,
        expression: &str,
        now_utc: chrono::DateTime<chrono::Utc>,
    ) -> crate::error::Result<Expr> {
        let input = crate::engine::expression_core::expression_backend_input(expression)?;
        debug_assert!(!input.facts().canonical_sql().is_empty());
        self.to_polars_expr_at(input.parsed(), now_utc)
    }

    /// Extract column names from a parsed expression
    pub fn extract_columns(&self, expr: &crate::engine::ParsedExpr) -> Vec<String> {
        let mut columns = expr.extract_columns();
        columns.sort();
        columns.dedup();
        columns
    }
}

impl Default for ExpressionAdapter {
    fn default() -> Self {
        Self::new()
    }
}
