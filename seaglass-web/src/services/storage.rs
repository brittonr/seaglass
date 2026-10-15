//! Platform-specific storage abstraction
//!
//! Provides a unified interface for localStorage that works around
//! Send + Sync requirements in WASM builds.

#![allow(dead_code)]
use serde::de::DeserializeOwned;
use serde::Serialize;

#[cfg(target_arch = "wasm32")]
pub mod storage {
    use super::*;

    /// Set a value in localStorage (WASM implementation)
    pub fn set<T: Serialize>(
        key: &str,
        value: &T,
    ) -> Result<(), seaglass_types::common_errors::ServiceError> {
        let storage = crate::services::browser_platform::BrowserLocalStorage;
        crate::services::browser_platform::set_serialized(&storage, key, value)
    }

    /// Get a value from localStorage (WASM implementation)
    ///
    /// Tiger Style: This function returns Option for ergonomic "get or nothing" semantics,
    /// but logs errors to console instead of silently discarding them.
    pub fn get<T: DeserializeOwned>(key: &str) -> Option<T> {
        let storage = crate::services::browser_platform::BrowserLocalStorage;
        match crate::services::browser_platform::get_deserialized(&storage, key) {
            Ok(value) => value,
            Err(error) => {
                tracing::debug!("Failed to load '{}': {}", key, error);
                None
            }
        }
    }

    /// Remove a value from localStorage (WASM implementation)
    pub fn remove(key: &str) -> Result<(), seaglass_types::common_errors::ServiceError> {
        let storage = crate::services::browser_platform::BrowserLocalStorage;
        crate::services::browser_platform::JsonKeyValueStorage::remove_key(&storage, key)
    }

    /// Clear all localStorage (WASM implementation)
    pub fn clear() -> Result<(), seaglass_types::common_errors::ServiceError> {
        let storage = crate::services::browser_platform::BrowserLocalStorage;
        crate::services::browser_platform::JsonKeyValueStorage::clear(&storage)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub mod storage {
    use super::*;
    use dioxus_sdk::storage::{LocalStorage, StorageBacking};

    /// Set a value in localStorage (native implementation)
    pub fn set<T: Serialize + Send + Sync + Clone + 'static>(
        key: &str,
        value: &T,
    ) -> Result<(), seaglass_types::common_errors::ServiceError> {
        LocalStorage::set(key.to_string(), value);
        Ok(())
    }

    /// Get a value from localStorage (native implementation)
    pub fn get<T: DeserializeOwned + Send + Sync + Clone + 'static>(key: &str) -> Option<T> {
        LocalStorage::get(&key.to_string())
    }

    /// Remove a value from localStorage.
    ///
    /// No-op: dioxus-sdk's storage API does not expose a remove method.
    /// Values persist until the browser clears localStorage.
    pub fn remove(_key: &str) -> Result<(), seaglass_types::common_errors::ServiceError> {
        Ok(())
    }

    /// Clear all localStorage (native implementation).
    ///
    /// No-op: dioxus-sdk's storage API does not expose a clear method.
    /// Individual keys can be overwritten via `set`, but bulk removal
    /// is not supported on the native backend.
    pub fn clear() -> Result<(), seaglass_types::common_errors::ServiceError> {
        Ok(())
    }
}

// Re-export the storage functions at module level
pub use storage::{get, remove};
