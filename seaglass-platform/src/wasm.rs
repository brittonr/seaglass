//! WASM-specific platform implementations
//!
//! Provides browser-specific implementations for file operations, storage, and memory management

pub(crate) mod download_ops;
mod file_ops;
mod memory_ops;
mod storage_ops;

use crate::{
    traits::{
        FileInfo, FileOperations, MemoryOperations, PlatformAdapter, StorageInfo,
        StorageOperations, StorageWriteRequest,
    },
    PlatformError,
};

pub use memory_ops::WASM_MEMORY_LIMIT;

/// WASM-specific platform adapter
pub struct WasmAdapter {
    memory_limit_bytes: u64,
}

impl WasmAdapter {
    pub fn new() -> Self {
        Self {
            memory_limit_bytes: WASM_MEMORY_LIMIT,
        }
    }

    pub fn with_memory_limit(mut self, limit_bytes: u64) -> Self {
        self.memory_limit_bytes = limit_bytes;
        self
    }
}

impl Default for WasmAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl FileOperations for WasmAdapter {
    fn save_file(&self, filename: &str, content: &[u8]) -> Result<(), PlatformError> {
        file_ops::save_file(filename, content)
    }

    fn load_file(&self, path: &str) -> Result<Vec<u8>, PlatformError> {
        file_ops::load_file(path)
    }

    fn file_exists(&self, path: &str) -> bool {
        file_ops::file_exists(path)
    }

    fn get_file_info(&self, path: &str) -> Result<FileInfo, PlatformError> {
        Ok(file_ops::file_info(path))
    }
}

impl StorageOperations for WasmAdapter {
    fn store_data_json(&self, request: StorageWriteRequest<'_>) -> Result<(), PlatformError> {
        storage_ops::store_data_json(request)
    }

    fn retrieve_data_json(&self, key: &str) -> Result<Option<String>, PlatformError> {
        storage_ops::retrieve_data_json(key)
    }

    fn remove_data(&self, key: &str) -> Result<(), PlatformError> {
        storage_ops::remove_data(key)
    }

    fn has_data(&self, key: &str) -> bool {
        storage_ops::has_data(key)
    }

    fn list_keys(&self) -> Result<Vec<String>, PlatformError> {
        storage_ops::list_keys()
    }

    fn clear_all(&self) -> Result<(), PlatformError> {
        storage_ops::clear_all()
    }

    fn get_storage_info(&self) -> Result<StorageInfo, PlatformError> {
        storage_ops::storage_info()
    }
}

impl MemoryOperations for WasmAdapter {
    fn get_memory_limit(&self) -> u64 {
        self.memory_limit_bytes
    }

    fn get_memory_usage(&self) -> Option<usize> {
        memory_ops::get_memory_usage()
    }

    fn is_memory_pressure(&self) -> bool {
        memory_ops::is_memory_pressure(self.memory_limit_bytes, self.get_memory_usage())
    }

    fn suggest_cleanup(&self) -> Vec<String> {
        memory_ops::suggest_cleanup(self.is_memory_pressure(), self.get_storage_info())
    }
}

impl PlatformAdapter for WasmAdapter {
    // No associated types needed anymore
}

/// Utility functions for WASM-specific operations
pub mod utils {
    use super::*;

    /// Check if we're running in a browser environment
    pub fn is_browser() -> bool {
        web_sys::window().is_some()
    }

    /// Check if localStorage is available
    pub fn is_local_storage_available() -> bool {
        if let Some(window) = web_sys::window() {
            window.local_storage().is_ok()
        } else {
            false
        }
    }

    /// Check if the Performance API is available
    pub fn is_performance_api_available() -> bool {
        memory_ops::is_performance_api_available()
    }

    /// Get browser information
    pub fn get_browser_info() -> Option<BrowserInfo> {
        let window = web_sys::window()?;
        let navigator = window.navigator();

        Some(BrowserInfo {
            user_agent: navigator.user_agent().unwrap_or_default(),
            platform: navigator.platform().unwrap_or_default(),
            language: navigator.language().unwrap_or_default(),
            cookie_enabled: false, // cookie_enabled() method not available in web_sys
        })
    }

    /// Browser information structure
    #[derive(Debug, Clone)]
    pub struct BrowserInfo {
        pub user_agent: String,
        pub platform: String,
        pub language: String,
        pub cookie_enabled: bool,
    }
}
