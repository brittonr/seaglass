#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(clippy::module_name_repetitions)]
#![allow(unknown_lints)]
//! Automerge CRDT document layer for Seaglass.
//!
//! Provides typed, versioned document wrappers around `automerge::AutoCommit`
//! for pipeline state, editor graphs, validation rule libraries, and mapping
//! schemas. Each document type supports:
//!
//! - Typed mutation API (no raw Automerge key juggling)
//! - Hydrate (Rust struct → Automerge doc) and materialize (Automerge doc → Rust struct)
//! - Undo/redo via saved heads snapshots
//! - Binary persistence (`save()` / `load()`)
//! - Merge for conflict-free collaboration
//!
//! Does NOT depend on: dioxus, dioxus-radio, polars, web-sys.

pub mod common;
mod crdtbatch;
pub mod mapping;
pub mod pipeline;
pub mod project;
pub mod rules;

pub mod sync {
    pub use crate::crdtbatch::*;
}

pub mod sync_owner {
    pub use crate::crdtbatch::*;
}

pub mod common_owner {
    pub use crate::common::*;
}

pub mod mapping_owner {
    pub use crate::mapping::{validation_owner, MappingSchemaDocument};
}

pub mod pipeline_owner {
    pub use crate::pipeline::*;
}

pub mod project_owner {
    pub use crate::project::*;
}

pub mod rules_owner {
    pub use crate::rules::*;
}

// Re-export automerge::ChangeHash so consumers don't need automerge as a direct dep
pub use automerge::ChangeHash;
