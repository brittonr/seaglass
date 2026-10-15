//! Backend-neutral cache facts for pipeline cache decisions.
//!
//! This module is the functional core for selected pipeline cache key, lookup,
//! write metadata, provenance, and statistics decisions. Native and WASM
//! adapters own storage effects and dataframe serialization.

use seaglass_content_identity::RUNTIME_CACHE_KEY_VERSION as FULL_WIDTH_CACHE_KEY_VERSION;

use crate::artifact_provenance::TypedArtifactProvenance;

const FALLBACK_CACHE_KEY_SEGMENT: &str = "node";
const CACHE_KEY_SEPARATOR: char = '_';
const RELATIVE_PARENT_SEGMENT: &str = "..";
const RELATIVE_CURRENT_SEGMENT: char = '.';

/// Hash facts that identify a cache entry for one node behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheKeyParts<'a> {
    /// Caller-owned node identifier before filename/storage sanitization.
    pub node_id: &'a str,
    /// Hash of the resolved primary input.
    pub input_hash: u64,
    /// Hash of the node behavior or config.
    pub config_hash: u64,
}

/// Full-width digest facts for the v2 cache-key format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullWidthCacheKeyParts<'a> {
    /// Caller-owned node identifier before filename/storage sanitization.
    pub node_id: &'a str,
    /// Full-width digest hex for the resolved primary input.
    pub input_digest_hex: &'a str,
    /// Full-width digest hex for the node behavior or config.
    pub config_digest_hex: &'a str,
}

/// Backend-neutral cache key after node ID sanitization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheKey {
    value: String,
}

impl CacheKey {
    /// Borrow the canonical cache key value.
    pub fn as_str(&self) -> &str {
        self.value.as_str()
    }

    /// Consume the cache key into the owned canonical value.
    pub fn into_string(self) -> String {
        self.value
    }
}

/// Diagnostic issue for cache key facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheKeyIssue {
    /// The caller did not supply a node ID before sanitization.
    MissingNodeId,
}

impl CacheKeyIssue {
    /// Stable diagnostic text for evidence and negative checks.
    pub fn diagnostic(&self) -> &'static str {
        match self {
            Self::MissingNodeId => "missing node id",
        }
    }
}

/// Expiration facts used to decide whether metadata is fresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheExpiryFacts {
    /// Evaluation time in seconds since the Unix epoch.
    pub now_secs: u64,
    /// Maximum entry age in seconds.
    pub expiration_secs: u64,
}

/// Metadata facts stored for one cache entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheEntryFacts {
    /// Hash of the input data.
    pub input_hash: u64,
    /// Hash of the node configuration or content-addressed node behavior.
    pub config_hash: u64,
    /// Output data hash.
    pub output_hash: u64,
    /// Timestamp when cached, in seconds since the Unix epoch.
    pub timestamp_secs: u64,
    /// Serialized payload size in bytes.
    pub size_bytes: u64,
    /// Optional typed provenance for cache replay and operator diagnostics.
    pub provenance: Option<TypedArtifactProvenance>,
}

/// Read-only metadata facts used by lookup and stats decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredCacheEntryFacts<'a> {
    /// Canonical cache key associated with the metadata entry.
    pub key: &'a str,
    /// Timestamp when cached, in seconds since the Unix epoch.
    pub timestamp_secs: u64,
    /// Serialized payload size in bytes.
    pub size_bytes: u64,
}

/// Cache hit/miss decision without backend effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CacheLookupDecision {
    /// Metadata says the requested cache key is present and fresh.
    Hit(CacheKey),
    /// Metadata is missing, stale, or mismatched.
    Miss(CacheMissFacts),
}

/// Cache miss facts suitable for structured diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheMissFacts {
    /// Requested cache key.
    pub key: CacheKey,
    /// Why the entry could not be reused.
    pub reason: CacheMissReason,
}

/// Backend-neutral reasons a cache lookup did not hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheMissReason {
    /// No metadata entry exists for the requested key.
    MetadataMissing,
    /// Metadata exists but is older than the expiration window.
    EntryExpired,
    /// Metadata key does not match the requested key, usually stale hash facts.
    KeyMismatch,
}

impl CacheMissReason {
    /// Stable diagnostic text for evidence and negative checks.
    pub fn diagnostic(&self) -> &'static str {
        match self {
            Self::MetadataMissing => "cache metadata missing",
            Self::EntryExpired => "cache entry expired",
            Self::KeyMismatch => "cache key mismatch or stale hash",
        }
    }
}

/// Hit/miss counters observed by a backend adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheCounterFacts {
    /// Successful cache lookups.
    pub cache_hits: usize,
    /// Failed cache lookups.
    pub cache_misses: usize,
}

/// Backend-neutral cache statistics facts before display unit conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheStatsFacts {
    /// Number of metadata entries.
    pub entry_count: usize,
    /// Total serialized payload bytes.
    pub total_size_bytes: u64,
    /// Number of entries expired at the supplied evaluation time.
    pub expired_count: usize,
    /// Successful cache lookups.
    pub cache_hits: usize,
    /// Failed cache lookups.
    pub cache_misses: usize,
}

/// Cache write facts after a backend adapter has serialized a payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheWriteFacts {
    /// Canonical cache key for the write.
    pub key: CacheKey,
    /// Metadata facts to persist beside the backend payload.
    pub entry: CacheEntryFacts,
}

/// Input facts for constructing a cache write metadata record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheWriteRequest<'a> {
    /// Caller-owned node identifier before filename/storage sanitization.
    pub node_id: &'a str,
    /// Hash of the resolved primary input.
    pub input_hash: u64,
    /// Hash of the node behavior or config.
    pub config_hash: u64,
    /// Output data hash.
    pub output_hash: u64,
    /// Timestamp when cached, in seconds since the Unix epoch.
    pub timestamp_secs: u64,
    /// Serialized payload size in bytes.
    pub size_bytes: u64,
    /// Optional typed provenance for cache replay and operator diagnostics.
    pub provenance: Option<TypedArtifactProvenance>,
}

/// Build the canonical legacy cache key for a node/hash tuple.
pub fn cache_key_from_parts(parts: CacheKeyParts<'_>) -> CacheKey {
    let node_segment = sanitize_cache_key_segment(parts.node_id);
    CacheKey {
        value: format!(
            "{node_segment}{CACHE_KEY_SEPARATOR}{input_hash}{CACHE_KEY_SEPARATOR}{config_hash}",
            input_hash = parts.input_hash,
            config_hash = parts.config_hash
        ),
    }
}

/// Build the v2 cache key for a node/full-width-digest tuple.
pub fn cache_key_from_full_width_parts(parts: FullWidthCacheKeyParts<'_>) -> CacheKey {
    let node_segment = sanitize_cache_key_segment(parts.node_id);
    CacheKey {
        value: format!(
            "{FULL_WIDTH_CACHE_KEY_VERSION}{CACHE_KEY_SEPARATOR}{node_segment}{CACHE_KEY_SEPARATOR}{input_digest}{CACHE_KEY_SEPARATOR}{config_digest}",
            input_digest = parts.input_digest_hex,
            config_digest = parts.config_digest_hex
        ),
    }
}

/// Return a key issue when the caller supplied invalid key facts.
pub fn cache_key_issue(parts: CacheKeyParts<'_>) -> Option<CacheKeyIssue> {
    if parts.node_id.trim().is_empty() {
        return Some(CacheKeyIssue::MissingNodeId);
    }

    None
}

/// Convert user-controlled node IDs to one storage-safe key segment.
pub fn sanitize_cache_key_segment(segment: &str) -> String {
    let mut safe = String::with_capacity(segment.len().max(FALLBACK_CACHE_KEY_SEGMENT.len()));
    for character in segment.chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
            safe.push(character);
        } else {
            safe.push(CACHE_KEY_SEPARATOR);
        }
    }

    let trimmed = safe.trim_matches(RELATIVE_CURRENT_SEGMENT);
    if trimmed.is_empty() || trimmed == RELATIVE_PARENT_SEGMENT {
        FALLBACK_CACHE_KEY_SEGMENT.to_string()
    } else {
        trimmed.to_string()
    }
}

/// Decide whether a cache entry has expired.
pub fn cache_entry_expired(timestamp_secs: u64, expiry: CacheExpiryFacts) -> bool {
    expiry.now_secs.saturating_sub(timestamp_secs) > expiry.expiration_secs
}

/// Decide whether metadata can satisfy a requested cache key.
pub fn lookup_cache_entry_fact(
    requested_key: &CacheKey,
    stored_entry: Option<StoredCacheEntryFacts<'_>>,
    expiry: CacheExpiryFacts,
) -> CacheLookupDecision {
    let Some(entry) = stored_entry else {
        return cache_miss(requested_key, CacheMissReason::MetadataMissing);
    };

    if entry.key != requested_key.as_str() {
        return cache_miss(requested_key, CacheMissReason::KeyMismatch);
    }

    if cache_entry_expired(entry.timestamp_secs, expiry) {
        return cache_miss(requested_key, CacheMissReason::EntryExpired);
    }

    CacheLookupDecision::Hit(requested_key.clone())
}

/// Build metadata facts for a successful cache write.
pub fn cache_write_facts(request: CacheWriteRequest<'_>) -> CacheWriteFacts {
    let key = cache_key_from_parts(CacheKeyParts {
        node_id: request.node_id,
        input_hash: request.input_hash,
        config_hash: request.config_hash,
    });
    let entry = CacheEntryFacts {
        input_hash: request.input_hash,
        config_hash: request.config_hash,
        output_hash: request.output_hash,
        timestamp_secs: request.timestamp_secs,
        size_bytes: request.size_bytes,
        provenance: request.provenance,
    };

    CacheWriteFacts { key, entry }
}

/// Compute backend-neutral cache stats from metadata entry facts.
pub fn compute_cache_stats_facts<'a>(
    entries: impl IntoIterator<Item = StoredCacheEntryFacts<'a>>,
    expiry: CacheExpiryFacts,
    counters: CacheCounterFacts,
) -> CacheStatsFacts {
    let mut entry_count = 0_usize;
    let mut total_size_bytes = 0_u64;
    let mut expired_count = 0_usize;

    for entry in entries {
        entry_count = entry_count.saturating_add(1);
        total_size_bytes = total_size_bytes.saturating_add(entry.size_bytes);
        if cache_entry_expired(entry.timestamp_secs, expiry) {
            expired_count = expired_count.saturating_add(1);
        }
    }

    CacheStatsFacts {
        entry_count,
        total_size_bytes,
        expired_count,
        cache_hits: counters.cache_hits,
        cache_misses: counters.cache_misses,
    }
}

fn cache_miss(requested_key: &CacheKey, reason: CacheMissReason) -> CacheLookupDecision {
    CacheLookupDecision::Miss(CacheMissFacts {
        key: requested_key.clone(),
        reason,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        cache_entry_expired, cache_key_from_full_width_parts, cache_key_from_parts,
        cache_key_issue, cache_write_facts, compute_cache_stats_facts, lookup_cache_entry_fact,
        CacheCounterFacts, CacheExpiryFacts, CacheKeyIssue, CacheKeyParts, CacheLookupDecision,
        CacheMissReason, CacheWriteRequest, FullWidthCacheKeyParts, StoredCacheEntryFacts,
    };

    const PATH_LIKE_NODE_ID: &str = "../nested/../../outside";
    const EMPTY_NODE_ID: &str = "";
    const NODE_ID: &str = "node-a";
    const OTHER_NODE_ID: &str = "node-b";
    const INPUT_HASH: u64 = 10;
    const STALE_INPUT_HASH: u64 = 11;
    const CONFIG_HASH: u64 = 20;
    const OUTPUT_HASH: u64 = 30;
    const WRITE_TIMESTAMP_SECS: u64 = 100;
    const FRESH_NOW_SECS: u64 = 104;
    const STALE_NOW_SECS: u64 = 120;
    const RECENT_STATS_TIMESTAMP_SECS: u64 = 118;
    const EXPIRATION_SECS: u64 = 5;
    const SIZE_BYTES: u64 = 512;
    const SECOND_SIZE_BYTES: u64 = 256;
    const CACHE_HITS: usize = 2;
    const CACHE_MISSES: usize = 3;
    const EXPECTED_TOTAL_SIZE_BYTES: u64 = SIZE_BYTES + SECOND_SIZE_BYTES;
    const EXPECTED_KEY: &str = "node-a_10_20";
    const EXPECTED_EMPTY_NODE_KEY: &str = "node_10_20";
    const EXPECTED_PATH_SANITIZED_KEY: &str = "_nested_.._.._outside_10_20";
    const FULL_WIDTH_INPUT_DIGEST: &str =
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const FULL_WIDTH_CONFIG_DIGEST: &str =
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const EXPECTED_FULL_WIDTH_KEY: &str = "v3_node-a_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    #[test]
    fn cache_key_sanitizes_path_like_node_ids_as_key_fact() {
        let key = cache_key_from_parts(CacheKeyParts {
            node_id: PATH_LIKE_NODE_ID,
            input_hash: INPUT_HASH,
            config_hash: CONFIG_HASH,
        });

        assert_eq!(key.as_str(), EXPECTED_PATH_SANITIZED_KEY);
    }

    #[test]
    fn full_width_cache_key_uses_version_and_cannot_alias_legacy_key() {
        let legacy = cache_key_from_parts(CacheKeyParts {
            node_id: NODE_ID,
            input_hash: INPUT_HASH,
            config_hash: CONFIG_HASH,
        });
        let full_width = cache_key_from_full_width_parts(FullWidthCacheKeyParts {
            node_id: NODE_ID,
            input_digest_hex: FULL_WIDTH_INPUT_DIGEST,
            config_digest_hex: FULL_WIDTH_CONFIG_DIGEST,
        });

        assert_eq!(full_width.as_str(), EXPECTED_FULL_WIDTH_KEY);
        assert_ne!(legacy.as_str(), full_width.as_str());
    }

    #[test]
    fn empty_node_id_reports_key_issue_without_changing_compatibility_key_shape() {
        let parts = CacheKeyParts {
            node_id: EMPTY_NODE_ID,
            input_hash: INPUT_HASH,
            config_hash: CONFIG_HASH,
        };
        let issue = cache_key_issue(parts).expect("missing node id should be diagnosed");
        let key = cache_key_from_parts(parts);

        assert_eq!(issue, CacheKeyIssue::MissingNodeId);
        assert_eq!(issue.diagnostic(), "missing node id");
        assert_eq!(key.as_str(), EXPECTED_EMPTY_NODE_KEY);
    }

    #[test]
    fn lookup_fact_reports_hit_with_unexpired_entry() {
        let key = cache_key_from_parts(CacheKeyParts {
            node_id: NODE_ID,
            input_hash: INPUT_HASH,
            config_hash: CONFIG_HASH,
        });
        let entry = StoredCacheEntryFacts {
            key: key.as_str(),
            timestamp_secs: WRITE_TIMESTAMP_SECS,
            size_bytes: SIZE_BYTES,
        };

        let decision = lookup_cache_entry_fact(
            &key,
            Some(entry),
            CacheExpiryFacts {
                now_secs: FRESH_NOW_SECS,
                expiration_secs: EXPIRATION_SECS,
            },
        );

        assert!(matches!(decision, CacheLookupDecision::Hit(hit) if hit == key));
    }

    #[test]
    fn lookup_fact_reports_missing_and_expired_failures() {
        let key = cache_key_from_parts(CacheKeyParts {
            node_id: NODE_ID,
            input_hash: INPUT_HASH,
            config_hash: CONFIG_HASH,
        });
        let missing = lookup_cache_entry_fact(
            &key,
            None,
            CacheExpiryFacts {
                now_secs: FRESH_NOW_SECS,
                expiration_secs: EXPIRATION_SECS,
            },
        );
        let expired = lookup_cache_entry_fact(
            &key,
            Some(StoredCacheEntryFacts {
                key: key.as_str(),
                timestamp_secs: WRITE_TIMESTAMP_SECS,
                size_bytes: SIZE_BYTES,
            }),
            CacheExpiryFacts {
                now_secs: STALE_NOW_SECS,
                expiration_secs: EXPIRATION_SECS,
            },
        );

        assert!(
            matches!(missing, CacheLookupDecision::Miss(facts) if facts.reason == CacheMissReason::MetadataMissing)
        );
        assert!(
            matches!(expired, CacheLookupDecision::Miss(facts) if facts.reason == CacheMissReason::EntryExpired)
        );
        assert_eq!(
            CacheMissReason::EntryExpired.diagnostic(),
            "cache entry expired"
        );
    }

    #[test]
    fn lookup_fact_reports_stale_hash_key_mismatch() {
        let requested_key = cache_key_from_parts(CacheKeyParts {
            node_id: NODE_ID,
            input_hash: INPUT_HASH,
            config_hash: CONFIG_HASH,
        });
        let stale_key = cache_key_from_parts(CacheKeyParts {
            node_id: NODE_ID,
            input_hash: STALE_INPUT_HASH,
            config_hash: CONFIG_HASH,
        });
        let decision = lookup_cache_entry_fact(
            &requested_key,
            Some(StoredCacheEntryFacts {
                key: stale_key.as_str(),
                timestamp_secs: WRITE_TIMESTAMP_SECS,
                size_bytes: SIZE_BYTES,
            }),
            CacheExpiryFacts {
                now_secs: FRESH_NOW_SECS,
                expiration_secs: EXPIRATION_SECS,
            },
        );

        assert!(
            matches!(decision, CacheLookupDecision::Miss(facts) if facts.reason == CacheMissReason::KeyMismatch)
        );
        assert_eq!(
            CacheMissReason::KeyMismatch.diagnostic(),
            "cache key mismatch or stale hash"
        );
    }

    #[test]
    fn write_facts_preserve_key_hashes_size_and_provenance_fact() {
        let facts = cache_write_facts(CacheWriteRequest {
            node_id: NODE_ID,
            input_hash: INPUT_HASH,
            config_hash: CONFIG_HASH,
            output_hash: OUTPUT_HASH,
            timestamp_secs: WRITE_TIMESTAMP_SECS,
            size_bytes: SIZE_BYTES,
            provenance: None,
        });

        assert_eq!(facts.key.as_str(), EXPECTED_KEY);
        assert_eq!(facts.entry.input_hash, INPUT_HASH);
        assert_eq!(facts.entry.config_hash, CONFIG_HASH);
        assert_eq!(facts.entry.output_hash, OUTPUT_HASH);
        assert_eq!(facts.entry.timestamp_secs, WRITE_TIMESTAMP_SECS);
        assert_eq!(facts.entry.size_bytes, SIZE_BYTES);
        assert!(facts.entry.provenance.is_none());
    }

    #[test]
    fn stats_facts_count_expired_entries_total_bytes_and_counters() {
        let fresh_key = cache_key_from_parts(CacheKeyParts {
            node_id: NODE_ID,
            input_hash: INPUT_HASH,
            config_hash: CONFIG_HASH,
        });
        let expired_key = cache_key_from_parts(CacheKeyParts {
            node_id: OTHER_NODE_ID,
            input_hash: INPUT_HASH,
            config_hash: CONFIG_HASH,
        });
        let entries = [
            StoredCacheEntryFacts {
                key: fresh_key.as_str(),
                timestamp_secs: RECENT_STATS_TIMESTAMP_SECS,
                size_bytes: SIZE_BYTES,
            },
            StoredCacheEntryFacts {
                key: expired_key.as_str(),
                timestamp_secs: WRITE_TIMESTAMP_SECS,
                size_bytes: SECOND_SIZE_BYTES,
            },
        ];

        let facts = compute_cache_stats_facts(
            entries,
            CacheExpiryFacts {
                now_secs: STALE_NOW_SECS,
                expiration_secs: EXPIRATION_SECS,
            },
            CacheCounterFacts {
                cache_hits: CACHE_HITS,
                cache_misses: CACHE_MISSES,
            },
        );

        assert_eq!(facts.entry_count, entries.len());
        assert_eq!(facts.total_size_bytes, EXPECTED_TOTAL_SIZE_BYTES);
        assert_eq!(facts.expired_count, 1);
        assert_eq!(facts.cache_hits, CACHE_HITS);
        assert_eq!(facts.cache_misses, CACHE_MISSES);
        assert!(cache_entry_expired(
            WRITE_TIMESTAMP_SECS,
            CacheExpiryFacts {
                now_secs: STALE_NOW_SECS,
                expiration_secs: EXPIRATION_SECS,
            }
        ));
    }
}
