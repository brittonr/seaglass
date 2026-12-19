//! Cache policy and application-port orchestration for the pipeline executor.

use crate::cache::port::{CacheCapability, CacheLookupOutcome, CacheLookupRequest, CachePortStats};
use crate::memory::PipelineMemoryTracker;
use crate::schema::Node;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use std::collections::HashMap;

use super::ExecutorError;

/// Select the completed capability supplied by the composition shell.
pub fn initialize_cache(
    options: &crate::executor::ExecutionOptions,
) -> Result<CacheCapability, ExecutorError> {
    if options.enable_cache && !options.cache.is_enabled() {
        return Err(ExecutorError::Configuration(
            "cache is enabled but no cache capability was injected".to_string(),
        ));
    }
    if !options.enable_cache && options.cache.is_enabled() {
        return Err(ExecutorError::Configuration(
            "cache capability was injected while caching is disabled".to_string(),
        ));
    }
    Ok(options.cache.clone())
}

/// Initialize memory tracker if enabled.
pub fn initialize_memory_tracker(track_memory: bool) -> Option<PipelineMemoryTracker> {
    if track_memory {
        let mut tracker = PipelineMemoryTracker::new();
        tracker.start();
        Some(tracker)
    } else {
        None
    }
}

/// Initialize node outputs map with initial data.
pub fn initialize_node_outputs(input_df: SharedDataFrame) -> HashMap<String, SharedDataFrame> {
    let mut node_outputs = HashMap::with_capacity(2);
    node_outputs.insert("original".to_string(), input_df.clone());
    node_outputs.insert("file".to_string(), input_df);
    node_outputs
}

/// Cache lookup hashes named at call sites to avoid ambiguous unsigned integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheLookupHashes {
    pub current_input_hash: u64,
    pub config_hash: u64,
}

/// Explicit facts consumed by the pure cache lookup policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheLookupPolicyRequest<'a> {
    pub node_id: &'a str,
    pub cache_available: bool,
    pub node_dirty: bool,
    pub hashes: CacheLookupHashes,
}

/// Pure cache lookup policy decision. Shells apply cache and logging effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CacheLookupPolicyDecision {
    Disabled,
    Dirty {
        cache_key: String,
    },
    Lookup {
        cache_key: String,
        hashes: CacheLookupHashes,
    },
}

pub fn decide_cache_lookup_policy(
    request: CacheLookupPolicyRequest<'_>,
) -> Result<CacheLookupPolicyDecision, ExecutorError> {
    if request.node_id.trim().is_empty() {
        return Err(ExecutorError::Configuration(
            "cache lookup node id must not be empty".to_string(),
        ));
    }
    if !request.cache_available {
        return Ok(CacheLookupPolicyDecision::Disabled);
    }
    if request.node_dirty {
        return Ok(CacheLookupPolicyDecision::Dirty {
            cache_key: format!("{}-dirty", request.node_id),
        });
    }
    Ok(CacheLookupPolicyDecision::Lookup {
        cache_key: format!(
            "{}-{}-{}",
            request.node_id, request.hashes.current_input_hash, request.hashes.config_hash
        ),
        hashes: request.hashes,
    })
}

/// Try to get a cached result for a node through the application-owned port.
pub fn try_cache_lookup(
    node: &Node,
    cache: &CacheCapability,
    hashes: CacheLookupHashes,
    now_secs: u64,
    _verbose: bool,
) -> Result<Option<SharedDataFrame>, ExecutorError> {
    use crate::debug::CacheDebugger;

    let decision = decide_cache_lookup_policy(CacheLookupPolicyRequest {
        node_id: &node.id,
        cache_available: cache.is_enabled(),
        node_dirty: node.runtime_cache_state().is_dirty(),
        hashes,
    })?;

    match decision {
        CacheLookupPolicyDecision::Disabled => Ok(None),
        CacheLookupPolicyDecision::Dirty { cache_key } => {
            CacheDebugger::log_cache_miss(&cache_key, "Node marked as dirty");
            Ok(None)
        }
        CacheLookupPolicyDecision::Lookup { cache_key, hashes } => {
            CacheDebugger::log_key_generation(&node.id, 0, 0);
            match cache
                .lookup(&CacheLookupRequest {
                    node_id: node.id.to_string(),
                    input_hash: hashes.current_input_hash,
                    config_hash: hashes.config_hash,
                    now_secs,
                })
                .map_err(|error| ExecutorError::CacheError(error.to_string()))?
            {
                CacheLookupOutcome::Hit(artifact) => {
                    let data = crate::backend::polars::runtime_table_to_data_frame(artifact.table)
                        .map_err(|error| ExecutorError::CacheError(error.to_string()))?;
                    CacheDebugger::log_cache_hit(&cache_key, data.estimated_size() as u64, 0);
                    #[cfg(target_arch = "wasm32")]
                    let shared = std::rc::Rc::new(data);
                    #[cfg(not(target_arch = "wasm32"))]
                    let shared = std::sync::Arc::new(data);
                    Ok(Some(shared))
                }
                CacheLookupOutcome::Miss { .. } | CacheLookupOutcome::Disabled => {
                    CacheDebugger::log_cache_miss(&cache_key, "Not found in cache");
                    Ok(None)
                }
                CacheLookupOutcome::Corrupt { reason }
                | CacheLookupOutcome::Unavailable { reason } => {
                    Err(ExecutorError::CacheError(reason))
                }
            }
        }
    }
}

/// Get cache statistics if available.
pub fn get_cache_statistics(
    cache: &CacheCapability,
) -> Result<Option<crate::cache::CacheStats>, ExecutorError> {
    get_cache_statistics_at(cache, 0)
}

pub fn get_cache_statistics_at(
    cache: &CacheCapability,
    now_secs: u64,
) -> Result<Option<crate::cache::CacheStats>, ExecutorError> {
    cache
        .stats(now_secs)
        .map(|stats| stats.map(cache_stats_from_port))
        .map_err(|error| ExecutorError::CacheError(error.to_string()))
}

fn cache_stats_from_port(stats: CachePortStats) -> crate::cache::CacheStats {
    const BYTES_PER_MEBIBYTE: f64 = 1_048_576.0;
    crate::cache::CacheStats {
        entry_count: stats.entry_count,
        total_size_mb: stats.total_size_bytes as f64 / BYTES_PER_MEBIBYTE,
        cache_hits: stats.cache_hits,
        cache_misses: stats.cache_misses,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::port::CacheCapability;
    use crate::executor::ExecutionOptions;

    const TEST_NODE_ID: &str = "node-a";
    const TEST_INPUT_HASH: u64 = 42;
    const TEST_CONFIG_HASH: u64 = 7;
    const EXPECTED_LOOKUP_CACHE_KEY: &str = "node-a-42-7";
    const EXPECTED_DIRTY_CACHE_KEY: &str = "node-a-dirty";

    fn test_hashes() -> CacheLookupHashes {
        CacheLookupHashes {
            current_input_hash: TEST_INPUT_HASH,
            config_hash: TEST_CONFIG_HASH,
        }
    }

    #[test]
    fn cache_lookup_policy_plans_lookup_when_cache_available_and_node_clean() {
        let decision = decide_cache_lookup_policy(CacheLookupPolicyRequest {
            node_id: TEST_NODE_ID,
            cache_available: true,
            node_dirty: false,
            hashes: test_hashes(),
        })
        .expect("clean cached node should produce lookup decision");

        assert_eq!(
            decision,
            CacheLookupPolicyDecision::Lookup {
                cache_key: EXPECTED_LOOKUP_CACHE_KEY.to_string(),
                hashes: test_hashes(),
            }
        );
    }

    #[test]
    fn cache_lookup_policy_skips_lookup_when_cache_disabled() {
        let decision = decide_cache_lookup_policy(CacheLookupPolicyRequest {
            node_id: TEST_NODE_ID,
            cache_available: false,
            node_dirty: false,
            hashes: test_hashes(),
        })
        .expect("disabled cache should be a valid no-op decision");

        assert_eq!(decision, CacheLookupPolicyDecision::Disabled);
    }

    #[test]
    fn cache_lookup_policy_reports_dirty_node_without_cache_lookup() {
        let decision = decide_cache_lookup_policy(CacheLookupPolicyRequest {
            node_id: TEST_NODE_ID,
            cache_available: true,
            node_dirty: true,
            hashes: test_hashes(),
        })
        .expect("dirty cached node should report dirty cache key");

        assert_eq!(
            decision,
            CacheLookupPolicyDecision::Dirty {
                cache_key: EXPECTED_DIRTY_CACHE_KEY.to_string(),
            }
        );
    }

    #[test]
    fn cache_lookup_policy_rejects_missing_node_id() {
        let error = decide_cache_lookup_policy(CacheLookupPolicyRequest {
            node_id: "",
            cache_available: true,
            node_dirty: false,
            hashes: test_hashes(),
        })
        .expect_err("missing node id should be rejected before cache I/O");

        assert!(
            matches!(error, ExecutorError::Configuration(message) if message.contains("node id"))
        );
    }

    #[test]
    fn enabled_cache_without_injected_capability_fails_closed() {
        let mut options = ExecutionOptions::default();
        options.enable_cache = true;

        let error = initialize_cache(&options)
            .expect_err("enabled cache without injection must fail before execution");

        assert!(
            matches!(error, ExecutorError::Configuration(message) if message.contains("no cache capability"))
        );
    }

    #[test]
    fn disabled_cache_uses_explicit_disabled_capability() {
        let options = ExecutionOptions::default();
        let capability = initialize_cache(&options).expect("disabled capability should initialize");

        assert!(!capability.is_enabled());
        assert!(!CacheCapability::disabled().is_enabled());
    }
}
