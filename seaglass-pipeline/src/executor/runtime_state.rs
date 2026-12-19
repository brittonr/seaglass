use polars::prelude::IntoLazy;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use std::collections::{HashMap, HashSet};

use crate::schema::Pipeline;

use super::frame_digest::FrameDigestMemo;
use super::materialization::NodeInput;

/// Shared runtime state for the unified orchestrator.
///
/// Owns the single store for primary outputs, unmatched outputs,
/// materialized outputs used by SqlQuery, cache handles, and memory tracking.
pub struct RuntimeState<'memo> {
    pub cache: crate::cache::port::CacheCapability,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub memory_tracker: Option<crate::memory::PipelineMemoryTracker>,
    pub memory_budget_bytes: Option<u64>,
    pub retained_memory_bytes: u64,
    pub join_source_targets: HashSet<String>,
    pub retained_output_keys: HashSet<String>,
    pub node_inputs: HashMap<String, NodeInput>,
    pub materialized_outputs: HashMap<String, SharedDataFrame>,
    pub initial_node_input: NodeInput,
    /// Original execution input wrapped by `initial_node_input`; hashed directly
    /// instead of collecting the lazy wrapper.
    pub initial_input: SharedDataFrame,
    pub diagnostics: Vec<String>,
    /// Per-execution content digest memo shared with receipt construction.
    pub digest_memo: &'memo FrameDigestMemo,
    /// Rejected rows per validated node, in execution order.
    pub rejected_rows: Vec<(String, polars::prelude::DataFrame)>,
}

pub struct RuntimeStateInit<'memo> {
    pub cache: crate::cache::port::CacheCapability,
    pub memory_tracker: Option<crate::memory::PipelineMemoryTracker>,
    pub memory_budget_bytes: Option<u64>,
    pub retained_output_keys: HashSet<String>,
    pub initial_input: SharedDataFrame,
    pub digest_memo: &'memo FrameDigestMemo,
}

impl<'memo> RuntimeState<'memo> {
    pub fn new(init: RuntimeStateInit<'memo>, pipeline: &Pipeline) -> Self {
        Self {
            cache: init.cache,
            cache_hits: 0,
            cache_misses: 0,
            memory_tracker: init.memory_tracker,
            memory_budget_bytes: init.memory_budget_bytes,
            retained_memory_bytes: 0,
            join_source_targets: collect_join_source_targets(pipeline),
            retained_output_keys: init.retained_output_keys,
            node_inputs: HashMap::new(),
            materialized_outputs: HashMap::new(),
            initial_node_input: NodeInput::Lazy(init.initial_input.as_ref().clone().lazy()),
            initial_input: init.initial_input,
            diagnostics: Vec::new(),
            digest_memo: init.digest_memo,
            rejected_rows: Vec::new(),
        }
    }
}

pub fn collect_join_source_targets(pipeline: &Pipeline) -> HashSet<String> {
    pipeline
        .pipeline
        .iter()
        .filter_map(|node| {
            node.join_source
                .as_ref()
                .filter(|_| node.has_enabled_join())
                .and_then(|source| source.get_node_id().map(str::to_string))
        })
        .collect()
}
