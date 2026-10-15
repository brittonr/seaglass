//! Shared cached lifecycle wrapper for Automerge-backed document types.
//!
//! The wrapper owns only generic Automerge lifecycle behavior: load/save,
//! heads/fork, materialization cache, explicit cache invalidation, and merge
//! preflight. Domain hydration, materialization, validation, and mutation logic
//! stay in each document module through the `AutomergeDocumentSpec` trait.

/// Domain-specific materialization behavior for an Automerge document wrapper.
pub trait AutomergeDocumentSpec {
    /// Materialized snapshot type cached by the wrapper.
    type Snapshot;

    /// Error text used if cache population unexpectedly fails to leave a value.
    const CACHE_MISSING_ERROR: &'static str;

    /// Materialize a fresh domain snapshot from the raw Automerge document.
    fn materialize(
        doc: &automerge::AutoCommit,
    ) -> Result<Self::Snapshot, crate::common::error::DocumentError>;
}

/// Shared Automerge lifecycle wrapper with an explicit materialization cache.
pub struct CachedAutomergeDocument<S: AutomergeDocumentSpec> {
    doc: automerge::AutoCommit,
    cache: Option<S::Snapshot>,
    spec: std::marker::PhantomData<S>,
}

impl<S: AutomergeDocumentSpec> CachedAutomergeDocument<S> {
    /// Wrap an existing Automerge document with an empty materialization cache.
    pub fn new(doc: automerge::AutoCommit) -> Self {
        Self {
            doc,
            cache: None,
            spec: std::marker::PhantomData,
        }
    }

    /// Load a wrapped Automerge document from bytes with default limits.
    pub fn load(bytes: &[u8]) -> Result<Self, crate::common::error::DocumentError> {
        super::persistence::load_document(bytes).map(Self::new)
    }

    /// Load a wrapped Automerge document from bytes with explicit limits.
    pub fn load_with_limits(
        bytes: &[u8],
        limits: super::persistence::DocumentLoadLimits,
    ) -> Result<Self, crate::common::error::DocumentError> {
        super::persistence::load_document_with_limits(bytes, limits).map(Self::new)
    }

    /// Materialize and cache the domain snapshot.
    pub fn materialize(&mut self) -> Result<&S::Snapshot, crate::common::error::DocumentError> {
        if self.cache.is_none() {
            let snapshot = self.materialize_fresh()?;
            self.cache = Some(snapshot);
        }

        self.cache.as_ref().ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(
                S::CACHE_MISSING_ERROR.to_string(),
            )
        })
    }

    /// Materialize a fresh domain snapshot without touching the cache.
    pub fn materialize_fresh(&self) -> Result<S::Snapshot, crate::common::error::DocumentError> {
        S::materialize(&self.doc)
    }

    /// Save the full Automerge document to bytes.
    pub fn save(&mut self) -> Vec<u8> {
        super::persistence::save_document(&mut self.doc)
    }

    /// Save incremental Automerge changes since the previous save.
    pub fn save_incremental(&mut self) -> Vec<u8> {
        super::persistence::save_incremental(&mut self.doc)
    }

    /// Return the current Automerge heads.
    pub fn get_heads(&mut self) -> Vec<automerge::ChangeHash> {
        self.doc.get_heads()
    }

    /// Fork the document at the given heads with an empty cache.
    pub fn fork_at(
        &mut self,
        heads: &[automerge::ChangeHash],
    ) -> Result<Self, crate::common::error::DocumentError> {
        let forked = self.doc.fork_at(heads).map_err(|error| {
            crate::common::error::DocumentError::LoadError(format!("fork_at failed: {error}"))
        })?;
        Ok(Self::new(forked))
    }

    /// Explicitly invalidate the cached materialized snapshot.
    pub fn invalidate_cache(&mut self) {
        self.cache = None;
    }

    /// Return whether the wrapper currently holds a materialized cache.
    pub fn is_cache_populated(&self) -> bool {
        self.cache.is_some()
    }

    /// Replace this wrapper's document with another wrapper's document.
    pub fn replace_with(&mut self, other: Self) {
        self.doc = other.doc;
        self.invalidate_cache();
    }

    /// Validate both documents by materializing them, then merge raw Automerge state.
    pub fn merge_after_materialization_preflight(
        &mut self,
        other: &mut Self,
    ) -> Result<(), crate::common::error::DocumentError> {
        self.materialize_fresh()?;
        other.materialize_fresh()?;
        super::persistence::merge_documents(&mut self.doc, &mut other.doc)?;
        self.invalidate_cache();
        Ok(())
    }

    /// Access the raw Automerge document immutably.
    pub fn doc(&self) -> &automerge::AutoCommit {
        &self.doc
    }

    /// Run a bounded low-level storage mutation.
    ///
    /// The operation receives the raw Automerge document after the caller has
    /// performed domain preflight. Successful operations invalidate the cached
    /// materialized snapshot; errors are returned without refreshing or
    /// invalidating the cache so fail-closed callers can preserve the previous
    /// materialization when no mutation occurred.
    pub(crate) fn mutate_raw_for_storage<F, T>(
        &mut self,
        operation: F,
    ) -> Result<T, crate::common::error::DocumentError>
    where
        F: FnOnce(&mut automerge::AutoCommit) -> Result<T, crate::common::error::DocumentError>,
    {
        let result = operation(&mut self.doc)?;
        self.invalidate_cache();
        Ok(result)
    }

    /// Access the raw Automerge document mutably for explicit corruption fixtures.
    ///
    /// This is not an approved production mutation seam; production callers
    /// should use typed operations or `mutate_raw_for_storage` so error
    /// propagation and cache invalidation remain owned by the document boundary.
    pub fn raw_doc_for_corruption_fixture(&mut self) -> &mut automerge::AutoCommit {
        self.invalidate_cache();
        &mut self.doc
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use automerge::transaction::Transactable;

    const TEST_SNAPSHOT: &str = "cached snapshot";
    const REMATERIALIZED_COUNT: usize = 2;

    thread_local! {
        static MATERIALIZE_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    fn reset_materialize_count() {
        MATERIALIZE_COUNT.set(0);
    }

    fn materialize_count() -> usize {
        MATERIALIZE_COUNT.get()
    }

    struct CountingSpec;

    impl AutomergeDocumentSpec for CountingSpec {
        type Snapshot = String;
        const CACHE_MISSING_ERROR: &'static str = "counting cache missing";

        fn materialize(
            _doc: &automerge::AutoCommit,
        ) -> Result<Self::Snapshot, crate::common::error::DocumentError> {
            MATERIALIZE_COUNT.set(MATERIALIZE_COUNT.get().saturating_add(1));
            Ok(TEST_SNAPSHOT.to_string())
        }
    }

    struct FailingSpec;

    impl AutomergeDocumentSpec for FailingSpec {
        type Snapshot = String;
        const CACHE_MISSING_ERROR: &'static str = "failing cache missing";

        fn materialize(
            _doc: &automerge::AutoCommit,
        ) -> Result<Self::Snapshot, crate::common::error::DocumentError> {
            Err(crate::common::error::DocumentError::MaterializeError(
                "synthetic materialize failure".to_string(),
            ))
        }
    }

    #[test]
    fn materialize_populates_cache_once() {
        reset_materialize_count();
        let mut document =
            CachedAutomergeDocument::<CountingSpec>::new(automerge::AutoCommit::new());

        let first = document
            .materialize()
            .expect("first materialize should succeed");
        assert_eq!(first, TEST_SNAPSHOT);
        let second = document
            .materialize()
            .expect("cached materialize should succeed");
        assert_eq!(second, TEST_SNAPSHOT);

        assert_eq!(materialize_count(), 1);
        assert!(document.is_cache_populated());
    }

    #[test]
    fn failed_materialize_does_not_populate_cache() {
        let mut document =
            CachedAutomergeDocument::<FailingSpec>::new(automerge::AutoCommit::new());

        let error = document
            .materialize()
            .expect_err("failed materialize should return error");

        assert!(matches!(
            error,
            crate::common::error::DocumentError::MaterializeError(_)
        ));
        assert!(!document.is_cache_populated());
    }

    #[test]
    fn storage_mutation_invalidates_cache_after_success() {
        reset_materialize_count();
        let mut document =
            CachedAutomergeDocument::<CountingSpec>::new(automerge::AutoCommit::new());
        document.materialize().expect("prime cache");
        assert!(document.is_cache_populated());

        document
            .mutate_raw_for_storage(|doc| {
                doc.put(&automerge::ROOT, "storage-mutated", true)
                    .map_err(|error| {
                        crate::common::error::DocumentError::HydrateError(format!(
                            "put marker: {error}"
                        ))
                    })?;
                Ok(())
            })
            .expect("storage mutation should succeed");

        assert!(!document.is_cache_populated());
        document.materialize().expect("materialize after mutation");
        assert_eq!(materialize_count(), REMATERIALIZED_COUNT);
    }

    #[test]
    fn storage_mutation_error_preserves_cache_when_no_mutation_occurs() {
        reset_materialize_count();
        let mut document =
            CachedAutomergeDocument::<CountingSpec>::new(automerge::AutoCommit::new());
        document.materialize().expect("prime cache");
        assert!(document.is_cache_populated());

        let result: Result<(), crate::common::error::DocumentError> = document
            .mutate_raw_for_storage(|_doc| {
                Err(crate::common::error::DocumentError::ValidationError(
                    "synthetic preflight failure".to_string(),
                ))
            });

        assert!(matches!(
            result,
            Err(crate::common::error::DocumentError::ValidationError(_))
        ));
        assert!(document.is_cache_populated());
        document
            .materialize()
            .expect("cached materialize after error");
        assert_eq!(materialize_count(), 1);
    }
}
