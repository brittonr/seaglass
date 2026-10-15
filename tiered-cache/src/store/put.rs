impl<V: Clone> super::TieredCache<V> {
    /// Insert or update a cache entry.
    pub fn put(
        &mut self,
        key: String,
        value: V,
        options: super::PutOptions,
        now: web_time::Instant,
    ) -> Result<(), String> {
        debug_assert!(
            self.entries.len() <= super::MAX_CACHE_ENTRIES_USIZE,
            "entries count exceeds maximum"
        );
        debug_assert!(
            self.current_size_bytes() <= self.max_size_bytes(),
            "current size exceeds max before put"
        );

        self.adapt_cache_size();

        if !self.entries.contains_key(&key) && self.entries.len() >= super::MAX_CACHE_ENTRIES_USIZE
        {
            self.evict_oldest_entry()?;
        }

        self.evict_if_needed(options.size_bytes, now)?;

        if let Some(old) = self.entries.remove(&key) {
            self.current_size_bytes
                .fetch_sub(old.size_bytes, std::sync::atomic::Ordering::Relaxed);
        }

        let entry = crate::item::CacheEntry::new(crate::item::CacheEntryRequest {
            data: value,
            size_bytes: options.size_bytes,
            computation_cost_ms: options.computation_cost_ms,
            priority: options.priority,
            now,
        });
        self.entries.insert(key, entry);
        self.current_size_bytes
            .fetch_add(options.size_bytes, std::sync::atomic::Ordering::Relaxed);

        debug_assert!(
            self.entries.len() <= super::MAX_CACHE_ENTRIES_USIZE,
            "entry count still within bounds"
        );
        debug_assert!(
            self.current_size_bytes() <= self.max_size_bytes()
                || options.size_bytes > self.max_size_bytes(),
            "size within budget unless single entry exceeds budget"
        );

        Ok(())
    }

    /// Remove all entries.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.current_size_bytes
            .store(0, std::sync::atomic::Ordering::Relaxed);
    }
}
