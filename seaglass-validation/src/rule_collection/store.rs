//! Compatibility re-exports for document-backed rule collection storage.
//!
//! `seaglass-validation-document` owns the production `RuleDocument`-backed
//! service. This facade module preserves legacy
//! `seaglass_validation::rule_collection::{store, document_backed}` import paths
//! without keeping a second Automerge-backed service implementation.

pub use seaglass_validation_document::{
    CreateCollectionParams, DocumentBackedRuleService, DocumentStorageError,
};
