//! Pipeline cache core and adapter contracts.
//!
//! Reusable execution consumes an injected application-owned capability.
//! Runtime composition shells select native disk or browser adapters.
//!
//! r[impl caching.trait-seams.cache-bounds]
//! r[impl caching.trait-seams.cache-bounds.platform]
//! r[verify caching.trait-seams.cache-bounds.single-body]
//! r[verify caching.trait-seams.cache-bounds.no-duplication]

pub mod facts;
mod native;
pub mod port;
pub mod provider;
#[cfg(any(target_arch = "wasm32", test))]
pub mod web;
#[cfg(any(target_arch = "wasm32", test))]
pub mod web_config;
#[cfg(any(target_arch = "wasm32", test))]
pub mod web_storage;

// Re-export native backend types
pub use native::{CacheConfig, CacheEntry, CacheError, NativeCacheAdapter, PipelineCache};
// native::CacheStats is renamed to avoid conflict with the trait-level CacheStats
pub use native::CacheStats as NativeCacheStats;

/// Backend-neutral cache statistics reported by pipeline execution.
#[derive(Debug, Clone)]
pub struct CacheStats {
    pub entry_count: usize,
    pub total_size_mb: f64,
    pub cache_hits: usize,
    pub cache_misses: usize,
}

// Re-export pure web cache configuration types.
#[cfg(target_arch = "wasm32")]
pub use web_config::{StorageUsage, WebCacheBackend, WebCacheConfig, WebCacheConfigError};

// ---------------------------------------------------------------------------
// Storage info helpers
// ---------------------------------------------------------------------------

pub use seaglass_types::cache_config::{get_storage_limits, StorageLimits};

pub fn get_optimization_recommendations() -> Vec<&'static str> {
    let mut recommendations = vec![
        "Skip-unchanged: Works in all environments",
        "Memory tracking: Works in all environments",
    ];

    #[cfg(not(target_arch = "wasm32"))]
    {
        recommendations.push("Disk cache: Full Parquet support with compression");
        recommendations.push("Use --cache-dir to specify cache location");
    }

    #[cfg(target_arch = "wasm32")]
    {
        recommendations.push("Web cache: Compressed localStorage (10MB effective)");
    }

    recommendations
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    const SELECTED_WEB_CACHE_SOURCE_COUNT: usize = 4;
    const REUSABLE_EXECUTOR_SOURCE_COUNT: usize = 3;
    const DIRECT_BROWSER_IMPORT_MARKERS: [&str; 5] = [
        concat!("web", "_sys"),
        concat!("wasm", "_bindgen"),
        concat!("js", "_sys"),
        concat!("Storage", "Service::"),
        concat!("PlatformWeb", "CacheStorage"),
    ];
    const HIDDEN_BACKEND_CONSTRUCTOR_MARKERS: [&str; 5] = [
        concat!("NativeCache", "Adapter"),
        concat!("CompressedWeb", "Cache"),
        concat!("PipelineCache", "::new"),
        concat!("Unified", "Cache"),
        concat!("DefaultCache", "Provider"),
    ];

    #[test]
    fn selected_web_cache_sources_reject_direct_browser_imports() {
        let sources = selected_web_cache_sources();

        assert_eq!(sources.len(), SELECTED_WEB_CACHE_SOURCE_COUNT);
        assert_no_direct_browser_imports(&sources)
            .expect("selected web cache core sources should stay browser-neutral");
    }

    #[test]
    fn reusable_execution_rejects_hidden_backend_constructors() {
        let sources = reusable_executor_sources();
        let mut findings = Vec::new();
        for (path, source) in sources {
            for marker in HIDDEN_BACKEND_CONSTRUCTOR_MARKERS {
                if source.contains(marker) {
                    findings.push(format!("{path}: contains hidden constructor {marker}"));
                }
            }
        }

        assert_eq!(findings.len(), 0, "{}", findings.join("\n"));
    }

    #[test]
    fn browser_import_guard_reports_offending_source() {
        let source = concat!("use ", "web", "_sys::window;");
        let error = assert_no_direct_browser_imports(&[("bad.rs", source)])
            .expect_err("direct browser imports must fail the audit");

        assert!(error.contains("bad.rs"));
        assert!(error.contains(DIRECT_BROWSER_IMPORT_MARKERS[0]));
    }

    fn reusable_executor_sources() -> [(&'static str, &'static str); REUSABLE_EXECUTOR_SOURCE_COUNT]
    {
        [
            (
                "seaglass-pipeline/src/executor/cache_strategy.rs",
                include_str!("../executor/cache_strategy.rs"),
            ),
            (
                "seaglass-pipeline/src/executor/options.rs",
                include_str!("../executor/options.rs"),
            ),
            (
                "seaglass-pipeline/src/executor/runtime_state.rs",
                include_str!("../executor/runtime_state.rs"),
            ),
        ]
    }

    fn selected_web_cache_sources(
    ) -> [(&'static str, &'static str); SELECTED_WEB_CACHE_SOURCE_COUNT] {
        [
            ("seaglass-pipeline/src/cache/mod.rs", include_str!("mod.rs")),
            ("seaglass-pipeline/src/cache/web.rs", include_str!("web.rs")),
            (
                "seaglass-pipeline/src/cache/web_config.rs",
                include_str!("web_config.rs"),
            ),
            (
                "seaglass-pipeline/src/cache/web_storage.rs",
                include_str!("web_storage.rs"),
            ),
        ]
    }

    fn assert_no_direct_browser_imports(sources: &[(&str, &str)]) -> Result<(), String> {
        let mut findings = Vec::new();
        for (path, source) in sources {
            for marker in DIRECT_BROWSER_IMPORT_MARKERS {
                if source.contains(marker) {
                    findings.push(format!(
                        "{path}: contains direct browser import marker {marker}"
                    ));
                }
            }
        }
        if findings.is_empty() {
            return Ok(());
        }
        Err(findings.join("\n"))
    }
}
