//! Browser-neutral web cache configuration rules.
//!
//! Pure type definitions live in `seaglass_types::cache_config`. Composition
//! shells supply an explicit storage port for configuration and usage effects.

use super::web_storage::{
    CacheStoragePort, StorageEntry, WebCacheStorageError, CACHE_CONFIG_STORAGE_KEY,
};

pub use seaglass_types::cache_config::{StorageUsage, WebCacheBackend};
pub use seaglass_types::cache_config::{WebCacheConfig, WebCacheConfigError};

const BYTES_PER_MEBIBYTE: f64 = 1_048_576.0;
const PERCENT_SCALE: f64 = 100.0;
const EMPTY_STORAGE_USED_MB: f64 = 0.0;

pub fn load_config_from_storage(
    storage: &impl CacheStoragePort,
) -> Result<Option<WebCacheConfig>, WebCacheConfigError> {
    let config_str = storage
        .get_item(CACHE_CONFIG_STORAGE_KEY)
        .map_err(config_error_from_storage_error)?;
    let Some(config_str) = config_str else {
        return Ok(None);
    };
    serde_json::from_str(&config_str)
        .map(Some)
        .map_err(|error| WebCacheConfigError::SerializationFailed(error.to_string()))
}

pub fn save_config_to_storage(
    storage: &impl CacheStoragePort,
    config: &WebCacheConfig,
) -> Result<(), WebCacheConfigError> {
    let config_str = serde_json::to_string(config)
        .map_err(|error| WebCacheConfigError::SerializationFailed(error.to_string()))?;
    storage
        .set_item(CACHE_CONFIG_STORAGE_KEY, &config_str)
        .map_err(config_error_from_storage_error)
}

pub fn validate_config_with_availability(
    config: &WebCacheConfig,
    backend_available: bool,
) -> Result<(), WebCacheConfigError> {
    if config.max_size_mb == 0 {
        return Err(WebCacheConfigError::ZeroSize);
    }
    if !config.enable_compression {
        return Err(WebCacheConfigError::CompressionRequired {
            backend: config.backend.display_name().to_string(),
        });
    }
    if !backend_available {
        return Err(WebCacheConfigError::BackendNotAvailable {
            backend: config.backend.display_name().to_string(),
        });
    }

    if config.max_size_mb > config.backend.max_capacity_mb() {
        return Err(WebCacheConfigError::SizeExceedsCapacity {
            requested_mb: config.max_size_mb,
            backend: config.backend.display_name().to_string(),
            max_mb: config.backend.max_capacity_mb(),
        });
    }

    Ok(())
}

pub fn storage_usage_from_entries(
    entries: &[StorageEntry],
    backend: WebCacheBackend,
) -> StorageUsage {
    let total_bytes = entries
        .iter()
        .map(|entry| entry.value_bytes)
        .fold(0usize, usize::saturating_add);
    let total_mb = backend.max_capacity_mb() as f64;
    let used_mb = total_bytes as f64 / BYTES_PER_MEBIBYTE;
    let percent_used = percent_used(used_mb, total_mb);

    StorageUsage {
        backend,
        used_mb,
        total_mb,
        percent_used,
        item_count: entries.len(),
    }
}

fn percent_used(used_mb: f64, total_mb: f64) -> f64 {
    if total_mb <= EMPTY_STORAGE_USED_MB {
        return EMPTY_STORAGE_USED_MB;
    }
    (used_mb / total_mb) * PERCENT_SCALE
}

fn config_error_from_storage_error(error: WebCacheStorageError) -> WebCacheConfigError {
    match error {
        WebCacheStorageError::Unavailable { .. } => WebCacheConfigError::LocalStorageNotAvailable,
        WebCacheStorageError::OperationFailed { .. }
        | WebCacheStorageError::EnumerationFailed { .. }
        | WebCacheStorageError::CorruptJson { .. }
        | WebCacheStorageError::MalformedPayload { .. }
        | WebCacheStorageError::CapacityExceeded { .. } => WebCacheConfigError::SaveFailed,
        WebCacheStorageError::SerializationFailed { reason, .. } => {
            WebCacheConfigError::SerializationFailed(reason)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::web_storage::{
        WebCacheStorageError, WebCacheStorageOperation, CACHE_ENTRY_KEY_PREFIX,
    };
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    const VALID_CONFIG_MB: u64 = 1;
    const TOO_LARGE_CONFIG_MB: u64 = 11;
    const CORRUPT_CONFIG_VALUE: &str = "{not-json";
    const STORAGE_KEY: &str = "seaglass_cache_v2_a";
    const OTHER_STORAGE_KEY: &str = "other";
    const CACHE_VALUE: &str = "cached";
    const OTHER_VALUE: &str = "ignored";
    const ENTRY_COUNT: usize = 1;
    const EMPTY_ENTRY_COUNT: usize = 0;
    const SAVE_FAILURE_REASON: &str = "blocked";
    const ENUMERATION_FAILURE_REASON: &str = "enumeration blocked";

    #[test]
    fn valid_config_passes_when_backend_available() {
        let config = WebCacheConfig {
            backend: WebCacheBackend::CompressedLocalStorage,
            max_size_mb: VALID_CONFIG_MB,
            auto_migrate: false,
            enable_compression: true,
        };

        assert!(validate_config_with_availability(&config, true).is_ok());
    }

    #[test]
    fn invalid_config_rejects_zero_size() {
        let config = WebCacheConfig {
            max_size_mb: 0,
            ..WebCacheConfig::default()
        };

        let error = validate_config_with_availability(&config, true)
            .expect_err("zero cache size should fail validation");

        assert!(matches!(error, WebCacheConfigError::ZeroSize));
    }

    #[test]
    fn invalid_config_rejects_disabled_required_compression() {
        let config = WebCacheConfig {
            enable_compression: false,
            ..WebCacheConfig::default()
        };

        let error = validate_config_with_availability(&config, true)
            .expect_err("disabled required compression should fail validation");

        assert!(matches!(
            error,
            WebCacheConfigError::CompressionRequired { backend }
                if backend == WebCacheBackend::CompressedLocalStorage.display_name()
        ));
    }

    #[test]
    fn invalid_config_rejects_unavailable_backend() {
        let error = validate_config_with_availability(&WebCacheConfig::default(), false)
            .expect_err("unavailable backend should fail validation");

        assert!(matches!(
            error,
            WebCacheConfigError::BackendNotAvailable { backend }
                if backend == WebCacheBackend::CompressedLocalStorage.display_name()
        ));
    }

    #[test]
    fn invalid_config_rejects_size_over_capacity() {
        let config = WebCacheConfig {
            max_size_mb: TOO_LARGE_CONFIG_MB,
            ..WebCacheConfig::default()
        };

        let error = validate_config_with_availability(&config, true)
            .expect_err("oversized cache config should fail validation");

        assert!(matches!(
            error,
            WebCacheConfigError::SizeExceedsCapacity { requested_mb, .. }
                if requested_mb == TOO_LARGE_CONFIG_MB
        ));
    }

    #[test]
    fn config_roundtrip_uses_known_storage_key() {
        let storage = FakeStorage::default();
        let config = WebCacheConfig {
            backend: WebCacheBackend::CompressedLocalStorage,
            max_size_mb: VALID_CONFIG_MB,
            auto_migrate: false,
            enable_compression: true,
        };

        save_config_to_storage(&storage, &config).expect("config should save");
        let loaded = load_config_from_storage(&storage)
            .expect("config read should succeed")
            .expect("config should exist");

        assert_eq!(loaded, config);
        assert!(storage.contains_key(CACHE_CONFIG_STORAGE_KEY));
    }

    #[test]
    fn corrupt_config_returns_structured_error() {
        let storage = FakeStorage::default();
        storage.insert(CACHE_CONFIG_STORAGE_KEY, CORRUPT_CONFIG_VALUE);

        let error =
            load_config_from_storage(&storage).expect_err("corrupt configuration must fail closed");
        assert!(matches!(error, WebCacheConfigError::SerializationFailed(_)));
    }

    #[test]
    fn failed_config_save_maps_to_structured_config_error() {
        let storage = FakeStorage::default();
        storage.fail_writes_with(WebCacheStorageError::operation_failed(
            WebCacheStorageOperation::Write,
            CACHE_CONFIG_STORAGE_KEY,
            SAVE_FAILURE_REASON,
        ));

        let error = save_config_to_storage(&storage, &WebCacheConfig::default())
            .expect_err("failed storage write should map to config error");

        assert!(matches!(error, WebCacheConfigError::SaveFailed));
    }

    // r[verify pipeline-execution.bounded-web-cache-futures.scenario.compatibility]
    // r[verify pipeline-execution.bounded-web-cache-futures.scenario.strict-gate]
    #[test]
    fn enumeration_failure_maps_to_structured_config_error() {
        let error = config_error_from_storage_error(WebCacheStorageError::enumeration_failed(
            CACHE_ENTRY_KEY_PREFIX,
            ENUMERATION_FAILURE_REASON,
        ));

        assert!(matches!(error, WebCacheConfigError::SaveFailed));
    }

    #[test]
    fn storage_usage_counts_only_selected_cache_entries() {
        let storage = FakeStorage::default();
        storage.insert(STORAGE_KEY, CACHE_VALUE);
        storage.insert(OTHER_STORAGE_KEY, OTHER_VALUE);
        let entries = storage
            .entries_with_prefix(CACHE_ENTRY_KEY_PREFIX)
            .expect("entries should enumerate");

        let usage = storage_usage_from_entries(&entries, WebCacheBackend::CompressedLocalStorage);

        assert_eq!(usage.item_count, ENTRY_COUNT);
        assert!(usage.used_mb > EMPTY_STORAGE_USED_MB);
        assert!(usage.percent_used > EMPTY_STORAGE_USED_MB);
    }

    #[test]
    fn empty_storage_usage_is_zero_percent() {
        let usage = storage_usage_from_entries(&[], WebCacheBackend::CompressedLocalStorage);

        assert_eq!(usage.item_count, EMPTY_ENTRY_COUNT);
        assert_eq!(usage.used_mb, EMPTY_STORAGE_USED_MB);
        assert_eq!(usage.percent_used, EMPTY_STORAGE_USED_MB);
    }

    #[derive(Clone, Default)]
    struct FakeStorage {
        items: Rc<RefCell<HashMap<String, String>>>,
        write_failure: Rc<RefCell<Option<WebCacheStorageError>>>,
    }

    impl FakeStorage {
        fn insert(&self, key: &str, value: &str) {
            self.items
                .borrow_mut()
                .insert(key.to_string(), value.to_string());
        }

        fn contains_key(&self, key: &str) -> bool {
            self.items.borrow().contains_key(key)
        }

        fn fail_writes_with(&self, error: WebCacheStorageError) {
            self.write_failure.borrow_mut().replace(error);
        }
    }

    impl CacheStoragePort for FakeStorage {
        fn get_item(&self, key: &str) -> Result<Option<String>, WebCacheStorageError> {
            Ok(self.items.borrow().get(key).cloned())
        }

        fn set_item(&self, key: &str, value: &str) -> Result<(), WebCacheStorageError> {
            if let Some(error) = self.write_failure.borrow().clone() {
                return Err(error);
            }
            self.insert(key, value);
            Ok(())
        }

        fn remove_item(&self, key: &str) -> Result<(), WebCacheStorageError> {
            self.items.borrow_mut().remove(key);
            Ok(())
        }

        fn entries_with_prefix(
            &self,
            prefix: &str,
        ) -> Result<Vec<StorageEntry>, WebCacheStorageError> {
            let mut entries: Vec<StorageEntry> = self
                .items
                .borrow()
                .iter()
                .filter(|(key, _)| key.starts_with(prefix))
                .map(|(key, value)| StorageEntry::new(key.clone(), value.len()))
                .collect();
            entries.sort_by(|left, right| left.key.cmp(&right.key));
            Ok(entries)
        }
    }
}
