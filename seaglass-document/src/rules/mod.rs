//! Rule library document — Automerge wrapper for validation rule collections.

pub mod document;
pub mod reader;
pub mod schema;
pub mod writer;

pub mod hydrate {
    pub use super::writer::*;
}
pub mod materialize {
    pub use super::reader::*;
}

pub use document::RuleDocument;
