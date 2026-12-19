//! Functional core: adapter for expression-based validation rules.
//!
//! This module provides row-by-row validation with support for aggregate and window functions.
//! Aggregates and windows are pre-computed and passed via `ValidationContext`, enabling
//! efficient validation across large datasets.

include!("eval/cache.rs");
include!("eval/state.rs");

/// In-memory evaluator for validation expressions
pub struct ValidationEvaluator;

include!("eval/core.rs");
include!("eval/predicate.rs");
include!("eval/ops.rs");
include!("eval/calls/temporal.rs");
include!("eval/calls/datediff.rs");
include!("eval/calls/dateadd.rs");
include!("eval/calls/datepart.rs");
include!("eval/calls/interval.rs");
include!("eval/calls/timebucket.rs");
include!("eval/calls/calendar.rs");
include!("eval/calls/numeric.rs");
include!("eval/calls/promote.rs");
include!("eval/calls/textutil.rs");
include!("eval/calls/texttrim.rs");
include!("eval/calls/textops.rs");
include!("eval/calls/textsearch.rs");
include!("eval/calls/render.rs");
include!("eval/calls/jsonpath.rs");
include!("eval/calls/liststats.rs");
include!("eval/calls/listagg.rs");
include!("eval/calls.rs");
include!("eval/math/operations.rs");
include!("eval/math/comparison.rs");

include!("eval/facade.rs");

#[cfg(test)]
mod tests {
    include!("eval/tests.rs");
}
