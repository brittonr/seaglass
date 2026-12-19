//! PipelineDocument — owns an AutoCommit with typed mutation API.

use crate::common::cached_document::AutomergeDocumentSpec;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
struct PipelineDocumentSpec;

impl AutomergeDocumentSpec for PipelineDocumentSpec {
    type Snapshot = seaglass_types::pipeline::pipeline::Pipeline;
    const CACHE_MISSING_ERROR: &'static str = "pipeline cache missing after materialize_fresh";

    fn materialize(
        doc: &automerge::AutoCommit,
    ) -> Result<Self::Snapshot, crate::common::error::DocumentError> {
        super::materialize::materialize(doc)
    }
}

/// Automerge-backed pipeline document.
///
/// Wraps `AutoCommit` and caches a materialized `Pipeline` snapshot.
/// The cache is invalidated on any mutation.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
pub struct PipelineDocument {
    inner: crate::common::cached_document::CachedAutomergeDocument<PipelineDocumentSpec>,
}

impl PipelineDocument {
    fn from_doc(doc: automerge::AutoCommit) -> Self {
        Self {
            inner: crate::common::cached_document::CachedAutomergeDocument::new(doc),
        }
    }

    /// Create an empty pipeline document with an explicit timestamp.
    pub fn new_at(created_at: &str) -> Self {
        let pipeline =
            seaglass_types::pipeline::pipeline::Pipeline::create_pipeline(created_at.to_string());
        let doc = match super::hydrate::hydrate(&pipeline) {
            Ok(doc) => doc,
            Err(_) => automerge::AutoCommit::new(),
        };
        Self::from_doc(doc)
    }

    /// Create an empty pipeline document.
    pub fn new() -> Self {
        Self::new_at("")
    }

    /// Load from Automerge binary bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, crate::common::error::DocumentError> {
        crate::common::cached_document::CachedAutomergeDocument::load(bytes)
            .map(|inner| Self { inner })
    }

    /// Import from an existing Pipeline struct.
    pub fn from_pipeline(pipeline: &seaglass_types::pipeline::pipeline::Pipeline) -> Self {
        match Self::try_from_pipeline(pipeline) {
            Ok(document) => document,
            Err(_) => Self::from_doc(automerge::AutoCommit::new()),
        }
    }

    /// Try to import from an existing Pipeline struct.
    pub fn try_from_pipeline(
        pipeline: &seaglass_types::pipeline::pipeline::Pipeline,
    ) -> Result<Self, crate::common::error::DocumentError> {
        super::hydrate::hydrate(pipeline).map(Self::from_doc)
    }

    /// Build a pipeline document whose serialized bytes depend only on content.
    pub fn try_from_pipeline_with_actor(
        pipeline: &seaglass_types::pipeline::pipeline::Pipeline,
        actor: &[u8],
    ) -> Result<Self, crate::common::error::DocumentError> {
        super::hydrate::try_hydrate_with_actor(pipeline, actor).map(Self::from_doc)
    }

    /// Materialize the Pipeline (cached).
    pub fn materialize(
        &mut self,
    ) -> Result<&seaglass_types::pipeline::pipeline::Pipeline, crate::common::error::DocumentError>
    {
        self.inner.materialize()
    }

    /// Materialize fresh, bypassing cache.
    pub fn materialize_fresh(
        &self,
    ) -> Result<seaglass_types::pipeline::pipeline::Pipeline, crate::common::error::DocumentError>
    {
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

impl Default for PipelineDocument {
    fn default() -> Self {
        Self::new()
    }
}
