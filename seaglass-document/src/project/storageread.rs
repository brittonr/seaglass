//! Materialize: Automerge document sub-tree → EditorGraph.
//!
//! Functional core: pure conversion. Rebuilds derived fields
//! (`port_owner`, `next_port_id`) from the stored node/port data.

use automerge::ReadDoc;

use crate::common::schema_helpers::*;

include!("storageread/first.rs");
include!("storageread/second.rs");
include!("storageread/third.rs");
include!("storageread/fourth.rs");
