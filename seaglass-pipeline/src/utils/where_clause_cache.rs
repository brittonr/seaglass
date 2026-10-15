//! Imperative shell: WHERE clause parsing cache
//! WHERE clause parsing cache for performance optimization
//!
//! This module provides caching for expensive WHERE clause parsing and column
//! extraction to avoid re-parsing the same clauses repeatedly.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, OnceLock};

/// Key for WHERE clause cache combining clause text and transformation type
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhereClauseKey {
    pub clause: String,
    pub transformation_type: String,
}

impl Hash for WhereClauseKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.clause.hash(state);
        self.transformation_type.hash(state);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WhereClauseLookup<'a> {
    pub clause: &'a str,
    pub transformation_type: &'a str,
}

/// Result of WHERE clause parsing
#[derive(Debug, Clone)]
pub struct WhereClauseParseResult {
    pub column_dependencies: HashSet<String>,
    pub is_valid: bool,
    pub error_message: Option<String>,
}

/// Thread-safe cache for WHERE clause parsing results
pub struct WhereClauseCache {
    cache: Mutex<HashMap<WhereClauseKey, WhereClauseParseResult>>,
}

impl Default for WhereClauseCache {
    fn default() -> Self {
        Self::new()
    }
}

impl WhereClauseCache {
    /// Create a new WHERE clause cache
    pub fn new() -> Self {
        Self {
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Get or parse a WHERE clause
    pub fn get_parsed_clause<F>(
        &self,
        lookup: WhereClauseLookup<'_>,
        parser: F,
    ) -> WhereClauseParseResult
    where
        F: FnOnce(&str) -> WhereClauseParseResult,
    {
        let key = WhereClauseKey {
            clause: lookup.clause.to_string(),
            transformation_type: lookup.transformation_type.to_string(),
        };

        // Try to get from cache first
        {
            if let Ok(cache) = self.cache.lock() {
                if let Some(cached_result) = cache.get(&key) {
                    return cached_result.clone();
                }
            }
        }

        // Parse and cache the result
        let result = parser(lookup.clause);

        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(key, result.clone());
        }

        result
    }

    /// Extract column dependencies from a WHERE clause (cached)
    pub fn extract_columns<F>(&self, lookup: WhereClauseLookup<'_>, extractor: F) -> HashSet<String>
    where
        F: FnOnce(&str) -> HashSet<String>,
    {
        let result = self.get_parsed_clause(lookup, |clause_text| {
            let columns = extractor(clause_text);
            WhereClauseParseResult {
                column_dependencies: columns.clone(),
                is_valid: true,
                error_message: None,
            }
        });

        result.column_dependencies
    }

    /// Clear the cache (useful for memory management)
    pub fn clear(&self) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.clear();
        }
    }

    /// Get cache statistics
    pub fn stats(&self) -> Option<WhereClauseCacheStats> {
        if let Ok(cache) = self.cache.lock() {
            let valid_entries = cache.values().filter(|r| r.is_valid).count();
            let invalid_entries = cache.len().saturating_sub(valid_entries);

            Some(WhereClauseCacheStats {
                total_entries: cache.len(),
                valid_entries,
                invalid_entries,
            })
        } else {
            None
        }
    }
}

/// Statistics about the WHERE clause cache
#[derive(Debug, Clone)]
pub struct WhereClauseCacheStats {
    pub total_entries: usize,
    pub valid_entries: usize,
    pub invalid_entries: usize,
}

/// Global WHERE clause cache instance
static GLOBAL_WHERE_CLAUSE_CACHE: OnceLock<WhereClauseCache> = OnceLock::new();

/// Get the global WHERE clause cache instance
pub fn global_where_clause_cache() -> &'static WhereClauseCache {
    GLOBAL_WHERE_CLAUSE_CACHE.get_or_init(WhereClauseCache::new)
}

/// Convenience function to extract cached column dependencies
pub fn get_cached_column_dependencies<F>(
    lookup: WhereClauseLookup<'_>,
    extractor: F,
) -> HashSet<String>
where
    F: FnOnce(&str) -> HashSet<String>,
{
    global_where_clause_cache().extract_columns(lookup, extractor)
}

/// Convenience function for cached WHERE clause parsing
pub fn get_cached_where_clause_result<F>(
    lookup: WhereClauseLookup<'_>,
    parser: F,
) -> WhereClauseParseResult
where
    F: FnOnce(&str) -> WhereClauseParseResult,
{
    global_where_clause_cache().get_parsed_clause(lookup, parser)
}
