#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_platform::traits::{FileOperations, MemoryOperations, StorageOperations};
use seaglass_platform::PlatformAdapter;
use std::error::Error;

const CSV_FILE_NAME: &str = "compat.csv";
const CSV_EXTENSION: &str = "csv";
const STORAGE_KEY: &str = "compat-key";
const STORAGE_VALUE: &str = "{\"ok\":true}";
const MEMORY_LIMIT_BYTES: u64 = 67_108_864;
const MEMORY_USAGE_BYTES: usize = 1024;
const STORAGE_USED_BYTES: u64 = 512;
const STORAGE_AVAILABLE_BYTES: u64 = 4096;
const TOTAL_KEYS: usize = 1;
const CACHE_ERROR_TEXT: &str = "adapter disabled";

#[test]
fn root_facade_reexports_core_traits_and_types() -> Result<(), Box<dyn Error>> {
    let adapter = CompatAdapter;
    let info = adapter.get_file_info(CSV_FILE_NAME)?;
    let loaded = adapter.retrieve_data_json(STORAGE_KEY)?;

    assert_eq!(require_platform_adapter(&adapter), MEMORY_LIMIT_BYTES);
    assert_eq!(info.extension.as_deref(), Some(CSV_EXTENSION));
    assert_eq!(loaded.as_deref(), Some(STORAGE_VALUE));
    Ok(())
}

#[test]
fn root_facade_reexports_core_errors_for_negative_paths() -> Result<(), Box<dyn Error>> {
    let adapter = CompatAdapter;
    let Err(error) = adapter.load_file(CSV_FILE_NAME) else {
        return Err(std::io::Error::other("compat adapter load should fail").into());
    };

    assert!(matches!(
        error,
        seaglass_platform::PlatformError::UnsupportedPlatform(message) if message.contains("load")
    ));
    Ok(())
}

#[test]
fn pipeline_owner_cache_capability_remains_available() {
    let capability = seaglass_pipeline::cache::provider::CacheCapability::disabled();

    assert!(!capability.is_enabled());
}

#[test]
fn pipeline_owner_cache_port_errors_remain_structured() {
    let error = seaglass_pipeline::cache::provider::CachePortError::AdapterFailure {
        reason: CACHE_ERROR_TEXT.to_string(),
    };

    assert_eq!(
        error.to_string(),
        format!("cache adapter failed: {CACHE_ERROR_TEXT}")
    );
}

fn require_platform_adapter(adapter: &impl PlatformAdapter) -> u64 {
    adapter.get_memory_limit()
}

struct CompatAdapter;

impl FileOperations for CompatAdapter {
    fn save_file(
        &self,
        _filename: &str,
        _content: &[u8],
    ) -> Result<(), seaglass_platform::PlatformError> {
        Ok(())
    }

    fn load_file(&self, _path: &str) -> Result<Vec<u8>, seaglass_platform::PlatformError> {
        Err(seaglass_platform::PlatformError::UnsupportedPlatform(
            "compat load unavailable".to_string(),
        ))
    }

    fn file_exists(&self, _path: &str) -> bool {
        true
    }

    fn get_file_info(
        &self,
        path: &str,
    ) -> Result<seaglass_platform::FileInfo, seaglass_platform::PlatformError> {
        Ok(seaglass_platform::FileInfo::new(path.to_string()))
    }
}

impl StorageOperations for CompatAdapter {
    fn store_data_json(
        &self,
        _request: seaglass_platform::StorageWriteRequest<'_>,
    ) -> Result<(), seaglass_platform::PlatformError> {
        Ok(())
    }

    fn retrieve_data_json(
        &self,
        key: &str,
    ) -> Result<Option<String>, seaglass_platform::PlatformError> {
        assert_eq!(key, STORAGE_KEY);
        Ok(Some(STORAGE_VALUE.to_string()))
    }

    fn remove_data(&self, _key: &str) -> Result<(), seaglass_platform::PlatformError> {
        Ok(())
    }

    fn has_data(&self, _key: &str) -> bool {
        true
    }

    fn list_keys(&self) -> Result<Vec<String>, seaglass_platform::PlatformError> {
        Ok(vec![STORAGE_KEY.to_string()])
    }

    fn clear_all(&self) -> Result<(), seaglass_platform::PlatformError> {
        Ok(())
    }

    fn get_storage_info(
        &self,
    ) -> Result<seaglass_platform::StorageInfo, seaglass_platform::PlatformError> {
        Ok(seaglass_platform::StorageInfo {
            used_bytes: STORAGE_USED_BYTES,
            available_bytes: Some(STORAGE_AVAILABLE_BYTES),
            total_keys: TOTAL_KEYS,
            platform_specific: seaglass_platform::PlatformStorageInfo::Native {
                storage_path: STORAGE_KEY.to_string(),
                disk_free: STORAGE_AVAILABLE_BYTES,
            },
        })
    }
}

impl MemoryOperations for CompatAdapter {
    fn get_memory_limit(&self) -> u64 {
        MEMORY_LIMIT_BYTES
    }

    fn get_memory_usage(&self) -> Option<usize> {
        Some(MEMORY_USAGE_BYTES)
    }

    fn is_memory_pressure(&self) -> bool {
        false
    }

    fn suggest_cleanup(&self) -> Vec<String> {
        Vec::new()
    }
}

impl PlatformAdapter for CompatAdapter {}
