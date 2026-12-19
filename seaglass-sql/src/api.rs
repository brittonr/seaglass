//! SQL engine abstraction layer.
//!
//! # FCIS: Functional Core
//!
//! This module defines the `SqlEngine` trait — a pure interface for parsing
//! SQL expressions and converting them to Polars expressions. The current
//! implementation uses sqlparser-rs plus a shared Polars-backed executor on
//! every target.
//!
//! The engine module replaces the hand-rolled lexer/parser/AST with
//! sqlparser's standard SQL parser, providing proper SQL compliance
//! while maintaining backward-compatible adapter APIs.
//!
//! # Usage
//!
//! ```ignore
//! use seaglass_sql::engine::{create_engine, SqlEngine};
//!
//! let engine = create_engine();
//! let polars_expr = engine.parse_to_polars("age > 18 AND status = 'active'")?;
//! ```

#[path = "sql/bridge.rs"]
mod bridge;
#[path = "sql/catalog.rs"]
mod catalog;
#[path = "sql/checks.rs"]
mod checks;
#[path = "sql/core.rs"]
mod core;
#[path = "sql/expression.rs"]
mod expression;
#[path = "sql/factory.rs"]
mod factory;
#[path = "sql/function_aliases.rs"]
pub(crate) mod function_aliases;
#[path = "engine/normalizer.rs"]
pub mod normalizer;
#[path = "sql/runner.rs"]
mod runner;
#[path = "sql/statements.rs"]
mod statements;
#[path = "sql/syntax.rs"]
mod syntax;
#[path = "sql/traits.rs"]
mod traits;
#[path = "sql/translator.rs"]
pub(crate) mod translator;

pub mod function_registry {
    pub use super::catalog::*;
}

pub mod parsed_expr {
    pub use super::expression::*;
}

pub mod polars_translator {
    pub use super::translator::*;
}

pub mod expression_core {
    pub use super::core::*;
}

pub mod sqlparser_bridge {
    pub use super::bridge::*;
}

pub mod statement_translator {
    pub use super::statements::*;
}

pub mod type_checker {
    pub use super::checks::*;
}

pub mod wasm_engine {
    pub use super::runner::*;
}

pub use crate::{create_engine, create_engine_at, WasmEngine};
pub use expression::ParsedExpr;
pub use runner::WasmRuntime;
pub use syntax::SeaglassDialect;
pub use traits::SqlEngine;

pub fn create() -> WasmRuntime {
    factory::create()
}

pub fn create_at(now_utc: chrono::DateTime<chrono::Utc>) -> WasmRuntime {
    factory::create_at(now_utc)
}
