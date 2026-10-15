//! Apply incremental pipeline changes to a ProjectDocument.
//!
//! Imperative shell: maps each `PipelineChange` to Automerge mutations
//! using the same schema helpers as `PipelineDocument::mutations`.

use automerge::transaction::Transactable;
use automerge::ReadDoc;

use crate::common::schema_helpers::*;

include!("synchronization/first.rs");
include!("synchronization/second.rs");
