//! Project document — Pipeline + EditorGraph in a single Automerge doc.

pub mod document;
pub mod editing;
pub mod keys;
pub mod snapshot;
pub mod storageread;
pub mod storagewrite;
pub mod synchronization;
pub mod validation;

pub mod graph_core {
    pub use super::validation::*;
}
pub mod graph_hydrate {
    pub use super::storagewrite::*;
}
pub mod graph_materialize {
    pub use super::storageread::*;
}
pub mod graph_mutations {
    pub use super::editing::*;
}
pub mod graph_schema {
    pub use super::keys::*;
}
pub mod pipeline_sync {
    #[allow(
        unused_imports,
        reason = "compatibility module preserves the former project pipeline sync path"
    )]
    pub use super::synchronization::*;
}

pub use document::ProjectDocument;
pub use snapshot::ProjectSnapshot;
