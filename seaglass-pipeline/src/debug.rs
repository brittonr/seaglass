//! Architectural boundary: debug instrumentation removed from pipeline crate.
//!
//! The full debug infrastructure lived in seaglass-core (now eliminated).
//! This module provides no-op implementations so pipeline code compiles
//! without a debug dependency. Callers check `is_debug_enabled()` first.

use polars::prelude::DataFrame;
use std::collections::HashMap;

/// Check if debug instrumentation is enabled.
pub fn is_debug_enabled() -> bool {
    false
}

/// No-op: transformation debug logging.
pub struct TransformationDebugger;

impl TransformationDebugger {
    pub fn log_transformation_start(
        _type_name: &str,
        _params: &HashMap<String, String>,
        _df: &DataFrame,
    ) {
    }

    pub fn log_transformation_complete(
        _type_name: &str,
        _df_before: Option<&DataFrame>,
        _df_after: &DataFrame,
    ) {
    }

    pub fn log_transformation_error(
        _type_name: &str,
        _error: &str,
        _context: HashMap<String, String>,
    ) {
    }

    pub fn log_where_clause_evaluation(_clause: &str, _matched: u64, _total: u64) {}

    pub fn log_data_sample(_label: &str, _name: &str, _df: &DataFrame, _limit: u32) {}
}

/// No-op: executor debug logging.
pub struct ExecutorDebugger;

impl ExecutorDebugger {
    pub fn log_execution_order(_node_ids: &[String]) {}

    pub fn log_node_start(_node_id: &str, _node_name: &str, _input_df: Option<&DataFrame>) {}

    pub fn log_dependency_resolution(_node_id: &str, _deps: &[String]) {}
}

/// No-op: cache debug logging.
pub struct CacheDebugger;

impl CacheDebugger {
    pub fn log_cache_hit(_key: &str, _size: u64, _age_ms: u64) {}

    pub fn log_cache_store(_key: &str, _size: u64) {}

    pub fn log_cache_miss(_key: &str, _reason: &str) {}

    pub fn log_cache_metrics(_metrics: &CacheMetrics) {}

    pub fn log_key_generation(_node_id: &str, _input_hash: u64, _config_hash: u64) {}
}

/// No-op: cache metrics container.
pub struct CacheMetrics {
    pub entries: usize,
    pub memory_used: usize,
    pub memory_limit: usize,
    pub hit_rate: f64,
    pub total_hits: u64,
    pub total_misses: u64,
    pub eviction_count: u64,
    pub compression_ratio: f64,
}
