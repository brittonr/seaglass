//! Browser-neutral storage port for the selected web cache path.
//!
//! The web cache adapter talks to this trait only. Runtime composition owns
//! browser API access and the concrete `seaglass-platform` storage adapter.

use thiserror::Error;

pub const CACHE_CONFIG_STORAGE_KEY: &str = "seaglass_cache_config";
pub(crate) const CACHE_ENTRY_KEY_PREFIX: &str = "seaglass_cache_v2_";
pub(crate) const CACHE_METADATA_STORAGE_KEY: &str = "seaglass_cache_metadata_v2";
pub(crate) const CACHE_INDEX_STORAGE_KEY: &str = "seaglass_cache_index_v2";

/// A selected cache storage entry fact produced by key enumeration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageEntry {
    pub(crate) key: String,
    pub(crate) value_bytes: usize,
}

impl StorageEntry {
    pub fn new(key: String, value_bytes: usize) -> Self {
        Self { key, value_bytes }
    }
}

/// Cache storage operations exposed to the pipeline cache core.
// r[impl pipeline-execution.bounded-web-cache-futures]
pub trait CacheStoragePort {
    fn get_item(&self, key: &str) -> Result<Option<String>, WebCacheStorageError>;

    fn set_item(&self, key: &str, value: &str) -> Result<(), WebCacheStorageError>;

    fn remove_item(&self, key: &str) -> Result<(), WebCacheStorageError>;

    fn entries_with_prefix(&self, prefix: &str) -> Result<Vec<StorageEntry>, WebCacheStorageError>;

    // r[impl pipeline-execution.bounded-web-cache-futures.scenario.compatibility]
    #[cfg(target_arch = "wasm32")]
    fn is_available(&self) -> bool {
        self.entries_with_prefix("").is_ok()
    }
}

/// Operation labels for structured storage failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebCacheStorageOperation {
    Read,
    Write,
    Remove,
}

impl std::fmt::Display for WebCacheStorageOperation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read => formatter.write_str("read"),
            Self::Write => formatter.write_str("write"),
            Self::Remove => formatter.write_str("remove"),
        }
    }
}

/// Structured failures returned by the selected web cache storage port.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WebCacheStorageError {
    #[error("web cache storage unavailable: {reason}")]
    Unavailable { reason: String },

    #[error("web cache storage {operation} failed for key {key}: {reason}")]
    OperationFailed {
        operation: WebCacheStorageOperation,
        key: String,
        reason: String,
    },

    #[error("web cache storage enumeration failed for prefix {prefix}: {reason}")]
    EnumerationFailed { prefix: String, reason: String },

    #[error("web cache storage serialization failed for key {key}: {reason}")]
    SerializationFailed { key: String, reason: String },

    #[error("web cache storage contains corrupt JSON for key {key}: {reason}")]
    CorruptJson { key: String, reason: String },

    #[error("web cache storage contains malformed payload for key {key}: {reason}")]
    MalformedPayload { key: String, reason: String },

    #[error("web cache payload size {requested_bytes} exceeds limit {max_bytes}")]
    CapacityExceeded {
        requested_bytes: usize,
        max_bytes: usize,
    },
}

impl WebCacheStorageError {
    #[cfg(test)]
    pub(crate) fn operation_failed(
        operation: WebCacheStorageOperation,
        key: &str,
        reason: impl Into<String>,
    ) -> Self {
        Self::OperationFailed {
            operation,
            key: key.to_string(),
            reason: reason.into(),
        }
    }

    #[cfg(test)]
    pub(crate) fn enumeration_failed(prefix: &str, reason: impl Into<String>) -> Self {
        Self::EnumerationFailed {
            prefix: prefix.to_string(),
            reason: reason.into(),
        }
    }

    pub(crate) fn serialization_failed(key: &str, reason: impl Into<String>) -> Self {
        Self::SerializationFailed {
            key: key.to_string(),
            reason: reason.into(),
        }
    }

    pub(crate) fn corrupt_json(key: &str, reason: impl Into<String>) -> Self {
        Self::CorruptJson {
            key: key.to_string(),
            reason: reason.into(),
        }
    }

    pub(crate) fn malformed_payload(key: &str, reason: impl Into<String>) -> Self {
        Self::MalformedPayload {
            key: key.to_string(),
            reason: reason.into(),
        }
    }
}
