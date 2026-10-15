//! Node execution logic for the pipeline executor.
//!
//! This module contains all logic related to processing individual nodes
//! in the pipeline, including transformations, validation, and state management.

use crate::cache::port::{
    CacheArtifact, CacheCapability, CacheLookupOutcome, CacheLookupRequest, CacheWriteRequest,
};
use crate::memory::PipelineMemoryTracker;
use crate::node_comparison::hash_dataframe;
use crate::schema::*;
use chrono::{DateTime, Utc};
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::{debug, error, warn};

use super::ExecutorError;

/// Reason for skipping node processing (functional core)
#[derive(Debug, PartialEq)]
pub enum SkipReason {
    /// Node is clean and input hash hasn't changed
    NotDirtyAndInputUnchanged,
    /// Last node in a dry-run / validation-only execution
    DryRunLastNode,
}

/// Strategy for obtaining the node's output (functional core)
#[derive(Debug, PartialEq)]
pub enum CacheStrategy {
    /// Use the node's existing output_df (skip path)
    UseNodeOutput,
    /// Look up the result in the external cache
    CheckCache,
    /// Execute the node's transformations
    ProcessNode,
}

struct ResolvedNodeInputs {
    input_df: SharedDataFrame,
    join_df: Option<SharedDataFrame>,
}

/// Inputs used by the pure skip-decision helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkipDecisionInput {
    /// Whether the node has pending local changes.
    pub is_node_dirty: bool,
    /// Hash of the input used for the previous completed run.
    pub last_input_hash: Option<u64>,
    /// Hash of the input resolved for this run.
    pub current_input_hash: u64,
    /// Whether this node is the final node in the execution order.
    pub is_last_node: bool,
    /// Whether the executor is running in validation-only mode.
    pub is_dry_run: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NodeCacheHashes {
    current_input_hash: u64,
    config_hash: u64,
}

struct CacheLookupHit<'a> {
    node_id: &'a str,
    node_name: &'a str,
    hashes: NodeCacheHashes,
    cached_df: &'a polars::prelude::DataFrame,
}

struct MissingNodeSource<'a> {
    source_node_id: &'a str,
    node_name: &'a str,
}

struct NodeExecutionPlan {
    current_input_hash: u64,
    config_hash: u64,
    skip: Option<SkipReason>,
    strategy: CacheStrategy,
    exec_ctx: crate::lazy_execution::ExecutionContext,
}

struct CacheWrite<'a> {
    cache: &'a CacheCapability,
    node_id: &'a str,
    node_name: &'a str,
    hashes: NodeCacheHashes,
    output_hash: u64,
    output_df: &'a SharedDataFrame,
    now_utc: DateTime<Utc>,
}

struct NodeExecutionPlanArgs<'a> {
    node: &'a Node,
    input_df: &'a SharedDataFrame,
    is_last_node: bool,
    dry_run: bool,
    cache_enabled: bool,
    node_outputs: &'a HashMap<String, SharedDataFrame>,
    now_utc: DateTime<Utc>,
}

pub(crate) struct ProcessNodeRequest<'a> {
    node_idx: usize,
    node_outputs: &'a mut HashMap<String, SharedDataFrame>,
    cache: &'a CacheCapability,
    memory_tracker: &'a mut Option<PipelineMemoryTracker>,
    options: &'a crate::executor::ExecutionOptions,
    now_utc: DateTime<Utc>,
}

impl<'a> ProcessNodeRequest<'a> {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::too_many_parameters,
            reason = "constructor mirrors the runtime references owned by the dag traversal shell"
        )
    )]
    pub(crate) fn new(
        node_idx: usize,
        node_outputs: &'a mut HashMap<String, SharedDataFrame>,
        cache: &'a CacheCapability,
        memory_tracker: &'a mut Option<PipelineMemoryTracker>,
        options: &'a crate::executor::ExecutionOptions,
        now_utc: DateTime<Utc>,
    ) -> Self {
        Self {
            node_idx,
            node_outputs,
            cache,
            memory_tracker,
            options,
            now_utc,
        }
    }
}

/// Functional core: decide whether to skip processing entirely.
///
/// Returns `Some(SkipReason)` when the node can be skipped, `None` when it needs work.
pub fn compute_skip_decision(input: SkipDecisionInput) -> Option<SkipReason> {
    if input.is_last_node && input.is_dry_run {
        return Some(SkipReason::DryRunLastNode);
    }
    if !input.is_node_dirty && input.last_input_hash == Some(input.current_input_hash) {
        return Some(SkipReason::NotDirtyAndInputUnchanged);
    }
    None
}

/// Functional core: decide the cache/execution strategy.
pub fn compute_cache_strategy(
    skip_decision: Option<&SkipReason>,
    cache_enabled: bool,
) -> CacheStrategy {
    match skip_decision {
        Some(SkipReason::DryRunLastNode) | Some(SkipReason::NotDirtyAndInputUnchanged) => {
            CacheStrategy::UseNodeOutput
        }
        None => {
            if cache_enabled {
                CacheStrategy::CheckCache
            } else {
                CacheStrategy::ProcessNode
            }
        }
    }
}

// Import modularized components
use super::materialization::NodeInput;
use super::node_processor::{NodeProcessor, ProcessingContext};

/// Imperative shell: apply node-level processing including validation and transformations.
///
/// Delegates to `NodeProcessor::process()` for the actual work, then stores
/// results back on the mutable `node` for backward compatibility.
pub fn apply_node_processing(
    node: &mut Node,
    input_df: SharedDataFrame,
    join_df: Option<SharedDataFrame>,
    ctx: &crate::lazy_execution::ExecutionContext,
) -> Result<SharedDataFrame, ExecutorError> {
    log_node_processing_start(node, &input_df);

    // Convert legacy ExecutionContext → ProcessingContext
    let proc_ctx = ProcessingContext {
        node_outputs: Arc::clone(&ctx.node_outputs),
        now_utc: ctx.now_utc,
        validation_policy: super::validation::ValidationExecutionPolicy::default(),
    };

    let primary = NodeInput::Materialized(input_df);
    let join = join_df.map(NodeInput::Materialized);

    let output = NodeProcessor::process(node, primary, join, &proc_ctx)?;

    // Store results back on the node (backward compat)
    node.validation_report = Some(output.validation_report);

    let result_df = output.primary.materialize()?;

    if let Some(unmatched) = output.unmatched {
        let unmatched_df = unmatched.materialize()?;
        node.output_df = Some(result_df.clone());
        node.split_unmatched_df = Some(unmatched_df);
    }

    Ok(result_df)
}

// AIDEV-NOTE: try_apply_conditional_split, try_execute_join removed — logic
// now lives in node_processor.rs and is called via NodeProcessor::process().

/// Imperative shell: log the start of node processing for debugging
#[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
fn log_node_processing_start(node: &Node, input_df: &SharedDataFrame) {
    #[cfg(not(target_arch = "wasm32"))]
    use crate::debug::ExecutorDebugger;

    #[cfg(not(target_arch = "wasm32"))]
    ExecutorDebugger::log_node_start(&node.id, &node.name, Some(&**input_df));
}

// AIDEV-NOTE: node_needs_validation, validate_node_if_needed,
// store_validation_report removed — now handled inside NodeProcessor::process().

/// Functional core: compute the new state values for a node after processing.
/// Returns the output hash without performing any I/O or mutation.
fn compute_output_hash(output_df: &SharedDataFrame) -> u64 {
    hash_dataframe(output_df)
}

struct NodeStateUpdate<'a> {
    current_input_hash: u64,
    output_hash: u64,
    output_df: &'a SharedDataFrame,
}

fn node_runtime_state_error(error: NodeRuntimeStateError) -> ExecutorError {
    ExecutorError::InvalidState(format!("node runtime cache state failure: {error}"))
}

fn apply_node_runtime_cache_state(
    node: &mut Node,
    state: NodeRuntimeCacheState,
) -> Result<(), ExecutorError> {
    node.apply_runtime_cache_state(state)
        .map_err(node_runtime_state_error)
}

/// Functional core: apply computed state facts to a node compatibility wrapper.
fn apply_node_state(node: &mut Node, update: NodeStateUpdate<'_>) -> Result<(), ExecutorError> {
    apply_node_runtime_cache_state(
        node,
        NodeRuntimeCacheState::clean(Some(update.current_input_hash), Some(update.output_hash)),
    )?;
    node.output_df = Some(update.output_df.clone());
    Ok(())
}

/// Imperative shell: persist node output to cache with logging.
fn store_in_cache(write: CacheWrite<'_>) {
    use crate::debug::CacheDebugger;
    use crate::memory::estimate_dataframe_memory;

    debug_assert!(!write.node_id.is_empty(), "cache writes require node id");
    debug_assert!(
        !write.node_name.is_empty(),
        "cache writes require node name"
    );

    let cache_key = format!(
        "{}-{}-{}",
        write.node_id, write.hashes.current_input_hash, write.hashes.config_hash
    );
    let size_bytes = estimate_dataframe_memory(write.output_df.as_ref());

    let table = match crate::backend::polars::data_frame_to_runtime_table(write.output_df) {
        Ok(table) => table,
        Err(error) => {
            warn!(
                "Failed to adapt node {} cache result: {error}",
                write.node_name
            );
            return;
        }
    };
    let now_secs = match u64::try_from(write.now_utc.timestamp()) {
        Ok(now_secs) => now_secs,
        Err(error) => {
            warn!(
                "Failed to convert node {} cache timestamp: {error}",
                write.node_name
            );
            return;
        }
    };

    match write.cache.write(CacheWriteRequest {
        node_id: write.node_id.to_string(),
        input_hash: write.hashes.current_input_hash,
        config_hash: write.hashes.config_hash,
        output_hash: write.output_hash,
        now_secs,
        artifact: CacheArtifact {
            table,
            provenance: None,
        },
    }) {
        Ok(_) => {
            CacheDebugger::log_cache_hit(&cache_key, size_bytes, 0);
        }
        Err(e) => {
            warn!("Failed to cache node {} result: {e}", write.node_name);
            CacheDebugger::log_cache_miss(&cache_key, &format!("Storage failed: {e}"));
        }
    }
}

/// Imperative shell: update node state after processing.
/// Orchestrates pure computation, node mutation, and cache I/O.
fn update_node_state(
    node: &mut Node,
    hashes: NodeCacheHashes,
    output_df: &SharedDataFrame,
    cache: &CacheCapability,
    now_utc: DateTime<Utc>,
) -> Result<(), ExecutorError> {
    let output_hash = compute_output_hash(output_df);

    apply_node_state(
        node,
        NodeStateUpdate {
            current_input_hash: hashes.current_input_hash,
            output_hash,
            output_df,
        },
    )?;

    if cache.is_enabled() && super::orchestrator::reusable_cache_output_supported(node) {
        store_in_cache(CacheWrite {
            cache,
            node_id: &node.id,
            node_name: &node.name,
            hashes,
            output_hash,
            output_df,
            now_utc,
        });
    }

    Ok(())
}

/// Imperative shell: log the reason a node is being skipped (logging only).
fn log_skip_reason(node_name: &str, reason: &SkipReason) {
    match reason {
        SkipReason::DryRunLastNode => {
            debug!(
                "Skipping processing for last node '{}' in validation mode",
                node_name
            );
        }
        SkipReason::NotDirtyAndInputUnchanged => {
            debug!(
                "Node {} is not dirty and input hasn't changed, using cached output",
                node_name
            );
        }
    }
}

/// Imperative shell: log a cache lookup hit with debug info (logging only).
fn log_cache_lookup_hit(hit: CacheLookupHit<'_>) {
    use crate::debug::CacheDebugger;
    use crate::memory::estimate_dataframe_memory;

    debug_assert!(!hit.node_id.is_empty(), "cache hits require node id");
    debug_assert!(!hit.node_name.is_empty(), "cache hits require node name");

    debug!("Cache hit for node {}", hit.node_name);
    let cache_key = format!(
        "{}-{}-{}",
        hit.node_id, hit.hashes.current_input_hash, hit.hashes.config_hash
    );
    let size_bytes = estimate_dataframe_memory(hit.cached_df);
    CacheDebugger::log_cache_hit(&cache_key, size_bytes, 0);
}

fn resolve_node_inputs(
    pipeline: &Pipeline,
    node_idx: usize,
    node_outputs: &HashMap<String, SharedDataFrame>,
) -> Result<ResolvedNodeInputs, ExecutorError> {
    let node = &pipeline.pipeline[node_idx];
    let input_df = resolve_primary_input(pipeline, node_idx, node, node_outputs)?;
    let join_df = resolve_join_input(pipeline, node, node_outputs)?;
    Ok(ResolvedNodeInputs { input_df, join_df })
}

fn resolve_primary_input(
    pipeline: &Pipeline,
    node_idx: usize,
    node: &Node,
    node_outputs: &HashMap<String, SharedDataFrame>,
) -> Result<SharedDataFrame, ExecutorError> {
    match &node.input_source {
        crate::InputSource::Original | crate::InputSource::File => {
            super::dag_traversal::get_node_input_dataframe(pipeline, node_idx)
        }
        crate::InputSource::Node(source_node_id) => {
            node_outputs.get(source_node_id).cloned().ok_or_else(|| {
                missing_input_source_error(MissingNodeSource {
                    source_node_id,
                    node_name: &node.name,
                })
            })
        }
        crate::InputSource::NodeUnmatched(source_node_id) => {
            let source_node = pipeline.get_node_by_id(source_node_id).ok_or_else(|| {
                missing_split_source_error(MissingNodeSource {
                    source_node_id,
                    node_name: &node.name,
                })
            })?;
            source_node.split_unmatched_df.clone().ok_or_else(|| {
                missing_unmatched_output_error(MissingNodeSource {
                    source_node_id,
                    node_name: &node.name,
                })
            })
        }
    }
}

fn resolve_join_input(
    pipeline: &Pipeline,
    node: &Node,
    node_outputs: &HashMap<String, SharedDataFrame>,
) -> Result<Option<SharedDataFrame>, ExecutorError> {
    match &node.join_source {
        Some(crate::InputSource::Node(join_id) | crate::InputSource::NodeUnmatched(join_id)) => {
            node_outputs.get(join_id).cloned().map(Some).ok_or_else(|| {
                missing_join_source_error(MissingNodeSource {
                    source_node_id: join_id,
                    node_name: &node.name,
                })
            })
        }
        Some(crate::InputSource::Original | crate::InputSource::File) => {
            Ok(Some(pipeline.original_df.clone()))
        }
        None => Ok(None),
    }
}

fn missing_input_source_error(source: MissingNodeSource<'_>) -> ExecutorError {
    ExecutorError::PipelineExecution(format!(
        "Input source '{}' not found for node '{}'",
        source.source_node_id, source.node_name
    ))
}

fn missing_split_source_error(source: MissingNodeSource<'_>) -> ExecutorError {
    ExecutorError::PipelineExecution(format!(
        "Split source '{}' not found for node '{}'",
        source.source_node_id, source.node_name
    ))
}

fn missing_unmatched_output_error(source: MissingNodeSource<'_>) -> ExecutorError {
    ExecutorError::PipelineExecution(format!(
        "Node '{}' has no split unmatched output for node '{}'",
        source.source_node_id, source.node_name
    ))
}

fn missing_join_source_error(source: MissingNodeSource<'_>) -> ExecutorError {
    ExecutorError::PipelineExecution(format!(
        "Join source '{}' not found for node '{}'",
        source.source_node_id, source.node_name
    ))
}

fn build_execution_plan(args: NodeExecutionPlanArgs<'_>) -> NodeExecutionPlan {
    debug_assert!(!args.node.id.is_empty(), "execution plan requires node id");
    debug_assert!(
        args.node_outputs.len() <= args.node_outputs.capacity(),
        "node output map length cannot exceed capacity"
    );

    let current_input_hash = hash_dataframe(args.input_df);
    let runtime_cache_state = args.node.runtime_cache_state();
    let cache_replay_allowed = super::orchestrator::reusable_cache_output_supported(args.node);
    let mut skip = compute_skip_decision(SkipDecisionInput {
        is_node_dirty: runtime_cache_state.is_dirty(),
        last_input_hash: runtime_cache_state.last_input_hash(),
        current_input_hash,
        is_last_node: args.is_last_node,
        is_dry_run: args.dry_run,
    });
    if !cache_replay_allowed && skip == Some(SkipReason::NotDirtyAndInputUnchanged) {
        skip = None;
    }
    let strategy =
        compute_cache_strategy(skip.as_ref(), args.cache_enabled && cache_replay_allowed);
    let exec_ctx = crate::lazy_execution::ExecutionContext {
        node_outputs: Arc::new(args.node_outputs.clone()),
        now_utc: args.now_utc,
    };

    NodeExecutionPlan {
        current_input_hash,
        config_hash: args.node.config_hash(),
        skip,
        strategy,
        exec_ctx,
    }
}

fn execute_node_output(
    node: &mut Node,
    inputs: ResolvedNodeInputs,
    plan: &NodeExecutionPlan,
    cache: &CacheCapability,
    now_utc: DateTime<Utc>,
) -> Result<SharedDataFrame, ExecutorError> {
    match plan.strategy {
        CacheStrategy::UseNodeOutput => {
            use_existing_output(node, plan.skip.as_ref(), inputs.input_df)
        }
        CacheStrategy::CheckCache => execute_with_cache_lookup(node, inputs, plan, cache, now_utc),
        CacheStrategy::ProcessNode => process_fresh_output(node, inputs, plan, cache, now_utc),
    }
}

fn use_existing_output(
    node: &mut Node,
    skip: Option<&SkipReason>,
    input_df: SharedDataFrame,
) -> Result<SharedDataFrame, ExecutorError> {
    match skip {
        Some(SkipReason::DryRunLastNode) => {
            log_skip_reason(&node.name, &SkipReason::DryRunLastNode);
            Ok(input_df)
        }
        Some(SkipReason::NotDirtyAndInputUnchanged) => {
            log_skip_reason(&node.name, &SkipReason::NotDirtyAndInputUnchanged);
            node.execution_state = NodeExecutionState::Cached;
            node.output_df.clone().ok_or_else(|| {
                ExecutorError::DataAccess(format!(
                    "No cached output available for node {}",
                    node.name
                ))
            })
        }
        None => Err(ExecutorError::InvalidState(
            "UseNodeOutput requires a skip reason".to_string(),
        )),
    }
}

fn execute_with_cache_lookup(
    node: &mut Node,
    inputs: ResolvedNodeInputs,
    plan: &NodeExecutionPlan,
    cache: &CacheCapability,
    now_utc: DateTime<Utc>,
) -> Result<SharedDataFrame, ExecutorError> {
    node.execution_state = NodeExecutionState::Running;

    if let Some(output) = load_cached_output(node, plan, cache, now_utc)? {
        return Ok(output);
    }

    process_fresh_output(node, inputs, plan, cache, now_utc)
}

fn load_cached_output(
    node: &mut Node,
    plan: &NodeExecutionPlan,
    cache: &CacheCapability,
    now_utc: DateTime<Utc>,
) -> Result<Option<SharedDataFrame>, ExecutorError> {
    debug_assert!(!node.id.is_empty(), "cache lookup requires node id");
    debug_assert!(
        matches!(plan.strategy, CacheStrategy::CheckCache),
        "cache lookup requires cache-check strategy"
    );

    let now_secs = u64::try_from(now_utc.timestamp()).map_err(|error| {
        ExecutorError::CacheError(format!("cache timestamp conversion failed: {error}"))
    })?;
    let cached = match cache
        .lookup(&CacheLookupRequest {
            node_id: node.id.clone(),
            input_hash: plan.current_input_hash,
            config_hash: plan.config_hash,
            now_secs,
        })
        .map_err(|error| ExecutorError::CacheError(error.to_string()))?
    {
        CacheLookupOutcome::Hit(artifact) => {
            crate::backend::polars::runtime_table_to_data_frame(artifact.table)
                .map_err(|error| ExecutorError::CacheError(error.to_string()))?
        }
        CacheLookupOutcome::Miss { .. } | CacheLookupOutcome::Disabled => return Ok(None),
        CacheLookupOutcome::Corrupt { reason } | CacheLookupOutcome::Unavailable { reason } => {
            return Err(ExecutorError::CacheError(reason));
        }
    };

    let hashes = NodeCacheHashes {
        current_input_hash: plan.current_input_hash,
        config_hash: plan.config_hash,
    };

    log_cache_lookup_hit(CacheLookupHit {
        node_id: &node.id,
        node_name: &node.name,
        hashes,
        cached_df: &cached,
    });

    node.execution_state = NodeExecutionState::Cached;
    let shared_cached = shared_dataframe_from_cached(cached);
    update_node_state(node, hashes, &shared_cached, cache, now_utc)?;
    Ok(Some(shared_cached))
}

fn shared_dataframe_from_cached(cached: polars::prelude::DataFrame) -> SharedDataFrame {
    #[cfg(target_arch = "wasm32")]
    {
        std::rc::Rc::new(cached)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::sync::Arc::new(cached)
    }
}

fn process_fresh_output(
    node: &mut Node,
    inputs: ResolvedNodeInputs,
    plan: &NodeExecutionPlan,
    cache: &CacheCapability,
    now_utc: DateTime<Utc>,
) -> Result<SharedDataFrame, ExecutorError> {
    node.execution_state = NodeExecutionState::Running;
    let output = apply_node_processing(node, inputs.input_df, inputs.join_df, &plan.exec_ctx)?;
    update_node_state(
        node,
        NodeCacheHashes {
            current_input_hash: plan.current_input_hash,
            config_hash: plan.config_hash,
        },
        &output,
        cache,
        now_utc,
    )?;
    node.execution_state = NodeExecutionState::Completed;
    Ok(output)
}

fn track_node_memory(
    node_id: &str,
    output_df: &SharedDataFrame,
    memory_tracker: &mut Option<PipelineMemoryTracker>,
) {
    if let Some(ref mut tracker) = memory_tracker {
        let timer = tracker.start_node(node_id);
        tracker.finish_node(timer, Some(output_df));
    }
}

fn store_output_dataframe(
    node_id: &str,
    output_df: SharedDataFrame,
    node_outputs: &mut HashMap<String, SharedDataFrame>,
) {
    let output_cache_key = format!("output_{node_id}");
    super::dataframe_cache::cache_dataframe(output_cache_key, output_df.clone());
    node_outputs.insert(node_id.to_string(), output_df);
}

fn ensure_validation_succeeded(node: &Node) -> Result<(), ExecutorError> {
    if let Some(report) = &node.validation_report {
        if !report.errors.is_empty() {
            error!(
                "Node {} has {} validation errors",
                node.name,
                report.errors.len()
            );
            return Err(ExecutorError::ValidationFailed(format!(
                "Node '{}' validation failed with {} errors",
                node.name,
                report.errors.len()
            )));
        }
    }
    Ok(())
}

/// Imperative shell: process a single node in the pipeline.
/// Orchestrates pure decisions with I/O, caching, and logging.
pub(crate) fn process_node(
    pipeline: &mut Pipeline,
    request: ProcessNodeRequest<'_>,
) -> Result<(), ExecutorError> {
    debug_assert!(
        !pipeline.pipeline.is_empty(),
        "process_node requires a non-empty pipeline"
    );
    debug_assert!(
        request.node_idx < pipeline.pipeline.len(),
        "process_node requires a valid node index"
    );

    let ProcessNodeRequest {
        node_idx,
        node_outputs,
        cache,
        memory_tracker,
        options,
        now_utc,
    } = request;
    let node_count = pipeline.pipeline.len();
    if node_count == 0 {
        return Err(ExecutorError::InvalidState(
            "Cannot process a node in an empty pipeline".to_string(),
        ));
    }
    if node_idx >= node_count {
        return Err(ExecutorError::InvalidState(format!(
            "Node index {node_idx} is outside pipeline node count {node_count}"
        )));
    }

    let last_node_index = node_count.saturating_sub(1);
    let is_last_node = node_idx == last_node_index;
    let inputs = resolve_node_inputs(pipeline, node_idx, node_outputs)?;

    let node = &mut pipeline.pipeline[node_idx];
    let plan = build_execution_plan(NodeExecutionPlanArgs {
        node,
        input_df: &inputs.input_df,
        is_last_node,
        dry_run: options.dry_run,
        cache_enabled: cache.is_enabled(),
        node_outputs,
        now_utc,
    });
    let output_df = execute_node_output(node, inputs, &plan, cache, now_utc)?;

    track_node_memory(&node.id, &output_df, memory_tracker);
    store_output_dataframe(&node.id, output_df, node_outputs);
    ensure_validation_succeeded(node)
}

// Re-export schema operations for backward compatibility
pub use super::transformations::schema_ops::{
    apply_remove_column_transformation, apply_rename_column_transformation,
    apply_reorder_columns_transformation,
};
