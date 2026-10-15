//! MappingSchemaDocument — Automerge-backed mapping schema.
//!
//! Works with serde_json::Value. The caller serializes MappingDocument
//! before passing in and deserializes the output.

use crate::common::cached_document::AutomergeDocumentSpec;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
struct MappingSchemaDocumentSpec;

impl AutomergeDocumentSpec for MappingSchemaDocumentSpec {
    type Snapshot = serde_json::Value;
    const CACHE_MISSING_ERROR: &'static str = "mapping document cache missing";

    fn materialize(
        doc: &automerge::AutoCommit,
    ) -> Result<Self::Snapshot, crate::common::error::DocumentError> {
        super::materialize::materialize(doc)
    }
}

/// Automerge-backed mapping schema document.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
pub struct MappingSchemaDocument {
    inner: crate::common::cached_document::CachedAutomergeDocument<MappingSchemaDocumentSpec>,
}

impl MappingSchemaDocument {
    fn from_doc(doc: automerge::AutoCommit) -> Self {
        Self {
            inner: crate::common::cached_document::CachedAutomergeDocument::new(doc),
        }
    }

    /// Create an empty mapping document.
    pub fn new() -> Self {
        let val = serde_json::json!({
            "metadata": { "name": "", "version": "1.0" },
            "source": { "format": "csv" },
            "target": { "format": "csv" },
            "mappings": []
        });
        let doc = match super::hydrate::try_hydrate(&val) {
            Ok(doc) => doc,
            Err(_) => automerge::AutoCommit::new(),
        };
        Self::from_doc(doc)
    }

    /// Load from Automerge binary bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, crate::common::error::DocumentError> {
        crate::common::cached_document::CachedAutomergeDocument::load(bytes)
            .map(|inner| Self { inner })
    }

    /// Import from a serde_json::Value.
    pub fn from_value(
        value: &serde_json::Value,
    ) -> Result<Self, crate::common::error::DocumentError> {
        Self::try_from_value(value)
    }

    /// Fallibly import from a serde_json::Value.
    pub fn try_from_value(
        value: &serde_json::Value,
    ) -> Result<Self, crate::common::error::DocumentError> {
        super::hydrate::try_hydrate(value).map(Self::from_doc)
    }

    /// Materialize as JSON (cached).
    pub fn materialize(
        &mut self,
    ) -> Result<&serde_json::Value, crate::common::error::DocumentError> {
        self.inner.materialize()
    }

    /// Materialize fresh.
    pub fn materialize_fresh(
        &self,
    ) -> Result<serde_json::Value, crate::common::error::DocumentError> {
        self.inner.materialize_fresh()
    }

    pub fn save(&mut self) -> Vec<u8> {
        self.inner.save()
    }

    pub fn save_incremental(&mut self) -> Vec<u8> {
        self.inner.save_incremental()
    }

    pub fn get_heads(&mut self) -> Vec<automerge::ChangeHash> {
        self.inner.get_heads()
    }

    pub fn fork_at(
        &mut self,
        heads: &[automerge::ChangeHash],
    ) -> Result<Self, crate::common::error::DocumentError> {
        self.inner.fork_at(heads).map(|inner| Self { inner })
    }

    pub fn merge(
        &mut self,
        other: &mut MappingSchemaDocument,
    ) -> Result<(), crate::common::error::DocumentError> {
        self.inner
            .merge_after_materialization_preflight(&mut other.inner)
    }

    // -----------------------------------------------------------------------
    // Mutations
    // -----------------------------------------------------------------------

    /// Update metadata fields (only provided fields are updated).
    pub fn update_metadata(
        &mut self,
        name: Option<&str>,
        version: Option<&str>,
        description: Option<&str>,
        author: Option<&str>,
    ) -> Result<(), crate::common::error::DocumentError> {
        let request = super::boundary::MetadataUpdateRequest {
            name,
            version,
            description,
            author,
        };
        super::boundary::validate_metadata_update_request(request)?;
        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| super::storage::update_metadata(doc, request))
    }

    /// Set source endpoint.
    pub fn set_source(
        &mut self,
        endpoint: &serde_json::Value,
    ) -> Result<(), crate::common::error::DocumentError> {
        self.replace_endpoint(super::boundary::MappingEndpointKind::Source, endpoint)
    }

    /// Set target endpoint.
    pub fn set_target(
        &mut self,
        endpoint: &serde_json::Value,
    ) -> Result<(), crate::common::error::DocumentError> {
        self.replace_endpoint(super::boundary::MappingEndpointKind::Target, endpoint)
    }

    /// Add a field mapping (as JSON).
    pub fn add_mapping(
        &mut self,
        mapping: &serde_json::Value,
    ) -> Result<(), crate::common::error::DocumentError> {
        validate_mapping(mapping)?;
        let materialized = self.materialize_fresh()?;
        let plan = super::boundary::plan_add_mapping(&materialized, mapping)?;
        self.mutate_raw_for_storage(|doc| super::storage::append_mapping(doc, &plan))
    }

    /// Remove a field mapping by index.
    pub fn remove_mapping(
        &mut self,
        index: u32,
    ) -> Result<(), crate::common::error::DocumentError> {
        let materialized = self.materialize_fresh()?;
        let plan = super::boundary::plan_remove_mapping(&materialized, index)?;
        self.mutate_raw_for_storage(|doc| super::storage::remove_mapping(doc, plan))
    }

    fn replace_endpoint(
        &mut self,
        kind: super::boundary::MappingEndpointKind,
        endpoint: &serde_json::Value,
    ) -> Result<(), crate::common::error::DocumentError> {
        validate_endpoint(endpoint, kind)?;
        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| super::storage::replace_endpoint(doc, kind, endpoint))
    }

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

fn validate_endpoint(
    endpoint: &serde_json::Value,
    kind: super::boundary::MappingEndpointKind,
) -> Result<(), crate::common::error::DocumentError> {
    super::boundary::validate_endpoint_request(super::boundary::EndpointValidationRequest {
        value: endpoint,
        subject: kind.subject(),
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
fn validate_mapping(
    mapping: &serde_json::Value,
) -> Result<(), crate::common::error::DocumentError> {
    super::boundary::validate_mapping_request(super::boundary::MappingValidationRequest {
        value: mapping,
        subject: super::boundary::MappingValidationSubject::Mutation,
    })
}

impl Default for MappingSchemaDocument {
    fn default() -> Self {
        Self::new()
    }
}
