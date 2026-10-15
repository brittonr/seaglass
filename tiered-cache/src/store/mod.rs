//! Tiered cache storage and orchestration.

mod access;
mod evict;
mod put;
mod report;

/// Maximum number of entries (hard bound regardless of byte budget).
pub const MAX_CACHE_ENTRIES: u32 = 10_000;

pub(super) const MAX_CACHE_ENTRIES_USIZE: usize = 10_000;
pub(crate) const MIN_CACHE_SIZE: u64 = 1024;
pub(crate) const MEBIBYTE_BYTES: u64 = 1024 * 1024;
pub(super) const INITIAL_CAPACITY: usize = 64;
pub(super) const EVICTION_HEADROOM_DIVISOR: u64 = 4;
pub(crate) const GROWTH_DIVISOR: u64 = 10;
pub(crate) const SHRINK_DIVISOR: u64 = 10;
pub(crate) const CRITICAL_SHRINK_DIVISOR: u64 = 2;
pub(super) const TIER_DISTRIBUTION_BUCKETS: usize = 3;

/// Options for inserting a value.
pub struct PutOptions {
    /// Size in bytes (caller-provided)
    pub size_bytes: u64,
    /// Compute cost used for eviction scoring and stats
    pub computation_cost_ms: u64,
    /// User-defined priority
    pub priority: crate::item::CachePriority,
}

/// Multi-tier cache with smart eviction and access prediction.
pub struct TieredCache<V: Clone> {
    pub(super) entries: std::collections::HashMap<String, crate::item::CacheEntry<V>>,
    pub(super) eviction_policy: crate::rank::EvictionPolicy,
    pub(super) max_size_bytes: std::sync::atomic::AtomicU64,
    pub(super) current_size_bytes: std::sync::atomic::AtomicU64,
    pub(super) stats: crate::metrics::CacheStatistics,
    pub(super) access_predictor: crate::forecast::AccessPredictor,
    pub(super) tier_thresholds: crate::rank::TierThresholds,
    pub(super) pressure_fn: Option<Box<dyn Fn() -> Option<crate::MemoryPressure>>>,
}

impl<V: Clone> TieredCache<V> {
    /// Create a new cache with a maximum size in megabytes.
    pub fn new(max_size_mb: u32) -> Self {
        let max_size_bytes = u64::from(max_size_mb)
            .saturating_mul(MEBIBYTE_BYTES)
            .max(MIN_CACHE_SIZE);
        Self {
            entries: std::collections::HashMap::with_capacity(INITIAL_CAPACITY),
            eviction_policy: crate::rank::EvictionPolicy::default(),
            max_size_bytes: std::sync::atomic::AtomicU64::new(max_size_bytes),
            current_size_bytes: std::sync::atomic::AtomicU64::new(0),
            stats: crate::metrics::CacheStatistics::new(),
            access_predictor: crate::forecast::AccessPredictor::new(),
            tier_thresholds: crate::rank::TierThresholds::default(),
            pressure_fn: None,
        }
    }

    /// Override the eviction policy.
    pub fn set_eviction_policy(&mut self, policy: crate::rank::EvictionPolicy) {
        self.eviction_policy = policy;
    }

    /// Override tier thresholds.
    pub fn set_tier_thresholds(&mut self, thresholds: crate::rank::TierThresholds) {
        self.tier_thresholds = thresholds;
    }

    /// Set a memory pressure callback. Called on each `put` to adapt size.
    pub fn set_pressure_fn<F>(&mut self, f: F)
    where
        F: Fn() -> Option<crate::MemoryPressure> + 'static,
    {
        self.pressure_fn = Some(Box::new(f));
    }
}
