//! Feature flags for controlling application behavior
//!
//! Functional core: FeatureFlags struct + build_feature_flags() (pure).
//! Imperative shell: from_env() reads environment variables.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Feature flags configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureFlags {
    /// Use the new flexible layout system
    pub use_flexible_layout: bool,

    /// Enable experimental features
    pub enable_experimental: bool,

    /// Enable debug overlays
    pub enable_debug_overlays: bool,

    /// Enable performance monitoring
    pub enable_performance_monitoring: bool,
}

impl Default for FeatureFlags {
    fn default() -> Self {
        Self {
            use_flexible_layout: true,
            enable_experimental: false,
            enable_debug_overlays: cfg!(debug_assertions),
            enable_performance_monitoring: false,
        }
    }
}

/// Functional core: build feature flags from environment variable data.
pub fn build_feature_flags(env_vars: &HashMap<String, String>) -> FeatureFlags {
    debug_assert!(env_vars.len() <= env_vars.capacity());
    debug_assert!(env_vars.keys().all(|key| !key.is_empty()));

    let mut flags = FeatureFlags::default();

    if env_vars
        .get("SEAGLASS_USE_FLEXIBLE_LAYOUT")
        .map(|v| v.as_str())
        == Some("true")
    {
        flags.use_flexible_layout = true;
    }
    if env_vars
        .get("SEAGLASS_ENABLE_EXPERIMENTAL")
        .map(|v| v.as_str())
        == Some("true")
    {
        flags.enable_experimental = true;
    }
    if env_vars
        .get("SEAGLASS_ENABLE_DEBUG_OVERLAYS")
        .map(|v| v.as_str())
        == Some("true")
    {
        flags.enable_debug_overlays = true;
    }
    if env_vars
        .get("SEAGLASS_ENABLE_PERFORMANCE_MONITORING")
        .map(|v| v.as_str())
        == Some("true")
    {
        flags.enable_performance_monitoring = true;
    }

    flags
}

impl FeatureFlags {
    /// Imperative shell: load feature flags from environment variables.
    pub fn from_env() -> Self {
        let env_keys = [
            "SEAGLASS_USE_FLEXIBLE_LAYOUT",
            "SEAGLASS_ENABLE_EXPERIMENTAL",
            "SEAGLASS_ENABLE_DEBUG_OVERLAYS",
            "SEAGLASS_ENABLE_PERFORMANCE_MONITORING",
        ];

        let env_vars: HashMap<String, String> = env_keys
            .iter()
            .filter_map(|&key| std::env::var(key).ok().map(|val| (key.to_string(), val)))
            .collect();

        build_feature_flags(&env_vars)
    }

    /// Check if flexible layout is enabled
    pub fn is_flexible_layout_enabled(&self) -> bool {
        self.use_flexible_layout
    }
}

/// Global feature flags instance
pub static FEATURE_FLAGS: LazyLock<FeatureFlags> = LazyLock::new(FeatureFlags::from_env);
