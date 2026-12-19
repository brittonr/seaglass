//! In-memory DataFrame cache to reduce cloning during transformations
//!
//! This module provides a lightweight cache for DataFrames that are
//! frequently accessed during pipeline execution.

use seaglass_dataframe_model::shared_df::SharedDataFrame;
use std::collections::HashMap;
use std::time::Duration;
use web_time::Instant;

/// Cache entry with timestamp for TTL management
struct CacheEntry {
    data: SharedDataFrame,
    timestamp: Instant,
}

/// In-memory cache for DataFrames to reduce cloning
pub struct DataFrameCache {
    cache: HashMap<String, CacheEntry>,
    ttl: Duration,
    max_entries: usize,
}

impl DataFrameCache {
    /// Create a new cache with TTL and max entries
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "cache entry capacity is sized for in-memory HashMap usage"
        )
    )]
    pub fn new(ttl_seconds: u64, max_entries: usize) -> Self {
        Self {
            cache: HashMap::new(),
            ttl: Duration::from_secs(ttl_seconds),
            max_entries,
        }
    }

    /// Get a DataFrame from cache if it exists and is not expired
    pub fn get(&self, key: &str, now: Instant) -> Option<SharedDataFrame> {
        self.cache.get(key).and_then(|entry| {
            if now.duration_since(entry.timestamp) < self.ttl {
                Some(entry.data.clone())
            } else {
                None
            }
        })
    }

    /// Get from cache or insert with the provided closure
    pub fn get_or_insert<F>(&mut self, key: &str, now: Instant, f: F) -> SharedDataFrame
    where
        F: FnOnce() -> SharedDataFrame,
    {
        // Check if we have a valid cached entry
        if let Some(entry) = self.cache.get(key) {
            if now.duration_since(entry.timestamp) < self.ttl {
                return entry.data.clone();
            }
        }

        // Not in cache or expired, compute and cache
        let data = f();
        self.put(key.to_string(), data.clone(), now);
        data
    }

    /// Put a DataFrame in the cache
    pub fn put(&mut self, key: String, data: SharedDataFrame, now: Instant) {
        // Evict oldest entry if at capacity
        if self.cache.len() >= self.max_entries && !self.cache.contains_key(&key) {
            if let Some(oldest_key) = self.find_oldest_key() {
                self.cache.remove(&oldest_key);
            }
        }

        self.cache.insert(
            key,
            CacheEntry {
                data,
                timestamp: now,
            },
        );
    }

    /// Clear expired entries
    pub fn cleanup(&mut self, now: Instant) {
        self.cache
            .retain(|_, entry| now.duration_since(entry.timestamp) < self.ttl);
    }

    /// Find the oldest cache entry key
    fn find_oldest_key(&self) -> Option<String> {
        self.cache
            .iter()
            .min_by_key(|(_, entry)| entry.timestamp)
            .map(|(key, _)| key.clone())
    }

    /// Get cache statistics
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "cache statistics report in-memory entry counts"
        )
    )]
    pub fn stats(&self, now: Instant) -> (usize, usize) {
        let active = self
            .cache
            .values()
            .filter(|entry| now.duration_since(entry.timestamp) < self.ttl)
            .count();
        (active, self.cache.len())
    }
}

// Thread-local cache for single-threaded environments (WASM)
#[cfg(target_arch = "wasm32")]
thread_local! {
    static DATAFRAME_CACHE: std::cell::RefCell<DataFrameCache> =
        std::cell::RefCell::new(DataFrameCache::new(60, 100));
}

/// Global cache for multi-threaded environments
#[cfg(not(target_arch = "wasm32"))]
static DATAFRAME_CACHE: std::sync::OnceLock<std::sync::Mutex<DataFrameCache>> =
    std::sync::OnceLock::new();

#[cfg(not(target_arch = "wasm32"))]
fn get_cache() -> &'static std::sync::Mutex<DataFrameCache> {
    DATAFRAME_CACHE.get_or_init(|| std::sync::Mutex::new(DataFrameCache::new(60, 100)))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(tigerstyle::ambient_clock, reason = "dataframe cache timing read")
)]
fn cache_now() -> Instant {
    Instant::now()
}

/// Get a DataFrame from the global cache
pub fn get_cached_dataframe(key: &str) -> Option<SharedDataFrame> {
    let now = cache_now();
    #[cfg(target_arch = "wasm32")]
    {
        DATAFRAME_CACHE.with(|cache| cache.borrow().get(key, now))
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        match get_cache().lock() {
            Ok(cache) => cache.get(key, now),
            // Cache is non-critical: silently recover from mutex poisoning
            Err(poisoned) => poisoned.into_inner().get(key, now),
        }
    }
}

/// Put a DataFrame in the global cache
pub fn cache_dataframe(key: String, data: SharedDataFrame) {
    let now = cache_now();
    #[cfg(target_arch = "wasm32")]
    {
        DATAFRAME_CACHE.with(|cache| cache.borrow_mut().put(key, data, now));
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        match get_cache().lock() {
            Ok(mut cache) => cache.put(key, data, now),
            // Cache is non-critical: silently recover from mutex poisoning
            Err(poisoned) => poisoned.into_inner().put(key, data, now),
        }
    }
}

/// Get from cache or compute and insert
pub fn get_or_insert_cached<F>(key: &str, f: F) -> Option<SharedDataFrame>
where
    F: FnOnce() -> Option<SharedDataFrame>,
{
    debug_assert_ne!(key.trim().len(), 0, "cache key must not be empty");
    debug_assert!(
        !key.as_bytes().contains(&b'\0'),
        "cache key must not contain NUL bytes"
    );

    let now = cache_now();
    #[cfg(target_arch = "wasm32")]
    {
        DATAFRAME_CACHE.with(|cache| {
            let mut cache_ref = cache.borrow_mut();

            // Check if already cached
            if let Some(df) = cache_ref.get(key, now) {
                return Some(df);
            }

            // Compute and cache if successful
            if let Some(df) = f() {
                cache_ref.put(key.to_string(), df.clone(), now);
                Some(df)
            } else {
                None
            }
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut cache = match get_cache().lock() {
            Ok(cache) => cache,
            // Cache is non-critical: silently recover from mutex poisoning
            Err(poisoned) => poisoned.into_inner(),
        };

        // Check if already cached
        if let Some(df) = cache.get(key, now) {
            return Some(df);
        }

        // Compute and cache if successful
        if let Some(df) = f() {
            cache.put(key.to_string(), df.clone(), now);
            Some(df)
        } else {
            None
        }
    }
}
