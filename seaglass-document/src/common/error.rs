//! Document error types.

/// Errors from document operations.
#[derive(Debug, thiserror::Error)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
pub enum DocumentError {
    #[error("Failed to load document: {0}")]
    LoadError(String),

    #[error("Failed to save document: {0}")]
    SaveError(String),

    #[error("Key not found in document: {0}")]
    KeyNotFound(String),

    #[error("Type mismatch at key '{key}': expected {expected}, found {found}")]
    TypeMismatch {
        key: String,
        expected: String,
        found: String,
    },

    #[error("Index out of bounds: {index} >= {item_count}")]
    IndexOutOfBounds { index: u32, item_count: u32 },

    #[error("Materialization failed: {0}")]
    MaterializeError(String),

    #[error("Hydration failed: {0}")]
    HydrateError(String),

    #[error("Merge conflict: {0}")]
    MergeError(String),

    #[error("Capacity exceeded: {0}")]
    CapacityExceeded(String),

    #[error("Validation failed: {0}")]
    ValidationError(String),

    #[error("Pipeline graph projection failed: {0}")]
    GraphProjection(#[from] seaglass_types::pipeline::editor_graph::GraphError),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Incremental apply failed at change {index} ({change}): {error}")]
    ApplyChangesFailed {
        index: u32,
        change: String,
        error: String,
    },
}
