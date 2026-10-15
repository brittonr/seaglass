//! Re-exports of pipeline cache/config types for component consumption.
//!
//! Components import from here instead of the engine crate directly.

pub use seaglass_types::cache_config::{get_storage_limits, StorageLimits};
#[cfg(target_arch = "wasm32")]
pub use seaglass_types::cache_config::{StorageUsage, WebCacheConfig};
