#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Document-backed rule collection storage for Seaglass validation.
//!
//! Wraps `RuleDocument` from seaglass-document and provides high-level
//! rule management operations backed by Automerge transactions.

pub mod document_backed;

pub use document_backed::{
    CreateCollectionParams, DocumentBackedRuleService, DocumentStorageError,
};
