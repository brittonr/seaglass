impl<V: Clone> super::TieredCache<V> {
    pub(super) fn evict_if_needed(
        &mut self,
        needed_bytes: u64,
        now: web_time::Instant,
    ) -> Result<(), String> {
        debug_assert!(needed_bytes > 0, "needed_bytes must be greater than zero");
        debug_assert!(
            self.max_size_bytes() >= super::MIN_CACHE_SIZE,
            "max_size_bytes below minimum"
        );

        let max_size_bytes = self
            .max_size_bytes
            .load(std::sync::atomic::Ordering::Relaxed);
        let current_size_bytes = self
            .current_size_bytes
            .load(std::sync::atomic::Ordering::Relaxed);
        let initial_entries = self.entries.len();

        if current_size_bytes.saturating_add(needed_bytes) <= max_size_bytes {
            return Ok(());
        }

        let mut candidates: Vec<(String, f64, u64)> = self
            .entries
            .iter()
            .filter(|(_, entry)| {
                now.duration_since(entry.created_at).as_secs()
                    >= self.eviction_policy.min_age_seconds
            })
            .map(|(key, entry)| {
                (
                    key.clone(),
                    crate::rank::calculate_eviction_score(&self.eviction_policy, entry, now),
                    entry.size_bytes,
                )
            })
            .collect();

        candidates.sort_by(|a, b| a.1.total_cmp(&b.1));

        let mut freed: u64 = 0;
        let eviction_target_bytes =
            needed_bytes.saturating_add(max_size_bytes / super::EVICTION_HEADROOM_DIVISOR);

        for (key, _score, size) in candidates {
            if freed >= eviction_target_bytes {
                break;
            }
            if self.entries.remove(&key).is_some() {
                freed = freed.saturating_add(size);
                self.current_size_bytes
                    .fetch_sub(size, std::sync::atomic::Ordering::Relaxed);
                self.stats.record_eviction();
            }
        }

        debug_assert!(
            self.entries.len() <= initial_entries,
            "entry count should not increase during eviction"
        );
        debug_assert!(
            freed == 0 || self.current_size_bytes() < current_size_bytes,
            "size should decrease if entries were freed"
        );

        if freed < needed_bytes {
            Err(format!(
                "Could not free enough space. Needed: {needed_bytes}, Freed: {freed}"
            ))
        } else {
            Ok(())
        }
    }

    pub(super) fn evict_oldest_entry(&mut self) -> Result<(), String> {
        debug_assert!(
            self.entries.len() <= super::MAX_CACHE_ENTRIES_USIZE,
            "entries count exceeds maximum"
        );

        let initial_count = self.entries.len();
        let initial_size_bytes = self.current_size_bytes();

        let oldest_key = self
            .entries
            .iter()
            .min_by_key(|(_, entry)| entry.last_access)
            .map(|(key, _)| key.clone());

        if let Some(key) = oldest_key {
            if let Some(entry) = self.entries.remove(&key) {
                self.current_size_bytes
                    .fetch_sub(entry.size_bytes, std::sync::atomic::Ordering::Relaxed);
                self.stats.record_eviction();

                debug_assert!(
                    self.entries.len() < initial_count,
                    "entry count should decrease"
                );
                debug_assert!(
                    self.current_size_bytes() < initial_size_bytes,
                    "size should decrease"
                );

                Ok(())
            } else {
                Err("Failed to remove oldest entry".to_string())
            }
        } else {
            debug_assert!(
                self.entries.is_empty(),
                "if no oldest key found, cache should be empty"
            );
            Ok(())
        }
    }

    pub(super) fn adapt_cache_size(&mut self) {
        debug_assert!(
            self.max_size_bytes() >= super::MIN_CACHE_SIZE,
            "max size below minimum cache size"
        );

        let pressure = self.pressure_fn.as_ref().and_then(|f| f());
        let Some(pressure) = pressure else { return };

        let current_max = self
            .max_size_bytes
            .load(std::sync::atomic::Ordering::Relaxed);

        let facts = crate::policy::AdaptiveSizeFacts {
            current_max_bytes: current_max,
            min_cache_size_bytes: super::MIN_CACHE_SIZE,
            growth_divisor: super::GROWTH_DIVISOR,
            shrink_divisor: super::SHRINK_DIVISOR,
            critical_shrink_divisor: super::CRITICAL_SHRINK_DIVISOR,
            pressure,
        };
        let new_max = match crate::policy::adapt_cache_size_limit(facts) {
            Ok(new_max) => new_max,
            Err(error) => {
                debug_assert!(false, "invalid adaptive cache sizing facts: {error:?}");
                return;
            }
        };

        self.max_size_bytes
            .store(new_max, std::sync::atomic::Ordering::Relaxed);

        debug_assert!(
            self.max_size_bytes() >= super::MIN_CACHE_SIZE,
            "new max size still above minimum"
        );
        debug_assert!(
            new_max >= super::MIN_CACHE_SIZE,
            "calculated new_max respects minimum"
        );
    }
}
