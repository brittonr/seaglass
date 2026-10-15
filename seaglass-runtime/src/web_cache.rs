//! Web cache composition shell.
//!
//! Browser configuration reads and concrete browser storage selection happen
//! here. Reusable pipeline execution receives only a completed capability.

#[cfg(target_arch = "wasm32")]
use seaglass_pipeline::cache::port::CacheCapability;
#[cfg(target_arch = "wasm32")]
use seaglass_pipeline::cache::web_config::{
    load_config_from_storage, validate_config_with_availability, WebCacheBackend, WebCacheConfig,
};
#[cfg(target_arch = "wasm32")]
use seaglass_pipeline::cache::web_storage::{
    CacheStoragePort, StorageEntry, WebCacheStorageError, WebCacheStorageOperation,
};

#[cfg(target_arch = "wasm32")]
const BYTES_PER_MEBIBYTE: u64 = 1_048_576;

/// Typed web cache initialization failure.
#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WebCacheInitializationError {
    #[error("web cache is enabled but no stored configuration exists")]
    MissingConfiguration,
    #[error("web cache configuration is invalid: {reason}")]
    InvalidConfiguration { reason: String },
    #[error("web cache storage is unavailable: {reason}")]
    StorageUnavailable { reason: String },
}

/// Construct the explicit disabled capability for web startup.
#[cfg(target_arch = "wasm32")]
pub fn disabled_web_cache() -> CacheCapability {
    CacheCapability::disabled()
}

/// Construct browser storage, read and validate its configuration, and return
/// the completed capability. Invalid configuration never becomes a default.
#[cfg(target_arch = "wasm32")]
pub fn compose_web_cache_from_storage() -> Result<CacheCapability, WebCacheInitializationError> {
    let storage = PlatformWebCacheStorage;
    let config = load_config_from_storage(&storage)
        .map_err(invalid_configuration)?
        .ok_or(WebCacheInitializationError::MissingConfiguration)?;
    let backend_available = storage.is_available();
    validate_config_with_availability(&config, backend_available).map_err(invalid_configuration)?;
    compose_configured_web_cache(storage, config)
}

#[cfg(target_arch = "wasm32")]
fn compose_configured_web_cache(
    storage: PlatformWebCacheStorage,
    config: WebCacheConfig,
) -> Result<CacheCapability, WebCacheInitializationError> {
    match config.backend {
        WebCacheBackend::CompressedLocalStorage => {
            let max_size_bytes = usize::try_from(
                config.max_size_mb.saturating_mul(BYTES_PER_MEBIBYTE),
            )
            .map_err(|error| WebCacheInitializationError::InvalidConfiguration {
                reason: format!("web cache byte limit is not representable: {error}"),
            })?;
            let adapter = seaglass_pipeline::cache::web::compressed_cache::CompressedWebCache::from_cache_storage(storage, max_size_bytes)
                .map_err(|error| WebCacheInitializationError::StorageUnavailable {
                    reason: error.to_string(),
                })?;
            Ok(CacheCapability::enabled(adapter))
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn invalid_configuration(error: impl std::fmt::Display) -> WebCacheInitializationError {
    WebCacheInitializationError::InvalidConfiguration {
        reason: error.to_string(),
    }
}

/// Browser storage adapter selected by the runtime composition shell.
#[cfg(target_arch = "wasm32")]
#[derive(Debug, Default, Clone, Copy)]
struct PlatformWebCacheStorage;

#[cfg(target_arch = "wasm32")]
impl CacheStoragePort for PlatformWebCacheStorage {
    fn get_item(&self, key: &str) -> Result<Option<String>, WebCacheStorageError> {
        seaglass_platform::StorageService::retrieve_string(key)
            .map_err(|error| map_platform_error(WebCacheStorageOperation::Read, key, error))
    }

    fn set_item(&self, key: &str, value: &str) -> Result<(), WebCacheStorageError> {
        seaglass_platform::StorageService::store_string(seaglass_platform::StorageWriteRequest {
            key,
            data: value,
        })
        .map_err(|error| map_platform_error(WebCacheStorageOperation::Write, key, error))
    }

    fn remove_item(&self, key: &str) -> Result<(), WebCacheStorageError> {
        seaglass_platform::StorageService::remove(key)
            .map_err(|error| map_platform_error(WebCacheStorageOperation::Remove, key, error))
    }

    fn entries_with_prefix(&self, prefix: &str) -> Result<Vec<StorageEntry>, WebCacheStorageError> {
        let keys = seaglass_platform::StorageService::list_keys()
            .map_err(|error| map_platform_enumeration_error(prefix, error))?;
        let mut entries = Vec::with_capacity(keys.len());
        for key in keys {
            if key.starts_with(prefix) {
                if let Some(value) = self.get_item(&key)? {
                    entries.push(StorageEntry::new(key, value.len()));
                }
            }
        }
        Ok(entries)
    }
}

#[cfg(target_arch = "wasm32")]
fn map_platform_error(
    operation: WebCacheStorageOperation,
    key: &str,
    error: seaglass_platform::PlatformError,
) -> WebCacheStorageError {
    match error {
        seaglass_platform::PlatformError::WebApi(reason) => {
            WebCacheStorageError::Unavailable { reason }
        }
        other => WebCacheStorageError::OperationFailed {
            operation,
            key: key.to_string(),
            reason: other.to_string(),
        },
    }
}

#[cfg(target_arch = "wasm32")]
fn map_platform_enumeration_error(
    prefix: &str,
    error: seaglass_platform::PlatformError,
) -> WebCacheStorageError {
    match error {
        seaglass_platform::PlatformError::WebApi(reason) => {
            WebCacheStorageError::Unavailable { reason }
        }
        other => WebCacheStorageError::EnumerationFailed {
            prefix: prefix.to_string(),
            reason: other.to_string(),
        },
    }
}
