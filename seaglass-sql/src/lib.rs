#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::underscore_in_module_filename,
        tigerstyle::path_segment_repetition,
        tigerstyle::missing_const_fn,
        tigerstyle::ambiguous_params,
        reason = "SQL autocomplete and Polars translator APIs preserve SQL-domain compatibility names; shared oracle comparison uses non-const slice iteration and numeric parsing while remaining pure and deterministic"
    )
)]
//! SQL expression engine for Seaglass data transformation pipelines.
//!
//! # FCIS: Functional Core
//!
//! This entire crate is **functional core** — all modules contain pure functions
//! with no I/O, no logging, and no side effects. Expression parsing, evaluation,
//! and type inference are all pure transformations.
//!
//! # Architecture
//!
//! The `engine` module provides the sqlparser-based SQL engine:
//! - `SqlEngine` trait — platform-agnostic parsing and evaluation
//! - `ParsedExpr` — wrapper around sqlparser's AST
//! - `SeaglassDialect` — SQL dialect configuration
//! - `expression_core` — backend-neutral expression facts before backend translation
//! - `polars_translator` — sqlparser AST → Polars expressions
//! - `normalizer` — Seaglass dialect extensions → standard SQL
//!
//! The `adapters` module provides consumer-facing APIs:
//! - `WhereClauseAdapter` — WHERE clause parsing for pipeline filtering
//! - `ValidationAdapter` — in-memory expression evaluation for validation rules
//! - `ExpressionAdapter` — parse + translate expressions
//! - `TransformationAdapter` — expression-based transformations
//!
//! This crate provides a SQL expression language that can be used for:
//! - Data filtering (WHERE clauses)
//! - Data validation (validation rules)
//! - Data transformation (computed columns)
//! - Full SQL queries (SELECT/GROUP BY/JOIN) through the shared Polars-backed engine

pub mod adapters;
pub mod autocomplete;
mod cases;
mod character_cast;
mod diagnostics;
#[path = "api.rs"]
pub mod engine;
#[doc(hidden)]
pub mod oracle_support;
mod templates;

pub mod case_expressions {
    pub use super::cases::*;
}

pub mod error {
    pub use super::diagnostics::*;
}

pub mod where_templates {
    pub use super::templates::*;
}

pub mod normalizer_owner {
    pub use crate::engine::normalizer::normalize;
}

pub mod parser_owner {
    pub use crate::engine::sqlparser_bridge::parse_expression;
    pub use crate::{parse_sql, ParsedExpr};
}

mod decimal_fold;
mod row_values;
mod function_rewrites;
mod sql_lambda;
mod quantified;

pub mod translator_owner {
    pub use crate::engine::polars_translator::{translate, translate_at};
    pub use crate::{to_polars, to_polars_at};
}

pub mod function_owner {
    pub use crate::engine::function_registry::{self, FunctionSignature};
}

pub mod diagnostics_owner {
    pub use crate::error::{ExpressionError, Result};
}

pub mod time_context_owner {
    pub use crate::{create_engine_at, to_polars_at};
}

pub use adapters::validation_adapter::{ValidationRule, MAX_VALIDATION_EXPRESSION_DEPTH};
pub use adapters::{
    AdapterValue, ExpressionAdapter, ExpressionTransformation, TransformationAdapter,
    ValidationAdapter, ValidationContext, WhereClauseAdapter, scoped_condition,
};
pub use cases::{insert_else_clause, insert_when_clause};
pub use engine::expression_core::{analyze_expression, SqlExpressionFacts};
pub use engine::function_registry::{self, FunctionSignature};
pub use engine::type_checker::{self, ExprType, Schema, TypeError};
pub type TypeSchema = Schema;
pub use engine::ParsedExpr;
pub use error::{ExpressionError, Result};
pub type WasmEngine = engine::WasmRuntime;

pub fn create_engine() -> WasmEngine {
    engine::create()
}

pub fn create_engine_at(now_utc: chrono::DateTime<chrono::Utc>) -> WasmEngine {
    engine::create_at(now_utc)
}

/// Parse a SQL expression using the sqlparser-based engine.
///
/// Normalizes Seaglass dialect extensions (==, MATCHES, IN [...]) to
/// standard SQL, then parses via sqlparser. Returns a `ParsedExpr`
/// wrapping a `sqlparser::ast::Expr`.
pub fn parse_sql(input: &str) -> Result<ParsedExpr> {
    let normalized = engine::normalizer::normalize(input);
    engine::sqlparser_bridge::parse_expression(&normalized)
}

/// Translate a `ParsedExpr` (sqlparser AST) to a Polars expression.
pub fn to_polars(expr: &ParsedExpr) -> Result<polars::prelude::Expr> {
    adapters::ExpressionAdapter::new().to_polars_expr(expr)
}

/// Translate a `ParsedExpr` to a Polars expression with an explicit timestamp input.
pub fn to_polars_at(
    expr: &ParsedExpr,
    now_utc: chrono::DateTime<chrono::Utc>,
) -> Result<polars::prelude::Expr> {
    adapters::ExpressionAdapter::new().to_polars_expr_at(expr, now_utc)
}

#[cfg(test)]
mod owner_export_tests {
    use super::*;

    const EQUALITY_QUERY: &str = "status == 'active'";
    const MATCHES_QUERY: &str = "name MATCHES '^A'";
    const STRING_LITERAL_QUERY: &str = "note = 'a == b'";
    const AGE_PREDICATE: &str = "age > 18";
    const CURRENT_DATE_PREDICATE: &str = "created_at < CURRENT_DATE";
    const DIALECT_PREDICATE: &str = "status == 'active' AND age > 18";
    const NORMALIZED_DIALECT_PREDICATE: &str = "status = 'active' AND age > 18";
    const FIRST_ANALYSIS_COLUMN: &str = "age";
    const SECOND_ANALYSIS_COLUMN: &str = "status";

    #[test]
    fn normalizer_owner_rewrites_seaglass_equality_and_matches() {
        let equality = normalizer_owner::normalize(EQUALITY_QUERY);
        let matches = normalizer_owner::normalize(MATCHES_QUERY);

        assert_eq!(equality, "status = 'active'");
        assert_eq!(matches, "name SIMILAR TO '^A'");
    }

    #[test]
    fn normalizer_owner_preserves_string_literal_contents() {
        let normalized = normalizer_owner::normalize(STRING_LITERAL_QUERY);

        assert_eq!(normalized, STRING_LITERAL_QUERY);
    }

    #[test]
    fn root_expression_analysis_returns_backend_neutral_facts() {
        let facts = analyze_expression(DIALECT_PREDICATE)
            .expect("valid predicate should produce backend-neutral facts");

        assert_eq!(facts.normalized_sql(), NORMALIZED_DIALECT_PREDICATE);
        assert_eq!(
            facts.columns(),
            &[
                FIRST_ANALYSIS_COLUMN.to_string(),
                SECOND_ANALYSIS_COLUMN.to_string(),
            ]
        );
    }

    #[test]
    fn root_polars_translation_uses_expression_adapter_owner() {
        let parsed = parse_sql(AGE_PREDICATE).expect("valid predicate should parse");
        let adapter = adapters::ExpressionAdapter::new();

        let root_expr = to_polars(&parsed);
        let adapter_expr = adapter.to_polars_expr(&parsed);

        assert!(root_expr.is_ok());
        assert!(adapter_expr.is_ok());
    }

    #[test]
    fn root_polars_translation_requires_explicit_time_context() {
        let parsed = parse_sql(CURRENT_DATE_PREDICATE).expect("date predicate should parse");

        let translated = to_polars(&parsed);

        let Err(error) = translated else {
            panic!("CURRENT_DATE lowering should require explicit timestamp context");
        };
        assert!(error
            .to_string()
            .contains("requires explicit timestamp context"));
    }
}
