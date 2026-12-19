//! Pipeline document — Automerge wrapper for `Pipeline` state.

pub mod document;
pub mod editing;
pub mod exchange;
#[path = "mutationtests.rs"]
mod mutationcases;
pub mod planning;
pub mod reader;
pub mod schema;
pub mod source_codec;
mod tests;
pub mod writer;

pub mod codec_core {
    pub use super::planning::*;
}
pub mod format_convert {
    pub use super::exchange::*;
}
pub mod hydrate {
    pub use super::writer::*;
}
pub mod materialize {
    pub use super::reader::*;
}
pub mod mutations {
    #[allow(
        unused_imports,
        reason = "compatibility module preserves the former pipeline mutation path"
    )]
    pub use super::editing::*;
}

pub use document::PipelineDocument;
