impl<V: Clone> super::TieredCache<V> {
    /// Get a value, updating access statistics and tier.
    ///
    /// `previous_key` can be provided to record access transitions for the
    /// predictor.
    pub fn get(
        &mut self,
        key: &str,
        previous_key: Option<&str>,
        now: web_time::Instant,
    ) -> Option<V> {
        debug_assert!(
            self.entries.len() <= super::MAX_CACHE_ENTRIES_USIZE,
            "entries count exceeds maximum"
        );

        self.access_predictor.record_access(previous_key, key);

        if let Some(entry) = self.entries.get_mut(key) {
            entry.record_access(now);
            entry.tier = self.tier_thresholds.determine_tier(entry, now);
            self.stats.record_hit(entry.computation_cost_ms);
            return Some(entry.get_data());
        }

        self.stats.record_miss();
        None
    }

    /// Predict next likely keys given the current key.
    pub fn predict_next(&self, current: &str) -> Vec<(String, f64)> {
        self.access_predictor.predict_next(current)
    }
}
