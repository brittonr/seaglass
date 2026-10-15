//! Specialized data transformations used by other modules.
//!
//! This module contains three transformations that do not fit the standard
//! `implementations/data_ops` pattern:
//!
//! - **AggregateTransformation**: re-exported by `implementations/data_ops` and
//!   registered in the global registry via `init.rs`.
//! - **SqlQueryTransformation**: re-exported by `implementations/data_ops` and
//!   registered in the global registry via `init.rs`.
//! - **ConditionalSplitTransformation**: executor-managed. `apply_conditional_split()`
//!   is called directly by `seaglass-pipeline`'s node processor, bypassing the registry.

mod aggregate;
mod query;
pub mod split;

pub mod conditional_split {
    pub use super::split::*;
}

pub use aggregate::AggregateTransformation;
pub use query::SqlQueryTransformation;
pub use split::ConditionalSplitTransformation;
