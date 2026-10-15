//! WASM-compatible SQL engine — works on all targets.
//!
//! # FCIS: Functional Core (with minimal state for table registry)
//!
//! Implements `SqlEngine` using sqlparser for parsing, polars translator
//! for expression conversion, and statement translator for full SQL
//! execution. No DataFusion, no tokio, no async — runs everywhere
//! including wasm32.

use super::traits::SqlEngine;

type DateTimeUtc = chrono::DateTime<chrono::Utc>;
type ParsedExpr = crate::engine::ParsedExpr;
type Result<T> = crate::error::Result<T>;
type TableMap = std::collections::HashMap<String, polars::prelude::DataFrame>;

/// SQL engine that works on all targets (native + WASM).
///
/// Uses sqlparser-rs for parsing, a hand-tuned translator for
/// expression conversion, and a statement-level translator for
/// full SQL execution via Polars lazy operations.
pub struct WasmRuntime {
    tables: TableMap,
    now_utc: DateTimeUtc,
}

impl WasmRuntime {
    /// Imperative shell convenience: capture wall-clock time once at engine creation.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambient_clock,
            reason = "WasmEngine::new is an imperative shell convenience constructor"
        )
    )]
    pub fn new() -> Self {
        Self::new_at(chrono::Utc::now())
    }

    /// Functional core constructor with explicit timestamp input.
    pub fn new_at(now_utc: DateTimeUtc) -> Self {
        Self {
            tables: TableMap::new(),
            now_utc,
        }
    }
}

impl Default for WasmRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl SqlEngine for WasmRuntime {
    fn parse_expression(&self, sql: &str) -> Result<ParsedExpr> {
        let normalized = crate::engine::normalizer::normalize(sql);
        crate::engine::sqlparser_bridge::parse_expression(&normalized)
    }

    fn to_polars_expr(&self, parsed: &ParsedExpr) -> Result<polars::prelude::Expr> {
        crate::engine::polars_translator::translate_at(parsed.as_sqlparser_expr(), self.now_utc)
    }

    fn parse_to_polars(&self, sql: &str) -> Result<polars::prelude::Expr> {
        let parsed = self.parse_expression(sql)?;
        self.to_polars_expr(&parsed)
    }

    fn extract_columns(&self, sql: &str) -> Result<Vec<String>> {
        let parsed = self.parse_expression(sql)?;
        Ok(parsed.extract_columns())
    }

    fn validate(&self, sql: &str) -> Result<()> {
        // Tiger Style: validate by parsing; the parsed expression itself is not needed.
        self.parse_expression(sql)?;
        Ok(())
    }

    fn register_table(&mut self, name: &str, df: &polars::prelude::DataFrame) -> Result<()> {
        self.tables.insert(name.to_lowercase(), df.clone());
        Ok(())
    }

    fn execute_sql(&self, sql: &str) -> Result<polars::prelude::DataFrame> {
        crate::engine::statement_translator::execute_at(sql, &self.tables, self.now_utc)
    }
}
