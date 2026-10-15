//! WASM storage shell for the platform adapter.

use crate::StorageService;
use seaglass_platform_core::{
    validate_storage_key, PlatformError, StorageInfo, StorageWriteRequest,
};

/// Store JSON text in browser storage after pure key validation.
pub fn store_data_json(request: StorageWriteRequest<'_>) -> Result<(), PlatformError> {
    validate_storage_key(request.key)?;
    StorageService::store_string(request)
}

/// Retrieve JSON text from browser storage after pure key validation.
pub fn retrieve_data_json(key: &str) -> Result<Option<String>, PlatformError> {
    validate_storage_key(key)?;
    StorageService::retrieve(key)
}

/// Remove browser storage data after pure key validation.
pub fn remove_data(key: &str) -> Result<(), PlatformError> {
    validate_storage_key(key)?;
    StorageService::remove(key)
}

/// Check whether validated browser storage data exists.
pub fn has_data(key: &str) -> bool {
    validate_storage_key(key).is_ok() && StorageService::exists(key)
}

/// List all browser storage keys.
pub fn list_keys() -> Result<Vec<String>, PlatformError> {
    StorageService::list_keys()
}

/// Clear all browser storage keys.
pub fn clear_all() -> Result<(), PlatformError> {
    StorageService::clear_all()
}

/// Return browser storage usage information.
pub fn storage_info() -> Result<StorageInfo, PlatformError> {
    StorageService::get_storage_info()
}
