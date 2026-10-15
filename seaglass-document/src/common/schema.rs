//! Typed accessors for Automerge document keys.
//!
//! Functional core: pure read/write helpers with no knowledge of
//! Seaglass domain types. Operates on `AutoCommit` + `ObjId`.

use automerge::transaction::Transactable;
use automerge::ReadDoc;

// ---------------------------------------------------------------------------
// Readers
// ---------------------------------------------------------------------------

include!("schema/first.rs");
include!("schema/second.rs");
include!("schema/third.rs");
