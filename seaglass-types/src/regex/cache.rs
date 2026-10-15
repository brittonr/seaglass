//! Explicitly owned, thread-safe regex compilation cache.
//!
//! Regex compilation is deterministic. Callers choose whether to own and share
//! a cache. This module does not provide process-global cache state.

use regex::Regex;
use std::collections::HashMap;
use std::sync::Mutex;
use thiserror::Error;

use crate::regex_utils::compile_user_regex;

/// Maximum supported cache capacity.
pub const MAX_REGEX_CACHE_CAPACITY: usize = 256;
/// Default cache capacity for callers that select the reviewed limit.
pub const DEFAULT_REGEX_CACHE_CAPACITY: usize = MAX_REGEX_CACHE_CAPACITY;
/// Initial allocation bound for cache storage.
const INITIAL_CACHE_ALLOCATION: usize = 32;

/// Errors that can occur during regex cache operations.
#[derive(Error, Debug)]
pub enum RegexCacheError {
    #[error("Invalid regex pattern: {pattern}")]
    InvalidPattern {
        pattern: String,
        source: regex::Error,
    },

    #[error("Regex cache capacity {requested} is outside the supported range 1..={maximum}")]
    InvalidCapacity { requested: usize, maximum: usize },

    #[error("Regex cache capacity {capacity} is full")]
    CapacityExceeded { capacity: usize },

    #[error("Cache lock poisoned")]
    LockPoisoned,
}

/// Thread-safe cache for compiled regex patterns.
pub struct RegexCache {
    cache: Mutex<HashMap<String, Result<Regex, String>>>,
    capacity: usize,
}

impl Default for RegexCache {
    fn default() -> Self {
        Self::new()
    }
}

impl RegexCache {
    /// Create a cache with the reviewed default capacity.
    pub fn new() -> Self {
        Self {
            cache: Mutex::new(HashMap::with_capacity(INITIAL_CACHE_ALLOCATION)),
            capacity: DEFAULT_REGEX_CACHE_CAPACITY,
        }
    }

    /// Create a cache with an explicit bounded capacity.
    pub fn with_capacity(capacity: usize) -> Result<Self, RegexCacheError> {
        if capacity == 0 || capacity > MAX_REGEX_CACHE_CAPACITY {
            return Err(RegexCacheError::InvalidCapacity {
                requested: capacity,
                maximum: MAX_REGEX_CACHE_CAPACITY,
            });
        }

        Ok(Self {
            cache: Mutex::new(HashMap::with_capacity(
                capacity.min(INITIAL_CACHE_ALLOCATION),
            )),
            capacity,
        })
    }

    /// Return the declared cache capacity.
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// Get or compile a regex pattern with the shared security limits.
    ///
    /// New entries fail closed when the declared capacity is full. The cache
    /// does not select victims from unstable hash iteration order.
    pub fn get_regex(&self, pattern: &str) -> Result<Regex, RegexCacheError> {
        {
            let cache = self
                .cache
                .lock()
                .map_err(|_| RegexCacheError::LockPoisoned)?;
            if let Some(cached_result) = cache.get(pattern) {
                return cached_result_to_regex(pattern, cached_result);
            }
            if cache.len() >= self.capacity {
                return Err(RegexCacheError::CapacityExceeded {
                    capacity: self.capacity,
                });
            }
        }

        let compile_result = compile_regex_result(pattern);
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| RegexCacheError::LockPoisoned)?;

        if let Some(cached_result) = cache.get(pattern) {
            return cached_result_to_regex(pattern, cached_result);
        }
        if cache.len() >= self.capacity {
            return Err(RegexCacheError::CapacityExceeded {
                capacity: self.capacity,
            });
        }

        cache.insert(pattern.to_string(), compile_result.clone());
        cached_result_to_regex(pattern, &compile_result)
    }

    /// Validate a pattern without reading or modifying cache state.
    pub fn validate_pattern(&self, pattern: &str) -> Result<(), RegexCacheError> {
        validate_regex_pattern(pattern)
    }

    /// Clear this cache instance.
    pub fn clear(&self) -> Result<(), RegexCacheError> {
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| RegexCacheError::LockPoisoned)?;
        cache.clear();
        Ok(())
    }

    /// Return statistics for this cache instance.
    pub fn stats(&self) -> Result<CacheStats, RegexCacheError> {
        let cache = self
            .cache
            .lock()
            .map_err(|_| RegexCacheError::LockPoisoned)?;
        let total_entries = cache.len();
        let successful_entries = cache.values().filter(|result| result.is_ok()).count();
        let failed_entries = total_entries.saturating_sub(successful_entries);

        Ok(CacheStats {
            total_entries,
            successful_entries,
            failed_entries,
        })
    }
}

/// Statistics for one explicit regex cache instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    pub total_entries: usize,
    pub successful_entries: usize,
    pub failed_entries: usize,
}

/// Compile one regex pattern without cache state.
pub fn compile_regex_pattern(pattern: &str) -> Result<Regex, RegexCacheError> {
    cached_result_to_regex(pattern, &compile_regex_result(pattern))
}

/// Validate one regex pattern without cache state.
pub fn validate_regex_pattern(pattern: &str) -> Result<(), RegexCacheError> {
    compile_regex_pattern(pattern).map(|_| ())
}

fn compile_regex_result(pattern: &str) -> Result<Regex, String> {
    compile_user_regex(pattern).map_err(|error| error.to_string())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Seaglass regex cache owner clones Regex values and owned diagnostics through non-const library APIs"
    )
)]
fn cached_result_to_regex(
    pattern: &str,
    cached_result: &Result<Regex, String>,
) -> Result<Regex, RegexCacheError> {
    match cached_result {
        Ok(regex) => Ok(regex.clone()),
        Err(error) => Err(RegexCacheError::InvalidPattern {
            pattern: pattern.to_string(),
            source: regex::Error::Syntax(error.clone()),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_CACHE_CAPACITY: usize = 2;
    const VALID_PATTERN_ALPHA: &str = "^[a-z]+$";
    const VALID_PATTERN_DIGITS: &str = "^[0-9]+$";
    const VALID_PATTERN_SPACE: &str = "^ +$";
    const INVALID_PATTERN: &str = "[";
    const ALPHA_SAMPLE: &str = "alpha";
    const DIGIT_SAMPLE: &str = "123";

    #[test]
    fn pure_compilation_accepts_valid_patterns_deterministically() {
        let first = compile_regex_pattern(VALID_PATTERN_ALPHA)
            .expect("the valid pattern must compile on the first call");
        let second = compile_regex_pattern(VALID_PATTERN_ALPHA)
            .expect("the valid pattern must compile on the second call");

        assert!(first.is_match(ALPHA_SAMPLE));
        assert!(second.is_match(ALPHA_SAMPLE));
        assert_eq!(first.as_str(), second.as_str());
    }

    #[test]
    fn pure_compilation_rejects_invalid_patterns() {
        let error = compile_regex_pattern(INVALID_PATTERN)
            .expect_err("the invalid pattern must fail without cache state");

        assert!(matches!(error, RegexCacheError::InvalidPattern { .. }));
    }

    #[test]
    fn explicit_cache_reuses_successful_and_failed_results() {
        let cache = RegexCache::with_capacity(TEST_CACHE_CAPACITY)
            .expect("the test capacity must be valid");

        cache
            .get_regex(VALID_PATTERN_DIGITS)
            .expect("the valid pattern must compile");
        cache
            .get_regex(VALID_PATTERN_DIGITS)
            .expect("the cached valid pattern must remain available");
        assert!(matches!(
            cache.get_regex(INVALID_PATTERN),
            Err(RegexCacheError::InvalidPattern { .. })
        ));
        assert!(matches!(
            cache.get_regex(INVALID_PATTERN),
            Err(RegexCacheError::InvalidPattern { .. })
        ));

        let stats = cache.stats().expect("cache statistics must be available");
        assert_eq!(stats.total_entries, TEST_CACHE_CAPACITY);
        assert_eq!(stats.successful_entries, 1);
        assert_eq!(stats.failed_entries, 1);
    }

    #[test]
    fn full_cache_rejects_new_entries_without_unstable_eviction() {
        let cache = RegexCache::with_capacity(TEST_CACHE_CAPACITY)
            .expect("the test capacity must be valid");
        cache
            .get_regex(VALID_PATTERN_ALPHA)
            .expect("the first pattern must compile");
        cache
            .get_regex(VALID_PATTERN_DIGITS)
            .expect("the second pattern must compile");

        let error = cache
            .get_regex(VALID_PATTERN_SPACE)
            .expect_err("a new entry must fail when the cache is full");

        assert!(matches!(
            error,
            RegexCacheError::CapacityExceeded {
                capacity: TEST_CACHE_CAPACITY
            }
        ));
        assert!(cache
            .get_regex(VALID_PATTERN_ALPHA)
            .expect("the first cached pattern must remain present")
            .is_match(ALPHA_SAMPLE));
        assert!(cache
            .get_regex(VALID_PATTERN_DIGITS)
            .expect("the second cached pattern must remain present")
            .is_match(DIGIT_SAMPLE));
    }

    #[test]
    fn cache_instances_do_not_share_entries_or_clear_operations() {
        let first = RegexCache::with_capacity(TEST_CACHE_CAPACITY)
            .expect("the first test cache must be valid");
        let second = RegexCache::with_capacity(TEST_CACHE_CAPACITY)
            .expect("the second test cache must be valid");

        first
            .get_regex(VALID_PATTERN_ALPHA)
            .expect("the first cache must admit the pattern");
        assert_eq!(
            first
                .stats()
                .expect("first statistics must exist")
                .total_entries,
            1
        );
        assert_eq!(
            second
                .stats()
                .expect("second statistics must exist")
                .total_entries,
            0
        );

        first.clear().expect("the first cache must clear");
        assert_eq!(
            second
                .stats()
                .expect("second statistics must still exist")
                .total_entries,
            0
        );
    }

    #[test]
    fn invalid_capacities_fail_closed() {
        assert!(matches!(
            RegexCache::with_capacity(0),
            Err(RegexCacheError::InvalidCapacity { .. })
        ));
        assert!(matches!(
            RegexCache::with_capacity(MAX_REGEX_CACHE_CAPACITY.saturating_add(1)),
            Err(RegexCacheError::InvalidCapacity { .. })
        ));
    }

    #[test]
    fn poisoned_lock_returns_a_structured_error() {
        let cache = RegexCache::with_capacity(TEST_CACHE_CAPACITY)
            .expect("the test capacity must be valid");
        let panic_result = std::panic::catch_unwind(|| {
            let _guard = cache
                .cache
                .lock()
                .expect("the cache lock must be available before poisoning");
            panic!("poison the cache lock for this negative test");
        });

        assert!(panic_result.is_err());
        assert!(matches!(cache.stats(), Err(RegexCacheError::LockPoisoned)));
    }
}
