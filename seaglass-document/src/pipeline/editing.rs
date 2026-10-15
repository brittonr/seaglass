//! Typed mutation API for PipelineDocument.
//!
//! Each method writes directly into the Automerge document and invalidates
//! the materialized cache. The caller sees changes on the next `materialize()`.

use automerge::transaction::Transactable;
use automerge::ReadDoc;

use crate::common::schema_helpers::*;

include!("editing/first.rs");
include!("editing/second.rs");
