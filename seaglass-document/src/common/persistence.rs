//! Save/load wrappers for Automerge documents.

/// Default maximum serialized Automerge document size accepted by document boundaries.
pub const DEFAULT_MAX_DOCUMENT_BYTES: usize = 67_108_864;

/// Default maximum number of Automerge heads accepted before materialization.
pub const DEFAULT_MAX_DOCUMENT_HEADS: usize = 1_024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentLoadLimits {
    pub max_bytes: usize,
    pub max_heads: usize,
}

impl DocumentLoadLimits {
    pub const fn default_project_document() -> Self {
        Self {
            max_bytes: DEFAULT_MAX_DOCUMENT_BYTES,
            max_heads: DEFAULT_MAX_DOCUMENT_HEADS,
        }
    }
}

impl Default for DocumentLoadLimits {
    fn default() -> Self {
        Self::default_project_document()
    }
}

/// Save an AutoCommit document to bytes.
pub fn save_document(doc: &mut automerge::AutoCommit) -> Vec<u8> {
    doc.save()
}

/// Save incremental changes since last save.
pub fn save_incremental(doc: &mut automerge::AutoCommit) -> Vec<u8> {
    doc.save_incremental()
}

/// Load an AutoCommit document from bytes.
pub fn load_document(
    bytes: &[u8],
) -> Result<automerge::AutoCommit, crate::common::error::DocumentError> {
    load_document_with_limits(bytes, DocumentLoadLimits::default())
}

/// Load an AutoCommit document from bytes after enforcing boundary budgets.
pub fn load_document_with_limits(
    bytes: &[u8],
    limits: DocumentLoadLimits,
) -> Result<automerge::AutoCommit, crate::common::error::DocumentError> {
    validate_document_bytes(bytes, limits)?;
    let mut doc = automerge::AutoCommit::load(bytes).map_err(|e| {
        crate::common::error::DocumentError::LoadError(format!("automerge load failed: {e}"))
    })?;
    validate_document_heads(&mut doc, limits)?;
    Ok(doc)
}

fn validate_document_bytes(
    bytes: &[u8],
    limits: DocumentLoadLimits,
) -> Result<(), crate::common::error::DocumentError> {
    if bytes.len() > limits.max_bytes {
        return Err(crate::common::error::DocumentError::CapacityExceeded(
            format!(
                "document payload is {} bytes, limit is {} bytes",
                bytes.len(),
                limits.max_bytes
            ),
        ));
    }

    Ok(())
}

fn validate_document_heads(
    doc: &mut automerge::AutoCommit,
    limits: DocumentLoadLimits,
) -> Result<(), crate::common::error::DocumentError> {
    let head_count = doc.get_heads().len();
    if head_count > limits.max_heads {
        return Err(crate::common::error::DocumentError::CapacityExceeded(
            format!(
                "document has {head_count} Automerge heads, limit is {}",
                limits.max_heads
            ),
        ));
    }

    Ok(())
}

/// Merge another document into the base document.
pub fn merge_documents(
    base: &mut automerge::AutoCommit,
    other: &mut automerge::AutoCommit,
) -> Result<(), crate::common::error::DocumentError> {
    base.merge(other).map_err(|e| {
        crate::common::error::DocumentError::MergeError(format!("automerge merge failed: {e}"))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_document_allows_in_budget_bytes() {
        let mut source = automerge::AutoCommit::new();
        let bytes = source.save();

        let doc = load_document_with_limits(
            &bytes,
            DocumentLoadLimits {
                max_bytes: bytes.len(),
                max_heads: DEFAULT_MAX_DOCUMENT_HEADS,
            },
        );

        assert!(doc.is_ok());
    }

    #[test]
    fn load_document_rejects_oversized_bytes_before_automerge_load() {
        let result = load_document_with_limits(
            &[0_u8; 8],
            DocumentLoadLimits {
                max_bytes: 7,
                max_heads: DEFAULT_MAX_DOCUMENT_HEADS,
            },
        );

        match result {
            Err(crate::common::error::DocumentError::CapacityExceeded(message)) => {
                assert!(message.contains("document payload"));
                assert!(message.contains("limit is 7 bytes"));
            }
            other => panic!("expected capacity error, got {other:?}"),
        }
    }
}
