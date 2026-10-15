//! Functional core: pure conditional transformation logic

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

// ConditionalReplace transformation - replace values based on conditions
include!("branches/replace.rs");
include!("branches/transform.rs");
include!("branches/cast.rs");
include!("branches/null.rs");

/// Build all Polars-backed conditional transformations in deterministic registration order.
pub fn conditional_transformations() -> Vec<(&'static str, crate::registry::BoxedTransformation)> {
    vec![
        (
            "ConditionalReplace",
            Box::new(ConditionalReplaceTransformation),
        ),
        (
            "ConditionalTransform",
            Box::new(ConditionalTransformTransformation),
        ),
        ("ConditionalCast", Box::new(ConditionalCastTransformation)),
        ("ConditionalNull", Box::new(ConditionalNullTransformation)),
    ]
}
