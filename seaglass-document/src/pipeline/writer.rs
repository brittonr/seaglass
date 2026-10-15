//! Hydrate: Pipeline → Automerge document.
//!
//! Functional core: pure conversion from Rust structs into Automerge keys.

use crate::common::schema_helpers::*;

include!("writer/first.rs");
include!("writer/second.rs");
include!("writer/third.rs");
