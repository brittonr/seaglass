//! Functional core: pure expression evaluation against polars::prelude::DataFrame rows.

use polars::prelude::ChunkAgg;

/// Tiger Style: fixed recursion bound for user-authored validation expressions.
pub const MAX_VALIDATION_EXPRESSION_DEPTH: u32 = 64;

struct BinaryInput<'a> {
    left: &'a super::validation_types::ValidationExpression,
    operator: &'a str,
    right: &'a super::validation_types::ValidationExpression,
}

/// Expression evaluator for custom validation rules
pub struct ExpressionEvaluator;

include!("eval/core.rs");
include!("eval/functions.rs");
include!("eval/operators.rs");
