//! Statement translator — converts full SQL SELECT statements to Polars lazy operations.
//!
//! # FCIS: Functional Core
//!
//! Pure translation from `sqlparser::ast::Statement` to Polars `LazyFrame` pipeline.
//! Delegates individual expression translation to `polars_translator::translate()`.
//! No I/O, no side effects.
//!
//! Executes full SQL queries through Polars lazy operations. Every supported SQL
//! feature maps directly to a Polars lazy API call. Works on all targets including WASM.
//! SQL row-order contract: filters/projections preserve input order, joins use
//! Polars maintain-order joins, GROUP BY preserves first-seen group order, and
//! ORDER BY is stable for equal keys.

include!("plan/start.rs");
include!("plan/temporal_error.rs");
include!("plan/aggregate_detect.rs");
include!("plan/having.rs");
include!("plan/query.rs");
include!("plan/join.rs");
include!("plan/tail.rs");
include!("plan/order_by.rs");
