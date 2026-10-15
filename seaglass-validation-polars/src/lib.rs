#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Polars adapter for Seaglass validation.
//!
//! This crate owns dataframe access, dtype conversion, statistical extraction,
//! and backend-error translation. Validation policy remains in
//! `seaglass-validation-core`.

pub mod analysis;
pub mod execution;
pub mod formula;
pub mod parity;
pub mod tabular;

pub use analysis::StatisticalAnalyzer;
pub use execution::AdvancedValidationEngine;
pub use formula::ExpressionEvaluator;
pub use parity::{PipelineComparison, PolarsCrossPipelineValidator};
pub use tabular::PolarsValidationTable;
