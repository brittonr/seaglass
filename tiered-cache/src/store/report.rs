impl<V: Clone> super::TieredCache<V> {
    /// Snapshot current statistics.
    pub fn stats(&self) -> crate::metrics::CacheStats {
        debug_assert!(
            self.entries.len() <= super::MAX_CACHE_ENTRIES_USIZE,
            "entries count exceeds maximum"
        );
        debug_assert!(
            self.current_size_bytes() <= self.max_size_bytes()
                || self
                    .entries
                    .values()
                    .any(|entry| entry.size_bytes > self.max_size_bytes()),
            "size within max unless an oversized entry exists"
        );

        let stats = crate::metrics::CacheStats {
            total_entries: entry_count_to_u32(self.entries.len()),
            total_size_bytes: self
                .current_size_bytes
                .load(std::sync::atomic::Ordering::Relaxed),
            max_size_bytes: self
                .max_size_bytes
                .load(std::sync::atomic::Ordering::Relaxed),
            hit_rate: self.stats.hit_rate(),
            total_hits: self.stats.hits(),
            total_misses: self.stats.misses(),
            evictions: self.stats.evictions(),
            time_saved_ms: self.stats.total_compute_time_saved_ms(),
            tier_distribution: self.tier_distribution(),
            avg_compute_time_ms: self.avg_compute_time_ms(),
            memory_efficiency: self.memory_efficiency(),
        };

        debug_assert_eq!(
            stats.total_entries,
            entry_count_to_u32(self.entries.len()),
            "entry count should match actual entries"
        );
        debug_assert!(
            stats.hit_rate >= 0.0 && stats.hit_rate <= 1.0,
            "hit rate in range"
        );

        stats
    }

    /// Convenience wrapper for [`crate::metrics::CacheStats::optimization_suggestions`].
    pub fn optimization_suggestions(&self) -> Vec<String> {
        self.stats().optimization_suggestions()
    }

    /// Number of cached entries.
    pub fn len(&self) -> u32 {
        entry_count_to_u32(self.entries.len())
    }

    /// Whether the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Current total size in bytes.
    pub fn current_size_bytes(&self) -> u64 {
        self.current_size_bytes
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Maximum size budget in bytes.
    pub fn max_size_bytes(&self) -> u64 {
        self.max_size_bytes
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Direct entry access (for testing / introspection).
    pub fn get_entry(&self, key: &str) -> Option<&crate::item::CacheEntry<V>> {
        self.entries.get(key)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new cache tiers must fail compilation until their statistics bucket is defined"
        )
    )]
    fn tier_distribution(&self) -> std::collections::HashMap<String, u32> {
        debug_assert!(
            self.entries.len() <= super::MAX_CACHE_ENTRIES_USIZE,
            "entries count exceeds maximum"
        );

        let mut distribution =
            std::collections::HashMap::with_capacity(super::TIER_DISTRIBUTION_BUCKETS);
        distribution.insert("hot".to_string(), 0);
        distribution.insert("warm".to_string(), 0);
        distribution.insert("cold".to_string(), 0);

        for entry in self.entries.values() {
            match entry.tier {
                crate::item::CacheTier::Hot => {
                    *distribution.entry("hot".to_string()).or_insert(0) += 1;
                }
                crate::item::CacheTier::Warm => {
                    *distribution.entry("warm".to_string()).or_insert(0) += 1;
                }
                crate::item::CacheTier::Cold => {
                    *distribution.entry("cold".to_string()).or_insert(0) += 1;
                }
            }
        }

        let total_distributed: u32 = distribution.values().sum();
        debug_assert_eq!(
            total_distributed,
            entry_count_to_u32(self.entries.len()),
            "all entries should be distributed across tiers"
        );

        distribution
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "cache statistics aggregate runtime map entries through non-const iterator APIs"
        )
    )]
    fn avg_compute_time_ms(&self) -> f64 {
        debug_assert!(
            self.entries.len() <= super::MAX_CACHE_ENTRIES_USIZE,
            "entries count exceeds maximum"
        );

        if self.entries.is_empty() {
            return 0.0;
        }
        let total: u64 = self
            .entries
            .values()
            .map(|entry| entry.computation_cost_ms)
            .sum();
        let average = total as f64 / self.entries.len() as f64;

        debug_assert!(
            average >= 0.0,
            "average compute time should be non-negative"
        );

        average
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "cache efficiency reads runtime atomics and aggregates map entries through non-const APIs"
        )
    )]
    fn memory_efficiency(&self) -> f64 {
        debug_assert!(
            self.entries.len() <= super::MAX_CACHE_ENTRIES_USIZE,
            "entries count exceeds maximum"
        );

        let total_value: f64 = self
            .entries
            .values()
            .map(|entry| entry.computation_cost_ms as f64 * entry.access_count as f64)
            .sum();

        let total_bytes = self
            .current_size_bytes
            .load(std::sync::atomic::Ordering::Relaxed) as f64;
        let efficiency = if total_bytes > 0.0 {
            total_value / total_bytes
        } else {
            0.0
        };

        debug_assert!(efficiency >= 0.0, "efficiency should be non-negative");

        efficiency
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked platform-width conversion uses the non-const TryFrom trait API"
    )
)]
fn entry_count_to_u32(count: usize) -> u32 {
    debug_assert!(
        count <= super::MAX_CACHE_ENTRIES_USIZE,
        "entry count exceeds bounded maximum"
    );
    match u32::try_from(count) {
        Ok(value) => value,
        Err(_) => super::MAX_CACHE_ENTRIES,
    }
}
