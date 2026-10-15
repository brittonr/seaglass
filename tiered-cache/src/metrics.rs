//! Cache statistics and reporting.
//!
//! - [`CacheStatistics`] — live atomic counters updated during cache operations
//! - [`CacheStats`] — immutable snapshot for reporting and analysis

const BYTES_PER_MEBIBYTE: f64 = 1024.0 * 1024.0;
const MILLIS_PER_SECOND: f64 = 1000.0;
const PERCENT_SCALE: f64 = 100.0;
const LOW_HIT_RATE_THRESHOLD: f64 = 0.5;
const HIGH_EVICTION_RATE_THRESHOLD: f64 = 0.1;
const COLD_TIER_RATIO_THRESHOLD: f64 = 0.5;
const MAX_SUGGESTIONS: usize = 9;

/// Live statistics with atomic counters.
#[derive(Debug, Default)]
pub struct CacheStatistics {
    pub hits: std::sync::atomic::AtomicU64,
    pub misses: std::sync::atomic::AtomicU64,
    pub evictions: std::sync::atomic::AtomicU64,
    pub total_compute_time_saved_ms: std::sync::atomic::AtomicU64,
}

impl CacheStatistics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_hit(&self, compute_time_saved_ms: u64) {
        self.hits.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.total_compute_time_saved_ms
            .fetch_add(compute_time_saved_ms, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn record_miss(&self) {
        self.misses
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn record_eviction(&self) {
        self.evictions
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn hits(&self) -> u64 {
        self.hits.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn misses(&self) -> u64 {
        self.misses.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn evictions(&self) -> u64 {
        self.evictions.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn total_compute_time_saved_ms(&self) -> u64 {
        self.total_compute_time_saved_ms
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn hit_rate(&self) -> f64 {
        let hits = self.hits();
        let total = hits.saturating_add(self.misses());
        if total == 0 {
            0.0
        } else {
            hits as f64 / total as f64
        }
    }
}

/// Immutable statistics snapshot returned by [`crate::TieredCache::stats`].
#[derive(Debug, Clone)]
pub struct CacheStats {
    pub total_entries: u32,
    pub total_size_bytes: u64,
    pub max_size_bytes: u64,
    pub hit_rate: f64,
    pub total_hits: u64,
    pub total_misses: u64,
    pub evictions: u64,
    pub time_saved_ms: u64,
    pub tier_distribution: std::collections::HashMap<String, u32>,
    pub avg_compute_time_ms: f64,
    pub memory_efficiency: f64,
}

impl std::fmt::Display for CacheStats {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the standard Display trait method cannot be declared const"
        )
    )]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Cache Stats: {} entries, {:.1}MB / {:.1}MB, Hit rate: {:.1}%, Time saved: {:.1}s",
            self.total_entries,
            self.total_size_bytes as f64 / BYTES_PER_MEBIBYTE,
            self.max_size_bytes as f64 / BYTES_PER_MEBIBYTE,
            self.hit_rate * PERCENT_SCALE,
            self.time_saved_ms as f64 / MILLIS_PER_SECOND
        )
    }
}

impl CacheStats {
    /// Suggest optimizations based on current stats.
    pub fn optimization_suggestions(&self) -> Vec<String> {
        let mut suggestions = Vec::with_capacity(MAX_SUGGESTIONS);

        if self.hit_rate < LOW_HIT_RATE_THRESHOLD {
            suggestions.push(
                "Low hit rate - consider increasing cache size or adjusting eviction policy"
                    .to_string(),
            );
        }

        let total_accesses = self.total_hits.saturating_add(self.total_misses);
        if total_accesses > 0 {
            let eviction_rate = self.evictions as f64 / total_accesses as f64;
            if eviction_rate > HIGH_EVICTION_RATE_THRESHOLD {
                suggestions.push(
                    "High eviction rate - consider increasing cache size or reducing entry sizes"
                        .to_string(),
                );
            }
        }

        let cold_count = *self.tier_distribution.get("cold").unwrap_or(&0);
        if self.total_entries > 0 {
            let cold_ratio = cold_count as f64 / self.total_entries as f64;
            if cold_ratio > COLD_TIER_RATIO_THRESHOLD {
                suggestions.push(
                    "Many cold entries - consider more aggressive eviction of rarely used data"
                        .to_string(),
                );
            }
        }

        suggestions
    }
}
