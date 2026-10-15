//! WASM file-operation shell for the platform adapter.

use crate::DownloadService;
use seaglass_platform_core::{FileInfo, PlatformError};

/// Save bytes by triggering the browser download shell.
pub fn save_file(filename: &str, content: &[u8]) -> Result<(), PlatformError> {
    DownloadService::download_file(filename, content)
}

/// Direct path-based file loading is unavailable in browsers without user input.
pub fn load_file(_path: &str) -> Result<Vec<u8>, PlatformError> {
    Err(PlatformError::UnsupportedPlatform(
        "Direct file loading not supported in WASM. Use file input events instead.".to_string(),
    ))
}

/// WASM cannot query arbitrary local filesystem paths.
pub fn file_exists(_path: &str) -> bool {
    false
}

/// Build portable file metadata from the caller-visible path/name.
pub fn file_info(path: &str) -> FileInfo {
    FileInfo::new(path.to_string())
}
