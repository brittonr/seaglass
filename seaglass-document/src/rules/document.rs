//! RuleDocument — Automerge-backed rule library.
//!
//! Works with serde_json::Value to avoid depending on seaglass-validation.
//! The caller serializes RuleLibrary to JSON before passing to this document,
//! and deserializes the materialized Value back.

use automerge::transaction::Transactable;
use automerge::ReadDoc;

use crate::common::cached_document::AutomergeDocumentSpec;
use crate::common::schema_helpers::*;

include!("document/first.rs");
include!("document/second.rs");
include!("document/merge.rs");
