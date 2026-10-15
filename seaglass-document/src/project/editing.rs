//! Typed graph mutation API for ProjectDocument.
//!
//! Each mutation writes to both the `editor_graph` and `pipeline` sub-trees
//! within the same AutoCommit, ensuring atomic undo via heads.

use automerge::transaction::Transactable;
use automerge::ReadDoc;

use crate::common::schema_helpers::*;

include!("editing/first.rs");
include!("editing/second.rs");
include!("editing/third.rs");
include!("editing/fourth.rs");
include!("editing/fifth.rs");
