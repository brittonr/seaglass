//! Materialize: Automerge document → Pipeline.
//!
//! Functional core: pure conversion from Automerge keys into Rust structs.

use automerge::ReadDoc;

use crate::common::schema_helpers::*;

include!("reader/first.rs");
include!("reader/second.rs");
include!("reader/third.rs");
include!("reader/fourth.rs");
include!("reader/fifth.rs");
