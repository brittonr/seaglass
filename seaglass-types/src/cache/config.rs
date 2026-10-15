//! Pure data types for pipeline cache configuration.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;

pub const DEFAULT_NATIVE_CACHE_DIR: &str = ".seaglass_cache";
pub const DEFAULT_NATIVE_CACHE_SIZE_MB: u64 = 1000;
pub const DEFAULT_NATIVE_CACHE_EXPIRATION_SECONDS: u64 = 86_400;
pub const COMPRESSED_LOCAL_STORAGE_MAX_MB: u64 = 10;
pub const NATIVE_STORAGE_MAX_MB: u64 = DEFAULT_NATIVE_CACHE_SIZE_MB;
pub const NATIVE_STORAGE_TYPICAL_COMPRESSION: f32 = 0.3;
pub const WEB_STORAGE_TYPICAL_COMPRESSION: f32 = 0.5;
pub const STORAGE_NEARLY_FULL_PERCENT: f64 = 90.0;

/// Configuration for the native pipeline cache.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    pub cache_dir: PathBuf,
    pub max_size_mb: u64,
    pub expiration_seconds: u64,
    pub compress: bool,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            cache_dir: PathBuf::from(DEFAULT_NATIVE_CACHE_DIR),
            max_size_mb: DEFAULT_NATIVE_CACHE_SIZE_MB,
            expiration_seconds: DEFAULT_NATIVE_CACHE_EXPIRATION_SECONDS,
            compress: true,
        }
    }
}

// ---------------------------------------------------------------------------
// Web cache types (pure data — platform methods stay in seaglass-pipeline)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Error)]
pub enum WebCacheConfigError {
    #[error("No window object available")]
    NoWindow,

    #[error("Failed to access localStorage")]
    LocalStorageAccessFailed,

    #[error("localStorage not available")]
    LocalStorageNotAvailable,

    #[error("Failed to serialize config: {0}")]
    SerializationFailed(String),

    #[error("Failed to save config to storage")]
    SaveFailed,

    #[error("Storage not available on native platform")]
    NativeNotSupported,

    #[error("{backend} is not available in this browser")]
    BackendNotAvailable { backend: String },

    #[error("Requested web cache size must be greater than zero")]
    ZeroSize,

    #[error("{backend} requires compression to be enabled")]
    CompressionRequired { backend: String },

    #[error("Requested size {requested_mb}MB exceeds {backend} capacity of {max_mb}MB")]
    SizeExceedsCapacity {
        requested_mb: u64,
        backend: String,
        max_mb: u64,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WebCacheBackend {
    #[default]
    CompressedLocalStorage,
}

impl WebCacheBackend {
    pub fn max_capacity_mb(&self) -> u64 {
        match self {
            Self::CompressedLocalStorage => COMPRESSED_LOCAL_STORAGE_MAX_MB,
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::CompressedLocalStorage => "Compressed Local Storage",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Self::CompressedLocalStorage => {
                "Compressed browser storage with LRU eviction (10MB effective)"
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebCacheConfig {
    pub backend: WebCacheBackend,
    pub max_size_mb: u64,
    /// Permit future backend migrations. This is a no-op while one backend exists.
    pub auto_migrate: bool,
    /// Enable the compression required by the compressed local-storage backend.
    pub enable_compression: bool,
}

impl Default for WebCacheConfig {
    fn default() -> Self {
        Self {
            backend: WebCacheBackend::default(),
            max_size_mb: COMPRESSED_LOCAL_STORAGE_MAX_MB,
            auto_migrate: true,
            enable_compression: true,
        }
    }
}

impl WebCacheConfig {
    pub fn compressed_local_storage() -> Self {
        Self {
            backend: WebCacheBackend::CompressedLocalStorage,
            max_size_mb: COMPRESSED_LOCAL_STORAGE_MAX_MB,
            auto_migrate: false,
            enable_compression: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageUsage {
    pub backend: WebCacheBackend,
    pub used_mb: f64,
    pub total_mb: f64,
    pub percent_used: f64,
    pub item_count: usize,
}

impl StorageUsage {
    pub fn is_nearly_full(&self) -> bool {
        self.percent_used > STORAGE_NEARLY_FULL_PERCENT
    }

    pub fn summary(&self) -> String {
        format!(
            "{}: {:.1}MB / {:.1}MB ({:.0}%) - {} items",
            self.backend.display_name(),
            self.used_mb,
            self.total_mb,
            self.percent_used,
            self.item_count
        )
    }
}

// ---------------------------------------------------------------------------
// Storage limits (platform-selected constants)
// ---------------------------------------------------------------------------

pub struct StorageLimits {
    pub cache_type: &'static str,
    pub max_size_mb: u64,
    pub typical_compression: f32,
}

pub fn get_storage_limits() -> StorageLimits {
    #[cfg(not(target_arch = "wasm32"))]
    {
        StorageLimits {
            cache_type: "Disk (Parquet)",
            max_size_mb: NATIVE_STORAGE_MAX_MB,
            typical_compression: NATIVE_STORAGE_TYPICAL_COMPRESSION,
        }
    }

    #[cfg(target_arch = "wasm32")]
    {
        StorageLimits {
            cache_type: "localStorage (Compressed)",
            max_size_mb: COMPRESSED_LOCAL_STORAGE_MAX_MB,
            typical_compression: WEB_STORAGE_TYPICAL_COMPRESSION,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        StorageUsage, WebCacheBackend, WebCacheConfig, WebCacheConfigError,
        COMPRESSED_LOCAL_STORAGE_MAX_MB, STORAGE_NEARLY_FULL_PERCENT,
    };

    const COMPRESSED_LOCAL_STORAGE_NAME: &str = "Compressed Local Storage";
    const COMPRESSED_LOCAL_STORAGE_DESCRIPTION: &str =
        "Compressed browser storage with LRU eviction (10MB effective)";
    const REQUESTED_TOO_LARGE_MB: u64 = COMPRESSED_LOCAL_STORAGE_MAX_MB.saturating_add(1);
    const BELOW_NEARLY_FULL_PERCENT: f64 = 89.0;
    const ABOVE_NEARLY_FULL_PERCENT: f64 = 91.0;
    const STORAGE_USED_MB: f64 = 1.0;
    const STORAGE_TOTAL_MB: f64 = 2.0;
    const STORAGE_ITEM_COUNT: usize = 3;

    #[test]
    fn web_cache_backend_default_stays_compressed_local_storage() {
        let backend = WebCacheBackend::default();

        assert_eq!(backend, WebCacheBackend::CompressedLocalStorage);
        assert_eq!(backend.max_capacity_mb(), COMPRESSED_LOCAL_STORAGE_MAX_MB);
        assert_eq!(backend.display_name(), COMPRESSED_LOCAL_STORAGE_NAME);
        assert_eq!(backend.description(), COMPRESSED_LOCAL_STORAGE_DESCRIPTION);
    }

    #[test]
    fn web_cache_config_default_stays_compressed_and_enabled() {
        let config = WebCacheConfig::default();

        assert_eq!(config.backend, WebCacheBackend::CompressedLocalStorage);
        assert_eq!(config.max_size_mb, COMPRESSED_LOCAL_STORAGE_MAX_MB);
        assert!(config.auto_migrate);
        assert!(config.enable_compression);
    }

    #[test]
    fn compressed_local_storage_constructor_keeps_migration_disabled() {
        let config = WebCacheConfig::compressed_local_storage();

        assert_eq!(config.backend, WebCacheBackend::CompressedLocalStorage);
        assert_eq!(config.max_size_mb, COMPRESSED_LOCAL_STORAGE_MAX_MB);
        assert!(!config.auto_migrate);
        assert!(config.enable_compression);
    }

    #[test]
    fn size_limit_error_reports_requested_backend_and_capacity() {
        let error = WebCacheConfigError::SizeExceedsCapacity {
            requested_mb: REQUESTED_TOO_LARGE_MB,
            backend: COMPRESSED_LOCAL_STORAGE_NAME.to_string(),
            max_mb: COMPRESSED_LOCAL_STORAGE_MAX_MB,
        };
        let message = error.to_string();

        assert!(message.contains(&REQUESTED_TOO_LARGE_MB.to_string()));
        assert!(message.contains(COMPRESSED_LOCAL_STORAGE_NAME));
        assert!(message.contains(&COMPRESSED_LOCAL_STORAGE_MAX_MB.to_string()));
    }

    #[test]
    fn storage_usage_nearly_full_boundary_is_strictly_greater_than_threshold() {
        let below = storage_usage_with_percent(BELOW_NEARLY_FULL_PERCENT);
        let equal = storage_usage_with_percent(STORAGE_NEARLY_FULL_PERCENT);
        let above = storage_usage_with_percent(ABOVE_NEARLY_FULL_PERCENT);

        assert!(!below.is_nearly_full());
        assert!(!equal.is_nearly_full());
        assert!(above.is_nearly_full());
    }

    fn storage_usage_with_percent(percent_used: f64) -> StorageUsage {
        StorageUsage {
            backend: WebCacheBackend::CompressedLocalStorage,
            used_mb: STORAGE_USED_MB,
            total_mb: STORAGE_TOTAL_MB,
            percent_used,
            item_count: STORAGE_ITEM_COUNT,
        }
    }
}
