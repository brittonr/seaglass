//! Unified storage service
//!
//! Provides a consistent interface for data persistence across platforms

use crate::{
    traits::{StorageInfo, StorageWriteRequest},
    PlatformError,
};
use serde::{de::DeserializeOwned, Serialize};

/// Service for handling data storage in a platform-agnostic way
pub struct StorageService;

impl StorageService {
    /// Store data with automatic serialization
    pub fn store<T: Serialize>(key: &str, data: &T) -> Result<(), PlatformError> {
        let serialized = serde_json::to_string(data)?;
        Self::store_string(StorageWriteRequest {
            key,
            data: &serialized,
        })
    }

    /// Retrieve and deserialize data
    pub fn retrieve<T: DeserializeOwned>(key: &str) -> Result<Option<T>, PlatformError> {
        match Self::retrieve_string(key)? {
            Some(serialized) => {
                let data = serde_json::from_str(&serialized)?;
                Ok(Some(data))
            }
            None => Ok(None),
        }
    }

    /// Store a string value
    pub fn store_string(request: StorageWriteRequest<'_>) -> Result<(), PlatformError> {
        #[cfg(target_arch = "wasm32")]
        {
            Self::store_wasm(request)
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::store_native(request)
        }
    }

    /// Retrieve a string value
    pub fn retrieve_string(key: &str) -> Result<Option<String>, PlatformError> {
        #[cfg(target_arch = "wasm32")]
        {
            Self::retrieve_wasm(key)
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::retrieve_native(key)
        }
    }

    /// Remove data by key
    pub fn remove(key: &str) -> Result<(), PlatformError> {
        #[cfg(target_arch = "wasm32")]
        {
            Self::remove_wasm(key)
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::remove_native(key)
        }
    }

    /// Check if data exists for a key
    pub fn exists(key: &str) -> bool {
        Self::retrieve_string(key)
            .map(|opt| opt.is_some())
            .unwrap_or(false)
    }

    /// Get all stored keys
    pub fn list_keys() -> Result<Vec<String>, PlatformError> {
        #[cfg(target_arch = "wasm32")]
        {
            Self::list_keys_wasm()
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::list_keys_native()
        }
    }

    /// Clear all stored data
    pub fn clear_all() -> Result<(), PlatformError> {
        #[cfg(target_arch = "wasm32")]
        {
            Self::clear_all_wasm()
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::clear_all_native()
        }
    }

    /// Get storage usage information
    pub fn get_storage_info() -> Result<StorageInfo, PlatformError> {
        #[cfg(target_arch = "wasm32")]
        {
            Self::get_storage_info_wasm()
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::get_storage_info_native()
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn store_wasm(request: StorageWriteRequest<'_>) -> Result<(), PlatformError> {
        let window = web_sys::window()
            .ok_or_else(|| PlatformError::WebApi("No window object".to_string()))?;
        let storage = window
            .local_storage()
            .map_err(|_| PlatformError::WebApi("Failed to access localStorage".to_string()))?
            .ok_or_else(|| PlatformError::WebApi("localStorage not available".to_string()))?;

        storage.set_item(request.key, request.data).map_err(|_| {
            PlatformError::Storage(format!("Failed to store item with key: {}", request.key))
        })?;

        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    fn retrieve_wasm(key: &str) -> Result<Option<String>, PlatformError> {
        let window = web_sys::window()
            .ok_or_else(|| PlatformError::WebApi("No window object".to_string()))?;
        let storage = window
            .local_storage()
            .map_err(|_| PlatformError::WebApi("Failed to access localStorage".to_string()))?
            .ok_or_else(|| PlatformError::WebApi("localStorage not available".to_string()))?;

        storage.get_item(key).map_err(|_| {
            PlatformError::Storage(format!("Failed to retrieve item with key: {}", key))
        })
    }

    #[cfg(target_arch = "wasm32")]
    fn remove_wasm(key: &str) -> Result<(), PlatformError> {
        let window = web_sys::window()
            .ok_or_else(|| PlatformError::WebApi("No window object".to_string()))?;
        let storage = window
            .local_storage()
            .map_err(|_| PlatformError::WebApi("Failed to access localStorage".to_string()))?
            .ok_or_else(|| PlatformError::WebApi("localStorage not available".to_string()))?;

        storage.remove_item(key).map_err(|_| {
            PlatformError::Storage(format!("Failed to remove item with key: {}", key))
        })?;

        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    fn list_keys_wasm() -> Result<Vec<String>, PlatformError> {
        let window = web_sys::window()
            .ok_or_else(|| PlatformError::WebApi("No window object".to_string()))?;
        let storage = window
            .local_storage()
            .map_err(|_| PlatformError::WebApi("Failed to access localStorage".to_string()))?
            .ok_or_else(|| PlatformError::WebApi("localStorage not available".to_string()))?;

        let length = storage
            .length()
            .map_err(|_| PlatformError::Storage("Failed to get storage length".to_string()))?;

        let mut keys = Vec::with_capacity(length as usize);
        for i in 0..length {
            if let Ok(Some(key)) = storage.key(i) {
                keys.push(key);
            }
        }

        keys.sort();
        Ok(keys)
    }

    #[cfg(target_arch = "wasm32")]
    fn clear_all_wasm() -> Result<(), PlatformError> {
        let window = web_sys::window()
            .ok_or_else(|| PlatformError::WebApi("No window object".to_string()))?;
        let storage = window
            .local_storage()
            .map_err(|_| PlatformError::WebApi("Failed to access localStorage".to_string()))?
            .ok_or_else(|| PlatformError::WebApi("localStorage not available".to_string()))?;

        storage
            .clear()
            .map_err(|_| PlatformError::Storage("Failed to clear storage".to_string()))?;

        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    fn get_storage_info_wasm() -> Result<StorageInfo, PlatformError> {
        use crate::traits::PlatformStorageInfo;

        let keys = Self::list_keys_wasm()?;
        let total_keys = keys.len();

        // Estimate usage by checking all stored values
        let mut estimated_usage = 0u64;
        for key in &keys {
            if let Ok(Some(value)) = Self::retrieve_wasm(key) {
                estimated_usage += (key.len() + value.len()) as u64;
            }
        }

        Ok(StorageInfo {
            used_bytes: estimated_usage,
            available_bytes: None, // Browser doesn't provide this info reliably
            total_keys,
            platform_specific: PlatformStorageInfo::Wasm {
                quota_exceeded: false, // Would need to detect this through error handling
                estimated_usage,
            },
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn store_native(request: StorageWriteRequest<'_>) -> Result<(), PlatformError> {
        use std::fs;

        let storage_dir = Self::get_storage_dir();
        fs::create_dir_all(&storage_dir)?;

        let file_path = storage_dir.join(format!("{}.json", Self::sanitize_key(request.key)));
        crate::atomic_write::write_atomic(&file_path, request.data.as_bytes())?;

        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn retrieve_native(key: &str) -> Result<Option<String>, PlatformError> {
        use std::fs;

        let storage_dir = Self::get_storage_dir();
        let file_path = storage_dir.join(format!("{}.json", Self::sanitize_key(key)));

        match fs::read_to_string(file_path) {
            Ok(content) => Ok(Some(content)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(PlatformError::from(e)),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "native storage removal performs filesystem effects in the imperative shell"
        )
    )]
    fn remove_native(key: &str) -> Result<(), PlatformError> {
        use std::fs;

        let storage_dir = Self::get_storage_dir();
        let file_path = storage_dir.join(format!("{}.json", Self::sanitize_key(key)));

        match fs::remove_file(file_path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(PlatformError::from(e)),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn list_keys_native() -> Result<Vec<String>, PlatformError> {
        use std::fs;

        let storage_dir = Self::get_storage_dir();

        if !storage_dir.exists() {
            return Ok(Vec::new());
        }

        let entries = fs::read_dir(storage_dir)?;
        let mut keys = Vec::with_capacity(entries.size_hint().0);

        for entry in entries {
            let entry = entry?;
            let path = entry.path();

            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    keys.push(stem.to_string());
                }
            }
        }

        keys.sort();
        Ok(keys)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn clear_all_native() -> Result<(), PlatformError> {
        use std::fs;

        let storage_dir = Self::get_storage_dir();

        if storage_dir.exists() {
            fs::remove_dir_all(&storage_dir)?;
        }

        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn get_storage_info_native() -> Result<StorageInfo, PlatformError> {
        use crate::traits::PlatformStorageInfo;
        use std::fs;

        let storage_dir = Self::get_storage_dir();
        let keys = Self::list_keys_native()?;
        let total_keys = keys.len();

        let mut used_bytes = 0u64;
        if storage_dir.exists() {
            for entry in fs::read_dir(&storage_dir)? {
                let entry = entry?;
                let metadata = entry.metadata()?;
                used_bytes += metadata.len();
            }
        }

        // Try to get disk space information
        let disk_free = Self::get_disk_free_space(&storage_dir).unwrap_or(0);

        Ok(StorageInfo {
            used_bytes,
            available_bytes: Some(disk_free),
            total_keys,
            platform_specific: PlatformStorageInfo::Native {
                storage_path: storage_dir.to_string_lossy().to_string(),
                disk_free,
            },
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambient_env,
            reason = "native storage shell resolves the host application-data directory before file operations"
        )
    )]
    fn get_storage_dir() -> std::path::PathBuf {
        use std::env;

        if let Ok(app_data) = env::var("APPDATA") {
            // Windows
            std::path::PathBuf::from(app_data).join("seaglass")
        } else if let Ok(home) = env::var("HOME") {
            // Unix-like systems
            std::path::PathBuf::from(home)
                .join(".config")
                .join("seaglass")
        } else {
            // Fallback
            std::path::PathBuf::from(".seaglass")
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn sanitize_key(key: &str) -> String {
        // Replace unsafe filename characters
        key.chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
                c => c,
            })
            .collect()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn get_disk_free_space(path: &std::path::Path) -> Option<u64> {
        crate::native::fs_utils::get_available_space(path).ok()
    }
}
