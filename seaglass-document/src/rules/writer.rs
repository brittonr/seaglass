//! Hydrate: rule library data → Automerge document.
//!
//! Works with `serde_json::Value` to avoid depending on seaglass-validation.
//! The caller serializes RuleLibrary/RuleCollection to JSON, then passes
//! the Value here. Materialize produces Value; the caller deserializes.

use crate::common::schema_helpers::*;

include!("writer/first.rs");
include!("writer/second.rs");
