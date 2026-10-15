//! Shared document infrastructure.
//!
//! Reusable across all document types: error handling, undo/redo,
//! persistence wrappers, and typed Automerge key accessors.

pub mod diff;
pub mod error;
pub mod lifecycle;
pub mod persistence;
pub mod schema;
pub mod schema_helpers {
    pub use super::schema::*;
}
pub mod history;
#[path = "historytests.rs"]
mod historytests;

pub mod cached_document {
    pub use super::lifecycle::*;
}
pub mod undo_manager {
    pub use super::history::*;
}

pub use error::DocumentError;
pub use history::{UndoCheckpoint, UndoManager};
