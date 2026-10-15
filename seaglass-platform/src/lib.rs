#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::path_segment_repetition,
        tigerstyle::underscore_in_module_filename,
        tigerstyle::excessive_file_length,
        tigerstyle::borrowed_argument_types,
        reason = "platform adapter modules preserve native/browser provider names and concrete shell imports"
    )
)]
//! Cross-platform abstraction layer for file system, storage, and download operations.
//!
//! Imperative shell: platform-specific I/O, storage, and memory operations.
//!
//! This crate intentionally stays time-free: higher-level shells own timestamp
//! capture and pass already-named files / already-stamped metadata into platform
//! operations.
//!
//! Provides unified APIs for platform-specific operations,
//! eliminating code duplication between WASM and native implementations.

#[cfg(not(target_arch = "wasm32"))]
mod atomic_write;
pub mod diagnostics;
pub mod document_storage;
pub mod download;
#[cfg(not(target_arch = "wasm32"))]
pub mod output_publication;
pub mod providers;
mod storage;

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, MutexGuard};

    static CURRENT_DIR_LOCK: Mutex<()> = Mutex::new(());

    pub(crate) struct CurrentDirGuard {
        original: PathBuf,
        _lock: MutexGuard<'static, ()>,
    }

    impl CurrentDirGuard {
        pub(crate) fn enter(path: &Path) -> Self {
            let lock = CURRENT_DIR_LOCK
                .lock()
                .expect("cwd lock should be available");
            let original = std::env::current_dir().expect("current dir should be readable");
            std::env::set_current_dir(path).expect("test should enter temp dir");
            Self {
                original,
                _lock: lock,
            }
        }
    }

    impl Drop for CurrentDirGuard {
        fn drop(&mut self) {
            std::env::set_current_dir(&self.original).expect("test should restore cwd");
        }
    }
}

pub mod traits {
    pub use seaglass_platform_core::traits::*;
}

// Platform-specific implementations
#[cfg(not(target_arch = "wasm32"))]
pub mod native;
#[cfg(target_arch = "wasm32")]
pub mod wasm;

// Re-exports
pub use download::{DownloadService, TextDownloadMimeRequest, TextDownloadRequest};
pub use seaglass_platform_core::{
    write_clipboard_text, ClipboardTextWriter, FileInfo, FileOperations, MemoryOperations,
    PlatformAdapter, PlatformError, PlatformStorageInfo, StorageInfo, StorageOperations,
    StorageWriteRequest,
};
pub use storage::StorageService;

// Platform-specific re-exports
#[cfg(not(target_arch = "wasm32"))]
pub use native::NativeAdapter;
#[cfg(target_arch = "wasm32")]
pub use wasm::{WasmAdapter, WASM_MEMORY_LIMIT};

/// Main platform service that provides unified access to platform operations
pub struct PlatformService {
    adapter: Box<dyn PlatformAdapter>,
}

impl PlatformService {
    /// Create a new platform service with the appropriate adapter for the current platform
    pub fn new() -> Self {
        #[cfg(target_arch = "wasm32")]
        let adapter = Box::new(wasm::WasmAdapter::new());

        #[cfg(not(target_arch = "wasm32"))]
        let adapter = Box::new(native::NativeAdapter::new());

        Self { adapter }
    }

    /// Export data to a file using platform-appropriate method
    pub fn export_file(&self, filename: &str, content: &[u8]) -> Result<(), PlatformError> {
        self.adapter.save_file(filename, content)
    }

    /// Persist application state to storage
    pub fn persist_state<T: serde::Serialize>(
        &self,
        key: &str,
        state: &T,
    ) -> Result<(), PlatformError> {
        let json = serde_json::to_string(state)
            .map_err(|e| PlatformError::Serialization(e.to_string()))?;
        self.adapter
            .store_data_json(StorageWriteRequest { key, data: &json })
    }

    /// Load application state from storage
    pub fn load_state<T: serde::de::DeserializeOwned>(
        &self,
        key: &str,
    ) -> Result<Option<T>, PlatformError> {
        if let Some(json) = self.adapter.retrieve_data_json(key)? {
            let data = serde_json::from_str(&json)
                .map_err(|e| PlatformError::Deserialization(e.to_string()))?;
            Ok(Some(data))
        } else {
            Ok(None)
        }
    }

    /// Get the memory limit for the current platform
    pub fn memory_limit(&self) -> u64 {
        self.adapter.get_memory_limit()
    }
}

impl Default for PlatformService {
    fn default() -> Self {
        Self::new()
    }
}
