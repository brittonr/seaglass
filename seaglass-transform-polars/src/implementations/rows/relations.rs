//! Join transformation — combine two DataFrames by matching key columns.
//!
//! # FCIS: Functional Core
//!
//! Pure transformation: `execute_join()` takes a typed join request and
//! returns the joined result. No I/O, no side effects.
//! The executor resolves both input DataFrames and calls this function.
//! Seaglass promises deterministic row order for joins: inner, left, and full
//! joins preserve left-input row order; right joins preserve right-input row
//! order; cross joins use Polars' deterministic left-major cartesian order.
//!
//! The `JoinTransformation` struct implements `TransformationDefinition` for
//! metadata and parameter validation. Its `execute()` returns a marker
//! expression (like Sort/Deduplicate) — the actual join is handled by
//! the executor since it requires two DataFrames.

use crate::registry::*;
use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
type HashMap<K, V> = std::collections::HashMap<K, V>;

/// Tiger Style: Maximum number of join key columns.
const MAX_JOIN_KEYS: usize = 16;

/// Tiger Style: Cross join row count warning threshold.
const CROSS_JOIN_WARNING_THRESHOLD: u64 = 10_000;

/// Tiger Style: Maximum bytes accepted for join-key JSON arrays.
const MAX_COLUMN_LIST_JSON_BYTES: usize = 10_000;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
    )
)]
fn maximum_parameter_entries_as_usize(maximum_parameter_entries: u32) -> usize {
    match usize::try_from(maximum_parameter_entries) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    }
}

/// Join type selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinKind {
    Inner,
    Left,
    Right,
    Full,
    Cross,
}

impl JoinKind {
    /// Parse from string parameter value.
    pub fn from_str_param(s: &str) -> Result<Self, seaglass_types::errors::SchemaError> {
        match s.to_lowercase().as_str() {
            "inner" => Ok(Self::Inner),
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            "full" | "outer" | "full_outer" => Ok(Self::Full),
            "cross" => Ok(Self::Cross),
            other => Err(seaglass_types::errors::SchemaError::InvalidParameterValue {
                parameter: "join_type".to_string(),
                value: other.to_string(),
                reason: "Must be one of: inner, left, right, full, cross".to_string(),
            }),
        }
    }
}

/// Typed request for executing a join between two DataFrames.
pub struct JoinExecution<'a> {
    pub left: &'a DataFrame,
    pub right: &'a DataFrame,
    pub join_kind: JoinKind,
    pub left_on: &'a [String],
    pub right_on: &'a [String],
    pub suffix: &'a str,
}

struct StandardJoinExecution<'a> {
    left: &'a DataFrame,
    right: &'a DataFrame,
    join_kind: JoinKind,
    left_exprs: Vec<Expr>,
    right_exprs: Vec<Expr>,
    suffix: &'a str,
}

// Execute a join between two DataFrames.
//
// Functional core: pure computation, no I/O.
include!("relations/execute.rs");
include!("relations/params.rs");
include!("relations/definition.rs");

#[cfg(test)]
mod tests;
