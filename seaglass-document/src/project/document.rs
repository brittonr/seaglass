//! ProjectDocument — Pipeline + EditorGraph in a single Automerge doc.
//!
//! Wraps `AutoCommit` with both pipeline and graph state. Undo checkpoints
//! capture both sub-trees atomically.

use crate::common::cached_document::AutomergeDocumentSpec;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
struct ProjectDocumentSpec;

impl AutomergeDocumentSpec for ProjectDocumentSpec {
    type Snapshot = super::snapshot::ProjectSnapshot;
    const CACHE_MISSING_ERROR: &'static str =
        "project snapshot cache missing after materialize_fresh";

    fn materialize(
        doc: &automerge::AutoCommit,
    ) -> Result<Self::Snapshot, crate::common::error::DocumentError> {
        let pipeline = crate::pipeline::materialize::materialize(doc)?;
        let editor_graph = super::graph_materialize::materialize_graph(doc, &automerge::ROOT)?;
        Ok(super::snapshot::ProjectSnapshot {
            pipeline,
            editor_graph,
        })
    }
}

/// Combined pipeline + graph Automerge document.
///
/// A single `AutoCommit` holds both `pipeline` keys (nodes, metadata, etc.)
/// and an `editor_graph` key (visual nodes, ports, edges). Undo/redo via
/// `get_heads()` / `fork_at()` captures both atomically.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
pub struct ProjectDocument {
    inner: crate::common::cached_document::CachedAutomergeDocument<ProjectDocumentSpec>,
}

impl ProjectDocument {
    fn from_doc(doc: automerge::AutoCommit) -> Self {
        Self {
            inner: crate::common::cached_document::CachedAutomergeDocument::new(doc),
        }
    }

    /// Create an empty project document with an explicit timestamp.
    pub fn new_at(created_at: &str) -> Result<Self, crate::common::error::DocumentError> {
        let pipeline =
            seaglass_types::pipeline::pipeline::Pipeline::create_pipeline(created_at.to_string());
        let graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
        Self::try_from_pipeline_and_graph(&pipeline, &graph)
    }

    /// Create an empty project document.
    pub fn new() -> Result<Self, crate::common::error::DocumentError> {
        Self::new_at("")
    }

    /// Load from Automerge binary bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, crate::common::error::DocumentError> {
        Self::from_bytes_with_limits(
            bytes,
            crate::common::persistence::DocumentLoadLimits::default(),
        )
    }

    /// Load from Automerge binary bytes after enforcing document budgets.
    pub fn from_bytes_with_limits(
        bytes: &[u8],
        limits: crate::common::persistence::DocumentLoadLimits,
    ) -> Result<Self, crate::common::error::DocumentError> {
        crate::common::cached_document::CachedAutomergeDocument::load_with_limits(bytes, limits)
            .map(|inner| Self { inner })
    }


    /// Try to import from existing Pipeline + EditorGraph structs.
    pub fn try_from_pipeline_and_graph(
        pipeline: &seaglass_types::pipeline::pipeline::Pipeline,
        graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
    ) -> Result<Self, crate::common::error::DocumentError> {
        let mut doc = crate::pipeline::hydrate::hydrate(pipeline)?;
        super::graph_hydrate::try_hydrate_graph(&mut doc, &automerge::ROOT, graph)?;
        Ok(Self::from_doc(doc))
    }

    /// Build a project document whose serialized bytes depend only on content.
    ///
    /// Mirrors [`Self::try_from_pipeline`], including graph construction and port
    /// validation, but hydrates with the caller-supplied Automerge actor.
    pub fn try_from_pipeline_with_actor(
        pipeline: &seaglass_types::pipeline::pipeline::Pipeline,
        actor: &[u8],
    ) -> Result<Self, crate::common::error::DocumentError> {
        let graph =
            seaglass_types::pipeline::editor_graph::EditorGraph::try_from_pipeline(pipeline)?;
        let mut doc = crate::pipeline::hydrate::try_hydrate_with_actor(pipeline, actor)?;
        super::graph_hydrate::try_hydrate_graph(&mut doc, &automerge::ROOT, &graph)?;
        Ok(Self::from_doc(doc))
    }

    /// Try to import from existing Pipeline, building graph from InputSource refs.
    pub fn try_from_pipeline(
        pipeline: &seaglass_types::pipeline::pipeline::Pipeline,
    ) -> Result<Self, crate::common::error::DocumentError> {
        let graph =
            seaglass_types::pipeline::editor_graph::EditorGraph::try_from_pipeline(pipeline)?;
        Self::try_from_pipeline_and_graph(pipeline, &graph)
    }

    /// Materialize both pipeline and graph (cached).
    pub fn materialize(
        &mut self,
    ) -> Result<&super::snapshot::ProjectSnapshot, crate::common::error::DocumentError> {
        self.inner.materialize()
    }

    /// Materialize fresh, bypassing cache.
    pub fn materialize_fresh(
        &self,
    ) -> Result<super::snapshot::ProjectSnapshot, crate::common::error::DocumentError> {
        self.inner.materialize_fresh()
    }

    /// Save the full document to bytes.
    pub fn save(&mut self) -> Vec<u8> {
        self.inner.save()
    }

    /// Save incremental changes since last save.
    pub fn save_incremental(&mut self) -> Vec<u8> {
        self.inner.save_incremental()
    }

    /// Get the current document heads (for undo checkpoints).
    pub fn get_heads(&mut self) -> Vec<automerge::ChangeHash> {
        self.inner.get_heads()
    }

    /// Fork the document at the given heads (for undo/redo).
    pub fn fork_at(
        &mut self,
        heads: &[automerge::ChangeHash],
    ) -> Result<Self, crate::common::error::DocumentError> {
        self.inner.fork_at(heads).map(|inner| Self { inner })
    }

    /// Invalidate the materialized cache.
    pub fn invalidate_cache(&mut self) {
        self.inner.invalidate_cache();
    }

    /// Replace this document with another fully materialized instance.
    pub(crate) fn replace_with(&mut self, other: Self) {
        self.inner.replace_with(other.inner);
    }

    /// Access the raw AutoCommit immutably for storage inspection.
    pub fn doc(&self) -> &automerge::AutoCommit {
        self.inner.doc()
    }

    pub(crate) fn mutate_raw_for_storage<F, T>(
        &mut self,
        operation: F,
    ) -> Result<T, crate::common::error::DocumentError>
    where
        F: FnOnce(&mut automerge::AutoCommit) -> Result<T, crate::common::error::DocumentError>,
    {
        self.inner.mutate_raw_for_storage(operation)
    }

    /// Access raw storage for explicit corruption fixtures only.
    ///
    /// This is not an approved production mutation path; use typed mutation
    /// methods for normal document changes.
    #[doc(hidden)]
    pub fn raw_doc_for_corruption_fixture(&mut self) -> &mut automerge::AutoCommit {
        self.inner.raw_doc_for_corruption_fixture()
    }
}

