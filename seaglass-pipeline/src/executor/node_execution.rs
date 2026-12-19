//! Node execution logic for the pipeline executor.
//!
//! This module contains all logic related to processing individual nodes
//! in the pipeline, including transformations, validation, and state management.

use crate::cache::port::{
    CacheArtifact, CacheCapability, CacheLookupOutcome, CacheLookupRequest, CacheWriteRequest,
};
use crate::memory::PipelineMemoryTracker;
use crate::node_comparison::try_hash_dataframe;
use crate::schema::*;
use chrono::{DateTime, Utc};
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_types::pipeline::fingerprint::PipelineIdentity;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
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

#[derive(Clone, Copy)]
struct CacheReplayContext<'a> {
    identity: &'a PipelineIdentity,
    node_idx: usize,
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
    current_input_hash: Option<u64>,
    config_hash: u64,
    skip: Option<SkipReason>,
    strategy: CacheStrategy,
    exec_ctx: crate::lazy_execution::ExecutionContext,
}

struct CacheWrite<'a> {
    cache: &'a CacheCapability,
    provenance: CacheReplayContext<'a>,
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
    provenance: Option<CacheReplayContext<'a>>,
    dry_run: bool,
    cache_enabled: bool,
    node_outputs: &'a HashMap<String, SharedDataFrame>,
    now_utc: DateTime<Utc>,
    join_df: Option<&'a SharedDataFrame>,
    skip_unchanged: bool,
}

pub(crate) struct ProcessNodeRequest<'a> {
    node_idx: usize,
    node_outputs: &'a mut HashMap<String, SharedDataFrame>,
    cache: &'a CacheCapability,
    memory_tracker: &'a mut Option<PipelineMemoryTracker>,
    options: &'a crate::executor::ExecutionOptions,
    now_utc: DateTime<Utc>,
    provenance: Option<&'a PipelineIdentity>,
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
        provenance: Option<&'a PipelineIdentity>,
    ) -> Self {
        Self {
            node_idx,
            node_outputs,
            cache,
            memory_tracker,
            options,
            now_utc,
            provenance,
        }
    }
}

/// Preserve single-input hashes while distinguishing the ordered inputs of a join.
pub(super) fn hash_node_inputs(primary: u64, join: Option<u64>) -> u64 {
    let Some(join) = join else {
        return primary;
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (primary, join).hash(&mut hasher);
    hasher.finish()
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
        named_source_keys: Arc::clone(&ctx.named_source_keys),
        now_utc: ctx.now_utc,
        validation_policy: super::validation::ValidationExecutionPolicy::default(),
        export_effects: ctx.export_effects.clone(),
        provider_host: ctx.provider_host.clone(),
        provider_receipts: ctx.provider_receipts.clone(),
        provider_stream_batch_rows: ctx.provider_stream_batch_rows,
        chunk_index: ctx.chunk_index,
        node_index: ctx.node_index,
    };

    let primary = NodeInput::Materialized(input_df);
    let join = join_df.map(NodeInput::Materialized);

    let output = NodeProcessor::process(node, primary, join, &proc_ctx)?;

    // Store results back on the node (backward compat)
    node.validation_report = Some(output.validation_report);

    let result_df = output.primary.materialize()?;

    let unmatched_df = output.unmatched.map(NodeInput::materialize).transpose()?;
    if unmatched_df.is_some() {
        node.output_df = Some(result_df.clone());
    }
    node.split_unmatched_df = unmatched_df;

    Ok(result_df)
}

/// Imperative shell: log the start of node processing for debugging
#[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
fn log_node_processing_start(node: &Node, input_df: &SharedDataFrame) {
    #[cfg(not(target_arch = "wasm32"))]
    use crate::debug::ExecutorDebugger;

    #[cfg(not(target_arch = "wasm32"))]
    ExecutorDebugger::log_node_start(&node.id, &node.name, Some(&**input_df));
}

/// Functional core: compute the new state values for a node after processing.
fn compute_output_hash(output_df: &SharedDataFrame) -> Option<u64> {
    super::orchestrator::cache_hash_or_none(try_hash_dataframe(output_df))
}

struct NodeStateUpdate<'a> {
    current_input_hash: Option<u64>,
    output_hash: Option<u64>,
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
        NodeRuntimeCacheState::clean(
            update
                .current_input_hash
                .filter(|_| update.output_hash.is_some()),
            update.output_hash,
        ),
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
            provenance: Some(super::orchestrator::cache_entry_provenance(
                write.provenance.identity,
                write.provenance.node_idx,
                write.hashes.current_input_hash,
                write.output_hash,
                write.output_df,
            )),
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
    hashes: Option<NodeCacheHashes>,
    output_df: &SharedDataFrame,
    output_hash: Option<u64>,
    cache: &CacheCapability,
    now_utc: DateTime<Utc>,
    provenance: Option<CacheReplayContext<'_>>,
) -> Result<(), ExecutorError> {
    apply_node_state(
        node,
        NodeStateUpdate {
            current_input_hash: hashes.map(|hashes| hashes.current_input_hash),
            output_hash,
            output_df,
        },
    )?;

    if cache.is_enabled() && super::orchestrator::reusable_cache_output_supported(node) {
        if let (Some(hashes), Some(output_hash), Some(provenance)) =
            (hashes, output_hash, provenance)
        {
            store_in_cache(CacheWrite {
                cache,
                node_id: &node.id,
                node_name: &node.name,
                hashes,
                output_hash,
                output_df,
                now_utc,
                provenance,
            });
        }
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
    let join_df = resolve_join_input(pipeline, node, |id| node_outputs.get(id).cloned())?;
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
        crate::InputSource::Node(source_node_id) => node_outputs
            .get(source_node_id.as_str())
            .cloned()
            .ok_or_else(|| {
                missing_input_source_error(MissingNodeSource {
                    source_node_id,
                    node_name: &node.name,
                })
            }),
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

pub(super) fn resolve_join_input(
    pipeline: &Pipeline,
    node: &Node,
    lookup_output: impl Fn(&str) -> Option<SharedDataFrame>,
) -> Result<Option<SharedDataFrame>, ExecutorError> {
    match node
        .join_source
        .as_ref()
        .filter(|_| node.has_enabled_join())
    {
        Some(crate::InputSource::Node(join_id)) => {
            lookup_output(join_id).map(Some).ok_or_else(|| {
                missing_join_source_error(MissingNodeSource {
                    source_node_id: join_id,
                    node_name: &node.name,
                })
            })
        }
        Some(crate::InputSource::NodeUnmatched(join_id)) => {
            let source_node = pipeline.get_node_by_id(join_id).ok_or_else(|| {
                missing_split_source_error(MissingNodeSource {
                    source_node_id: join_id,
                    node_name: &node.name,
                })
            })?;
            source_node
                .split_unmatched_df
                .clone()
                .map(Some)
                .ok_or_else(|| {
                    missing_unmatched_output_error(MissingNodeSource {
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
    debug_assert!(
        args.node_outputs.len() <= args.node_outputs.capacity(),
        "node output map length cannot exceed capacity"
    );

    let primary_hash = super::orchestrator::cache_hash_or_none(try_hash_dataframe(args.input_df));
    let current_input_hash = match (primary_hash, args.join_df) {
        (Some(primary), Some(join)) => {
            super::orchestrator::cache_hash_or_none(try_hash_dataframe(join))
                .map(|join_hash| hash_node_inputs(primary, Some(join_hash)))
        }
        (hash, None) => hash,
        (None, Some(_)) => None,
    };
    let runtime_cache_state = args.node.runtime_cache_state();
    let cache_replay_allowed = super::orchestrator::reusable_cache_output_supported(args.node);
    let mut skip = current_input_hash.and_then(|current_input_hash| {
        compute_skip_decision(SkipDecisionInput {
            is_node_dirty: runtime_cache_state.is_dirty(),
            last_input_hash: runtime_cache_state.last_input_hash(),
            current_input_hash,
            is_last_node: args.is_last_node,
            is_dry_run: args.dry_run,
        })
    });
    if args.is_last_node && args.dry_run {
        skip = Some(SkipReason::DryRunLastNode);
    }
    if !args.skip_unchanged && skip == Some(SkipReason::NotDirtyAndInputUnchanged) {
        skip = None;
    }
    if !cache_replay_allowed && skip == Some(SkipReason::NotDirtyAndInputUnchanged) {
        skip = None;
    }
    if skip == Some(SkipReason::NotDirtyAndInputUnchanged)
        && args
            .node
            .output_df
            .as_ref()
            .is_some_and(|output| try_hash_dataframe(output).is_err())
    {
        skip = None;
    }
    let cache_config_hash = args
        .provenance
        .and_then(|context| context.identity.nodes.get(context.node_idx))
        .and_then(|node| node.fingerprint.hex.get(..16))
        .and_then(|prefix| u64::from_str_radix(prefix, 16).ok());
    let strategy = compute_cache_strategy(
        skip.as_ref(),
        args.cache_enabled
            && cache_replay_allowed
            && current_input_hash.is_some()
            && cache_config_hash.is_some(),
    );
    let exec_ctx = crate::lazy_execution::ExecutionContext {
        node_outputs: Arc::new(args.node_outputs.clone()),
        named_source_keys: Arc::new(Vec::new()),
        now_utc: args.now_utc,
        export_effects: None,
        provider_host: None,
        provider_receipts: None,
        provider_stream_batch_rows: None,
        chunk_index: 0,
        node_index: 0,
    };

    NodeExecutionPlan {
        current_input_hash,
        config_hash: cache_config_hash.unwrap_or_else(|| args.node.config_hash()),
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
    provenance: Option<CacheReplayContext<'_>>,
) -> Result<SharedDataFrame, ExecutorError> {
    match plan.strategy {
        CacheStrategy::UseNodeOutput => {
            use_existing_output(node, plan.skip.as_ref(), inputs.input_df)
        }
        CacheStrategy::CheckCache => {
            execute_with_cache_lookup(node, inputs, plan, cache, now_utc, provenance)
        }
        CacheStrategy::ProcessNode => {
            process_fresh_output(node, inputs, plan, cache, now_utc, provenance)
        }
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
    provenance: Option<CacheReplayContext<'_>>,
) -> Result<SharedDataFrame, ExecutorError> {
    node.execution_state = NodeExecutionState::Running;

    if let Some(output) = load_cached_output(node, plan, cache, now_utc, provenance)? {
        return Ok(output);
    }

    process_fresh_output(node, inputs, plan, cache, now_utc, provenance)
}

fn load_cached_output(
    node: &mut Node,
    plan: &NodeExecutionPlan,
    cache: &CacheCapability,
    now_utc: DateTime<Utc>,
    provenance: Option<CacheReplayContext<'_>>,
) -> Result<Option<SharedDataFrame>, ExecutorError> {
    debug_assert!(
        matches!(plan.strategy, CacheStrategy::CheckCache),
        "cache lookup requires cache-check strategy"
    );

    let Some(current_input_hash) = plan.current_input_hash else {
        return Ok(None);
    };
    let now_secs = u64::try_from(now_utc.timestamp()).map_err(|error| {
        ExecutorError::CacheError(format!("cache timestamp conversion failed: {error}"))
    })?;
    let cached = match cache
        .lookup(&CacheLookupRequest {
            node_id: node.id.to_string(),
            input_hash: current_input_hash,
            config_hash: plan.config_hash,
            now_secs,
        })
        .map_err(|error| ExecutorError::CacheError(error.to_string()))?
    {
        CacheLookupOutcome::Hit(artifact) => artifact,
        CacheLookupOutcome::Miss { .. } | CacheLookupOutcome::Disabled => return Ok(None),
        CacheLookupOutcome::Corrupt { reason } => {
            warn!(node_id = %node.id, %reason, "cache artifact corrupt; re-executing node");
            return Ok(None);
        }
        CacheLookupOutcome::Unavailable { reason } => {
            return Err(ExecutorError::CacheError(reason));
        }
    };
    let CacheArtifact {
        table,
        provenance: actual,
    } = *cached;
    let Some(actual) = actual else {
        warn!(node_id = %node.id, "cache replay rejected because typed artifact provenance is missing");
        return Ok(None);
    };
    let cached = match crate::backend::polars::runtime_table_to_data_frame(table) {
        Ok(dataframe) => dataframe,
        Err(error) => {
            warn!(node_id = %node.id, %error, "cache artifact cannot be decoded; re-executing node");
            return Ok(None);
        }
    };

    let output_hash = match try_hash_dataframe(&cached) {
        Ok(hash) => hash,
        Err(error) => {
            warn!(%error, "cached node output cannot be verified; re-executing node");
            return Ok(None);
        }
    };
    let Some(provenance) = provenance else {
        return Ok(None);
    };
    let expected = super::orchestrator::cache_entry_provenance(
        provenance.identity,
        provenance.node_idx,
        current_input_hash,
        output_hash,
        &cached,
    );
    if let Err(mismatch) = actual.validate_replay(&expected) {
        warn!(node_id = %node.id, %mismatch, "cache replay rejected because typed artifact provenance mismatched");
        return Ok(None);
    }
    let hashes = NodeCacheHashes {
        current_input_hash,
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
    update_node_state(
        node,
        Some(hashes),
        &shared_cached,
        Some(output_hash),
        cache,
        now_utc,
        None,
    )?;
    node.validation_report = Some(crate::validation::ValidationReport::new());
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
    provenance: Option<CacheReplayContext<'_>>,
) -> Result<SharedDataFrame, ExecutorError> {
    node.execution_state = NodeExecutionState::Running;
    let output = apply_node_processing(node, inputs.input_df, inputs.join_df, &plan.exec_ctx)?;
    let output_hash = compute_output_hash(&output);
    update_node_state(
        node,
        plan.current_input_hash
            .map(|current_input_hash| NodeCacheHashes {
                current_input_hash,
                config_hash: plan.config_hash,
            }),
        &output,
        output_hash,
        cache,
        now_utc,
        provenance.filter(|_| plan.strategy == CacheStrategy::CheckCache),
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
        let errors = report.issue_counts().errors;
        if errors > 0 {
            error!("Node {} has {} validation errors", node.name, errors);
            return Err(ExecutorError::ValidationFailed(format!(
                "Node '{}' validation failed with {} errors",
                node.name, errors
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
        provenance,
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
    let provenance = provenance.map(|identity| CacheReplayContext { identity, node_idx });

    let node = &mut pipeline.pipeline[node_idx];
    let plan = build_execution_plan(NodeExecutionPlanArgs {
        node,
        provenance,
        input_df: &inputs.input_df,
        join_df: inputs.join_df.as_ref(),
        skip_unchanged: options.skip_unchanged,
        is_last_node,
        dry_run: options.dry_run,
        cache_enabled: cache.is_enabled(),
        node_outputs,
        now_utc,
    });
    let output_df = execute_node_output(node, inputs, &plan, cache, now_utc, provenance)?;

    track_node_memory(&node.id, &output_df, memory_tracker);
    store_output_dataframe(&node.id, output_df, node_outputs);
    ensure_validation_succeeded(node)
}

// Re-export schema operations for backward compatibility
pub use super::transformations::schema_ops::{
    apply_remove_column_transformation, apply_rename_column_transformation,
    apply_reorder_columns_transformation,
};

#[cfg(test)]
mod tests {
    use super::*;
    use polars::prelude::*;
    use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;

    #[test]
    fn direct_join_requires_digest_for_both_inputs_to_use_cache() {
        let supported = df!("name" => ["alice"]).unwrap().into_shared();
        let mut frame = supported.as_ref().clone();
        let payload = Series::new("payload".into(), &["binary"])
            .row_encode_unordered()
            .unwrap()
            .into_series();
        frame.with_column(payload.into()).unwrap();
        let unsupported = frame.into_shared();
        assert!(try_hash_dataframe(&unsupported).is_err());
        let mut node = Node::new(("join-node").try_into().unwrap(), "Join node");
        node.output_df = Some(supported.clone());
        node.apply_runtime_cache_state(NodeRuntimeCacheState::clean(Some(0), Some(1)))
            .unwrap();
        let node_outputs = HashMap::new();
        let now_utc = DateTime::from_timestamp(1_700_000_000, 0).unwrap();

        for (primary, join) in [(&unsupported, &supported), (&supported, &unsupported)] {
            let plan = build_execution_plan(NodeExecutionPlanArgs {
                node: &node,
                provenance: None,
                input_df: primary,
                join_df: Some(join),
                is_last_node: false,
                dry_run: false,
                cache_enabled: true,
                node_outputs: &node_outputs,
                now_utc,
                skip_unchanged: true,
            });
            assert_eq!(plan.current_input_hash, None);
            assert_eq!(plan.skip, None);
            assert_eq!(plan.strategy, CacheStrategy::ProcessNode);
        }
    }

    #[test]
    fn empty_input_keeps_its_valid_cache_identity() {
        let empty = DataFrame::empty().into_shared();
        let node = Node::new(("empty-node").try_into().unwrap(), "Empty node");
        let mut pipeline = Pipeline::new();
        pipeline.pipeline.push(node);
        let identity = pipeline.try_identity().unwrap();
        let node_outputs = HashMap::new();
        let plan = build_execution_plan(NodeExecutionPlanArgs {
            node: &pipeline.pipeline[0],
            provenance: Some(CacheReplayContext {
                identity: &identity,
                node_idx: 0,
            }),
            input_df: &empty,
            join_df: None,
            is_last_node: true,
            dry_run: false,
            cache_enabled: true,
            node_outputs: &node_outputs,
            now_utc: DateTime::from_timestamp(1_700_000_000, 0).unwrap(),
            skip_unchanged: false,
        });
        assert_eq!(
            plan.current_input_hash,
            Some(try_hash_dataframe(&empty).unwrap())
        );
        assert_eq!(plan.strategy, CacheStrategy::CheckCache);
    }
}
