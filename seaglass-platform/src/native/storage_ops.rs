//! Native storage shell for the platform adapter.

use crate::StorageService;
use seaglass_platform_core::{
    validate_storage_key, PlatformError, StorageInfo, StorageWriteRequest,
};

/// Named request for storing native JSON data.
pub(super) struct StoreJsonRequest<'a> {
    pub(super) key: &'a str,
    pub(super) data: &'a str,
}

/// Store JSON text after pure key validation.
pub(super) fn store_data_json(request: StoreJsonRequest<'_>) -> Result<(), PlatformError> {
    validate_storage_key(request.key)?;
    StorageService::store_string(StorageWriteRequest {
        key: request.key,
        data: request.data,
    })
}

/// Retrieve JSON text after pure key validation.
pub(super) fn retrieve_data_json(key: &str) -> Result<Option<String>, PlatformError> {
    validate_storage_key(key)?;
    StorageService::retrieve_string(key)
}

/// Remove JSON text after pure key validation.
pub(super) fn remove_data(key: &str) -> Result<(), PlatformError> {
    validate_storage_key(key)?;
    StorageService::remove(key)
}

/// Check whether validated data exists.
pub(super) fn has_data(key: &str) -> bool {
    validate_storage_key(key).is_ok() && StorageService::exists(key)
}

/// List all native storage keys.
pub(super) fn list_keys() -> Result<Vec<String>, PlatformError> {
    StorageService::list_keys()
}

/// Clear all native storage keys.
pub(super) fn clear_all() -> Result<(), PlatformError> {
    StorageService::clear_all()
}

/// Return native storage usage information.
pub(super) fn storage_info() -> Result<StorageInfo, PlatformError> {
    StorageService::get_storage_info()
}

#[cfg(test)]
mod tests {
    use super::{
        has_data, list_keys, remove_data, retrieve_data_json, storage_info, store_data_json,
        StoreJsonRequest,
    };
    use seaglass_platform_core::PlatformError;
    use std::path::Path;
    use std::sync::{Mutex, MutexGuard};

    const STORAGE_KEY: &str = "native_storage_roundtrip";
    const STORAGE_JSON: &str = "{\"ok\":true}";
    const INVALID_PATH_KEY: &str = "bad/key";

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn native_storage_roundtrip_lists_and_removes_key() {
        let temp_dir = tempfile::tempdir().expect("tempdir should be created");
        let _guard = EnvGuard::enter(temp_dir.path());

        store_data_json(StoreJsonRequest {
            key: STORAGE_KEY,
            data: STORAGE_JSON,
        })
        .expect("store should succeed");

        assert_eq!(
            retrieve_data_json(STORAGE_KEY).expect("retrieve should succeed"),
            Some(STORAGE_JSON.to_string())
        );
        assert!(has_data(STORAGE_KEY));
        assert!(list_keys()
            .expect("keys should list")
            .contains(&STORAGE_KEY.to_string()));
        assert!(
            storage_info().expect("storage info should load").used_bytes > 0,
            "storage should report persisted bytes"
        );

        remove_data(STORAGE_KEY).expect("remove should succeed");
        assert_eq!(
            retrieve_data_json(STORAGE_KEY).expect("retrieve after remove should succeed"),
            None
        );
    }

    #[test]
    fn native_storage_rejects_path_shaped_key() {
        let error = store_data_json(StoreJsonRequest {
            key: INVALID_PATH_KEY,
            data: STORAGE_JSON,
        })
        .expect_err("path-shaped key must fail");

        assert_storage_error_contains(error, "path separators");
        assert!(!has_data(INVALID_PATH_KEY));
    }

    fn assert_storage_error_contains(error: PlatformError, needle: &str) {
        let PlatformError::Storage(message) = error else {
            panic!("expected storage error");
        };
        assert!(message.contains(needle), "message was {message:?}");
    }

    struct EnvGuard {
        original_home: Option<String>,
        original_appdata: Option<String>,
        _lock: MutexGuard<'static, ()>,
    }

    impl EnvGuard {
        fn enter(home: &Path) -> Self {
            let lock = ENV_LOCK.lock().expect("env lock should be available");
            let original_home = std::env::var("HOME").ok();
            let original_appdata = std::env::var("APPDATA").ok();
            std::env::set_var("HOME", home);
            std::env::remove_var("APPDATA");
            Self {
                original_home,
                original_appdata,
                _lock: lock,
            }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            restore_var("HOME", self.original_home.as_deref());
            restore_var("APPDATA", self.original_appdata.as_deref());
        }
    }

    fn restore_var(name: &str, value: Option<&str>) {
        if let Some(value) = value {
            std::env::set_var(name, value);
        } else {
            std::env::remove_var(name);
        }
    }
}
