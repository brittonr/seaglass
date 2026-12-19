//! Unified pipeline execution orchestrator.
//!
//! Single DAG-driven execution loop for every supported policy.
//! Scheduling and sink behavior vary by plan, but node semantics always flow
//! through the same resolver, node processor, and runtime-state store.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use polars::prelude::DataFrame;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use seaglass_dataframe_model::shared_df::{IntoSharedDataFrame, SharedDataFrame};
use tracing::info;

use crate::artifact_provenance::{
    dataframe_schema_provenance, ArtifactProducer, TypedArtifactKind, TypedArtifactProvenance,
    TypedArtifactProvenanceInput,
};
use crate::memory::{estimate_dataframe_memory, NodeMemoryStats};
use crate::node_comparison::{try_hash_dataframe, DataFrameDigestError};
use crate::schema::*;
use seaglass_types::pipeline::fingerprint::PipelineIdentity;

use super::cache_strategy::{get_cache_statistics_at, initialize_cache, initialize_memory_tracker};
use super::frame_digest::FrameDigestMemo;
use super::input_resolver::{
    plan_node_input_resolution, resolve_node_inputs, InputSlot, NodeInputResolutionRequest,
};
use super::materialization::{MaterializationPolicy, NodeInput, NodeOutput};
use super::memory_budget::configured_memory_budget_bytes;
use super::node_execution::{compute_skip_decision, SkipDecisionInput, SkipReason};
use super::planner::ExecutionPlan;
use super::runtime_state::{RuntimeState, RuntimeStateInit};
use super::scheduler::{self, PreparedNodeExecution, ScheduledNodeResult};
use super::{audit_receipt, ExecutionOptions, ExecutionResult, ExecutorError};

const CACHE_REPLAY_DIAGNOSTIC_PREFIX: &str = "cache_replay_rejected";
const CACHE_REPLAY_REASON_MISS_OR_EXPIRED: &str = "miss_or_expired";
const CACHE_REPLAY_REASON_PROVENANCE_MISSING: &str = "provenance_missing";
const CACHE_REPLAY_REASON_PROVENANCE_MISMATCH: &str = "provenance_mismatch";

/// Unified pipeline orchestrator.
pub struct PipelineOrchestrator;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(tigerstyle::ambient_clock, reason = "executor shell timing read")
)]
fn execution_start_time() -> web_time::Instant {
    web_time::Instant::now()
}

struct StoredNodeOutput {
    node_idx: usize,
    input_hash: Option<u64>,
    should_materialize: bool,
    output: NodeOutput,
}

struct PrimaryOutputWrite {
    node_idx: usize,
    input_hash: Option<u64>,
    should_materialize: bool,
    primary: NodeInput,
}

struct SkipCacheRequest {
    node_idx: usize,
    is_dry_run: bool,
    skip_unchanged: bool,
    materialization: MaterializationPolicy,
    input_hash: Option<u64>,
}

impl PipelineOrchestrator {
    /// Execute a pipeline end-to-end using the planner-selected policy set.
    pub fn run(
        pipeline: &mut Pipeline,
        input_data: Option<DataFrame>,
        options: &ExecutionOptions,
    ) -> Result<ExecutionResult, ExecutorError> {
        super::execute_pipeline_with_options(pipeline, input_data, options.clone())
    }

    /// Run every planned group and return the in-memory result.
    ///
    /// The returned `receipt` is a placeholder: callers that hand the result
    /// to consumers build the real receipt with the same `digest_memo` after
    /// sink publication.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::too_many_parameters,
            reason = "internal orchestrator entrypoint threads per-run state without cloning"
        )
    )]
    pub(crate) fn run_with_plan(
        pipeline: &mut Pipeline,
        input_data: Option<DataFrame>,
        options: &ExecutionOptions,
        plan: &ExecutionPlan,
        digest_memo: &FrameDigestMemo,
        export_effects: &Option<Arc<crate::export_effects::ExportEffectLog>>,
        provider_receipts: &Option<Arc<crate::host::first::ProviderReceiptLog>>,
        named_sources: &std::collections::BTreeMap<String, SharedDataFrame>,
        chunk_index: usize,
    ) -> Result<ExecutionResult, ExecutorError> {
        let start_time = execution_start_time();
        let now_utc = options.execution_timestamp.ok_or_else(|| {
            ExecutorError::Configuration(
                "execution_timestamp must be supplied before orchestrator execution".to_string(),
            )
        })?;
        log_execution_start(pipeline, plan);

        let input_df = prepare_input(pipeline, input_data);
        let mut state = initialize_runtime_state(
            pipeline,
            &input_df,
            RuntimeStateRequest {
                options,
                plan,
                digest_memo,
                named_sources,
            },
        )?;

        validate_all_nodes(pipeline)?;
        let named_source_keys = Arc::new(named_sources.keys().cloned().collect::<Vec<_>>());
        execute_all_groups(
            pipeline,
            options,
            plan,
            &mut state,
            now_utc,
            export_effects,
            provider_receipts,
            &named_source_keys,
            chunk_index,
        )?;
        finalize_memory_tracker(&mut state.memory_tracker);

        let final_output = collect_final_output(pipeline, &input_df, &mut state)?;
        build_execution_result(ExecutionResultInput {
            final_output,
            state,
            pipeline,
            plan,
            options,
            start_time,
        })
    }
}

struct RuntimeStateRequest<'a> {
    options: &'a ExecutionOptions,
    plan: &'a ExecutionPlan,
    digest_memo: &'a FrameDigestMemo,
    named_sources: &'a std::collections::BTreeMap<String, SharedDataFrame>,
}

fn log_execution_start(pipeline: &Pipeline, plan: &ExecutionPlan) {
    info!(
        "PipelineOrchestrator: {} nodes, scheduler={:?}, sink={:?}, materialization={:?}",
        pipeline.pipeline.len(),
        plan.scheduler,
        plan.sink,
        plan.materialization
    );
}

fn initialize_runtime_state<'memo>(
    pipeline: &mut Pipeline,
    input_df: &SharedDataFrame,
    request: RuntimeStateRequest<'memo>,
) -> Result<RuntimeState<'memo>, ExecutorError> {
    let RuntimeStateRequest {
        options,
        plan,
        digest_memo,
        named_sources,
    } = request;
    debug_assert!(
        plan.groups.iter().all(|group| !group.node_ids.is_empty()),
        "execution groups must not be empty"
    );

    let cache = if plan.materialization == MaterializationPolicy::Eager {
        initialize_cache(options)?
    } else {
        crate::cache::port::CacheCapability::disabled()
    };

    let mut memory_tracker = initialize_memory_tracker(options.track_memory);
    if let Some(tracker) = memory_tracker.as_mut() {
        tracker.start();
    }

    apply_type_inference_if_enabled(pipeline, input_df, options)?;
    crate::transformation_bridge::try_init_transformations()?;

    let mut state = RuntimeState::new(
        RuntimeStateInit {
            cache,
            memory_tracker,
            memory_budget_bytes: configured_memory_budget_bytes(options)?,
            retained_output_keys: plan.retained_output_keys.clone(),
            initial_input: input_df.clone(),
            digest_memo,
        },
        pipeline,
    );
    for (alias, frame) in named_sources {
        state
            .node_inputs
            .insert(alias.clone(), NodeInput::Materialized(frame.clone()));
        state
            .materialized_outputs
            .insert(alias.clone(), frame.clone());
    }
    Ok(state)
}

fn apply_type_inference_if_enabled(
    pipeline: &mut Pipeline,
    input_df: &SharedDataFrame,
    options: &ExecutionOptions,
) -> Result<(), ExecutorError> {
    if !options.enable_type_inference {
        return Ok(());
    }

    let transforms_before: usize = pipeline
        .pipeline
        .iter()
        .map(|node| node.transformations.len())
        .sum();
    let messages =
        crate::type_inference::apply_type_inference(pipeline, input_df, options.verbose)?;
    if options.verbose {
        for msg in &messages {
            info!("Type inference: {}", msg);
        }
    } else {
        // Coercions change output dtypes, so say that they happened and how to
        // see the details instead of staying silent. Diagnostics are only built
        // in verbose mode, so count the inserted conversions instead.
        let transforms_after: usize = pipeline
            .pipeline
            .iter()
            .map(|node| node.transformations.len())
            .sum();
        let conversions = transforms_after.saturating_sub(transforms_before);
        if conversions > 0 {
            info!("Type inference applied {conversions} conversion(s); pass --verbose for details");
        }
    }

    Ok(())
}

fn validate_all_nodes(pipeline: &Pipeline) -> Result<(), ExecutorError> {
    let mut available_node_ids: Vec<String> = pipeline
        .pipeline
        .iter()
        .map(|node| node.id.to_string())
        .collect();
    available_node_ids.extend(pipeline.io.source_endpoints().keys().cloned());

    for node in &pipeline.pipeline {
        super::validate_node_input_source(node, &available_node_ids)?;
    }

    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::too_many_parameters,
        reason = "orchestrator group loop threads shared runtime state without cloning"
    )
)]
fn execute_all_groups(
    pipeline: &mut Pipeline,
    options: &ExecutionOptions,
    plan: &ExecutionPlan,
    state: &mut RuntimeState,
    now_utc: DateTime<Utc>,
    export_effects: &Option<Arc<crate::export_effects::ExportEffectLog>>,
    provider_receipts: &Option<Arc<crate::host::first::ProviderReceiptLog>>,
    named_source_keys: &Arc<Vec<String>>,
    chunk_index: usize,
) -> Result<(), ExecutorError> {
    for group in &plan.groups {
        execute_group(
            pipeline,
            group,
            options,
            plan,
            state,
            now_utc,
            export_effects,
            provider_receipts,
            named_source_keys,
            chunk_index,
        )?;
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::too_many_parameters,
        reason = "orchestrator group shell threads shared runtime state without cloning large executor state"
    )
)]
fn execute_group(
    pipeline: &mut Pipeline,
    group: &crate::dag::NodeGroup,
    options: &ExecutionOptions,
    plan: &ExecutionPlan,
    state: &mut RuntimeState,
    now_utc: DateTime<Utc>,
    export_effects: &Option<Arc<crate::export_effects::ExportEffectLog>>,
    provider_receipts: &Option<Arc<crate::host::first::ProviderReceiptLog>>,
    named_source_keys: &Arc<Vec<String>>,
    chunk_index: usize,
) -> Result<(), ExecutorError> {
    let mut prepared = Vec::with_capacity(group.node_ids.len());
    let validation_policy = super::validation::validation_execution_policy(&pipeline.validation)?;
    // Clone the materialized outputs once per group; every prepared node shares this Arc.
    let shared_context_outputs = Arc::new(state.materialized_outputs.clone());
    debug_assert!(
        Arc::strong_count(&shared_context_outputs) == 1,
        "group context should start with a single Arc owner"
    );

    for node_id in &group.node_ids {
        let public_node_idx = pipeline.find_node_index(node_id).ok_or_else(|| {
            ExecutorError::NodeDependency(format!("Node '{node_id}' not found in pipeline"))
        })?;
        let node_idx = usize::try_from(public_node_idx).map_err(|_| {
            ExecutorError::NodeDependency(format!(
                "Node index {public_node_idx} for '{node_id}' does not fit usize"
            ))
        })?;
        let is_join_source = state.join_source_targets.contains(node_id);
        let (primary, join) = resolve_node_inputs(
            &pipeline.pipeline[node_idx],
            &state.node_inputs,
            &state.initial_node_input,
        )?;
        let input_plan = plan_node_input_resolution(NodeInputResolutionRequest {
            node_name: &pipeline.pipeline[node_idx].name,
            primary_source: &pipeline.pipeline[node_idx].input_source,
            join_source: pipeline.pipeline[node_idx]
                .join_source
                .as_ref()
                .filter(|_| pipeline.pipeline[node_idx].has_enabled_join()),
        });
        let input_hash = input_hash_for_plan(
            plan.materialization,
            &primary,
            (input_plan.primary == InputSlot::Initial).then_some(&state.initial_input),
            state.digest_memo,
        )?;
        let input_hash = match (input_hash, join.as_ref()) {
            (Some(primary_hash), Some(join_input)) => input_hash_for_plan(
                plan.materialization,
                join_input,
                (input_plan.join == Some(InputSlot::Initial)).then_some(&state.initial_input),
                state.digest_memo,
            )?
            .map(|join_hash| {
                super::node_execution::hash_node_inputs(primary_hash, Some(join_hash))
            }),
            (hash, None) => hash,
            (None, Some(_)) => None,
        };

        if try_skip_cached_node(
            pipeline,
            state,
            now_utc,
            SkipCacheRequest {
                node_idx,
                skip_unchanged: options.skip_unchanged,
                is_dry_run: options.dry_run,
                materialization: plan.materialization,
                input_hash,
            },
        )? {
            continue;
        }

        prepared.push(PreparedNodeExecution {
            node_idx,
            node_id: node_id.clone(),
            input_hash,
            node: pipeline.pipeline[node_idx].clone(),
            primary,
            join,
            context_outputs: Arc::clone(&shared_context_outputs),
            named_source_keys: Arc::clone(named_source_keys),
            now_utc,
            validation_policy,
            export_effects: export_effects.clone(),
            provider_host: options.provider_host.clone(),
            provider_receipts: provider_receipts.clone(),
            provider_stream_batch_rows: super::provider_stream_batch_rows(options),
            chunk_index,
            is_join_source,
        });
    }

    let results = scheduler::execute_group(plan.scheduler, prepared)?;
    for result in results {
        apply_scheduled_result(pipeline, plan, state, result, now_utc)?;
    }

    Ok(())
}

fn input_hash_for_plan(
    materialization: MaterializationPolicy,
    input: &NodeInput,
    initial_input: Option<&SharedDataFrame>,
    digest_memo: &FrameDigestMemo,
) -> Result<Option<u64>, ExecutorError> {
    if materialization != MaterializationPolicy::Eager {
        return Ok(None);
    }
    // The initial node input is a lazy wrapper over the original frame, so the
    // original frame has identical content and needs no collect.
    if let Some(initial_input) = initial_input {
        return Ok(cache_hash_or_none(digest_memo.cache_hash(initial_input)));
    }
    hash_resolved_input(input, digest_memo)
}

fn execution_cache_timestamp_secs(now_utc: DateTime<Utc>) -> Result<u64, ExecutorError> {
    // The negative value is the only way this conversion fails, so the message names the rule
    // the docs state rather than the integer-conversion detail operators cannot act on.
    u64::try_from(now_utc.timestamp()).map_err(|_negative_epoch_seconds| {
        ExecutorError::Configuration(
            "execution_timestamp must be at or after the Unix epoch for deterministic cache replay"
                .to_string(),
        )
    })
}

pub(super) fn cache_hash_or_none(hash: Result<u64, DataFrameDigestError>) -> Option<u64> {
    match hash {
        Ok(hash) => Some(hash),
        Err(error) => {
            tracing::warn!(%error, "DataFrame is not eligible for Eager cache reuse");
            None
        }
    }
}

fn hash_resolved_input(
    input: &NodeInput,
    digest_memo: &FrameDigestMemo,
) -> Result<Option<u64>, ExecutorError> {
    match input {
        NodeInput::Materialized(df) => Ok(cache_hash_or_none(digest_memo.cache_hash(df))),
        NodeInput::Lazy(lazy) => {
            // Not memoized: the collected frame is temporary and must not be
            // retained by the memo for the rest of the execution.
            let materialized = lazy.clone().collect_in_memory().map_err(|error| {
                ExecutorError::TransformationFailed(format!(
                    "Failed to materialize node input for hashing: {error}"
                ))
            })?;
            Ok(cache_hash_or_none(try_hash_dataframe(&materialized)))
        }
    }
}

fn node_behavior_cache_key(pipeline: &Pipeline, node_idx: usize) -> Result<u64, ExecutorError> {
    debug_assert!(
        node_idx < pipeline.pipeline.len(),
        "node behavior cache key index must be within pipeline bounds"
    );
    let node_identity = pipeline.node_identity(&pipeline.pipeline[node_idx].id);
    let prefix = node_identity.hex.get(..16).ok_or_else(|| {
        ExecutorError::InvalidState("node behavior digest was shorter than 64 bits".to_string())
    })?;
    u64::from_str_radix(prefix, 16).map_err(|error| {
        ExecutorError::InvalidState(format!("node behavior digest was not hexadecimal: {error}"))
    })
}

/// The cache stores only a node's primary output frame, and its input key hashes only the
/// primary and join inputs: SQL `additional_tables` and mapping-file bytes are not in it.
pub(super) fn reusable_cache_output_supported(node: &Node) -> bool {
    node.validations.is_empty()
        && !node.has_enabled_conditional_split()
        && !seaglass_command_model::execution::node_has_export_or_file_mapping_dependency(node)
        && !seaglass_command_model::execution::node_reads_clock(node)
        && !node.transformations.iter().any(|transformation| {
            transformation.enabled
                && (transformation.type_name.as_str()
                    == seaglass_kernel::pipeline::PROVIDER_TRANSFORM_TYPE_NAME
                    || (transformation.type_name
                        == seaglass_types::parsed::TransformationType::SqlQuery
                        && transformation.params.as_ref().is_some_and(|params| {
                            params.get("additional_tables").is_some_and(|tables| {
                                let tables = tables.trim();
                                !tables.is_empty() && tables != "{}"
                            })
                        })))
        })
}

fn node_runtime_state_error(error: NodeRuntimeStateError) -> ExecutorError {
    ExecutorError::InvalidState(format!("node runtime cache state failure: {error}"))
}

fn apply_runtime_cache_state(
    node: &mut Node,
    state: NodeRuntimeCacheState,
) -> Result<(), ExecutorError> {
    node.apply_runtime_cache_state(state)
        .map_err(node_runtime_state_error)
}

fn enforce_memory_budget(
    state: &mut RuntimeState,
    output: &SharedDataFrame,
) -> Result<(), ExecutorError> {
    let Some(limit_bytes) = state.memory_budget_bytes else {
        return Ok(());
    };

    let output_bytes = estimate_dataframe_memory(output.as_ref());
    let requested_bytes = state.retained_memory_bytes.saturating_add(output_bytes);
    if requested_bytes > limit_bytes {
        return Err(ExecutorError::MemoryBudgetExceeded {
            requested_bytes,
            limit_bytes,
        });
    }

    state.retained_memory_bytes = requested_bytes;
    Ok(())
}

fn restore_cached_node_output(
    pipeline: &mut Pipeline,
    node_idx: usize,
    state: &mut RuntimeState,
    input_hash: u64,
    output_hash: u64,
    cached_output: SharedDataFrame,
) -> Result<(), ExecutorError> {
    debug_assert!(
        node_idx < pipeline.pipeline.len(),
        "cached node index must be within pipeline bounds"
    );

    enforce_memory_budget(state, &cached_output)?;

    let node_id = pipeline.pipeline[node_idx].id.to_string();
    let is_primary_retained = should_retain_primary(state, pipeline, node_idx, &node_id);
    if is_primary_retained {
        state.node_inputs.insert(
            node_id.clone(),
            NodeInput::Materialized(cached_output.clone()),
        );
        state
            .materialized_outputs
            .insert(node_id.clone(), cached_output.clone());
    }

    let node = &mut pipeline.pipeline[node_idx];
    apply_runtime_cache_state(
        node,
        NodeRuntimeCacheState::cached(CacheHashes {
            input_hash,
            output_hash,
        }),
    )?;
    // Cached output contains rows, not a validation report. Cache eligibility
    // requires no rules, so a report from an earlier validated run is obsolete.
    node.validation_report = Some(crate::validation::ValidationReport::new());
    node.output_df = Some(cached_output.clone());
    node.split_unmatched_df = None;
    node.execution_state = NodeExecutionState::Cached;

    record_node_memory_stats(
        &mut state.memory_tracker,
        &node_id,
        Some(&cached_output),
        Duration::ZERO,
    );
    Ok(())
}

fn try_skip_cached_node(
    pipeline: &mut Pipeline,
    state: &mut RuntimeState,
    now_utc: DateTime<Utc>,
    request: SkipCacheRequest,
) -> Result<bool, ExecutorError> {
    debug_assert!(
        request.node_idx < pipeline.pipeline.len(),
        "skip-cache node index must be within pipeline bounds"
    );

    if request.materialization != MaterializationPolicy::Eager {
        debug_assert!(
            request.input_hash.is_none(),
            "non-eager execution must not hash inputs"
        );
        return Ok(false);
    }

    let node_idx = request.node_idx;
    let Some(input_hash) = request.input_hash else {
        // An unhashable input has no cache identity; execute it normally.
        return Ok(false);
    };

    if !request.skip_unchanged && !state.cache.is_enabled() {
        return Ok(false);
    }

    let node = &pipeline.pipeline[node_idx];
    let can_reuse_output = reusable_cache_output_supported(node);
    if request.skip_unchanged && can_reuse_output {
        let runtime_cache_state = node.runtime_cache_state();
        let skip = compute_skip_decision(SkipDecisionInput {
            is_node_dirty: runtime_cache_state.is_dirty(),
            last_input_hash: runtime_cache_state.last_input_hash(),
            current_input_hash: input_hash,
            is_last_node: node_idx == pipeline.pipeline.len().saturating_sub(1),
            is_dry_run: request.is_dry_run,
        });
        if skip == Some(SkipReason::NotDirtyAndInputUnchanged) {
            let Some(cached_output) = node.output_df.clone() else {
                return Ok(false);
            };
            let output_hash = match state.digest_memo.cache_hash(&cached_output) {
                Ok(hash) => hash,
                Err(error) => {
                    tracing::warn!(
                        %error,
                        "cached node output cannot be verified; re-executing node"
                    );
                    return Ok(false);
                }
            };
            node.validate_cache_replay_state()
                .map_err(node_runtime_state_error)?;
            // Input identity alone cannot authorize reuse: callers may replace
            // the saved frame without changing the node's dirty bit.
            if runtime_cache_state.last_output_hash() != Some(output_hash) {
                return Ok(false);
            }
            restore_cached_node_output(
                pipeline,
                node_idx,
                state,
                input_hash,
                output_hash,
                cached_output,
            )?;
            return Ok(true);
        }
    }

    if !state.cache.is_enabled() || !can_reuse_output {
        return Ok(false);
    }
    let cache_timestamp_secs = execution_cache_timestamp_secs(now_utc)?;
    let node_id = node.id.to_string();
    let config_hash = node_behavior_cache_key(pipeline, node_idx)?;
    let cached_output = match state
        .cache
        .lookup(&crate::cache::port::CacheLookupRequest {
            node_id: node_id.clone(),
            input_hash,
            config_hash,
            now_secs: cache_timestamp_secs,
        })
        .map_err(|error| ExecutorError::CacheError(error.to_string()))?
    {
        // A lookup hit is only a hit once its provenance validates and the output is
        // restored; a rejected entry is the cache miss `docs/cache-replay-provenance.md`
        // describes, so the counters are updated on those paths instead.
        crate::cache::port::CacheLookupOutcome::Hit(artifact) => artifact,
        crate::cache::port::CacheLookupOutcome::Miss { .. }
        | crate::cache::port::CacheLookupOutcome::Disabled => {
            state.cache_misses = state.cache_misses.saturating_add(1);
            record_cache_replay_diagnostic(
                state,
                &node_id,
                CACHE_REPLAY_REASON_MISS_OR_EXPIRED,
                None,
            );
            return Ok(false);
        }
        crate::cache::port::CacheLookupOutcome::Corrupt { reason }
        | crate::cache::port::CacheLookupOutcome::Unavailable { reason } => {
            state.cache_misses = state.cache_misses.saturating_add(1);
            state.diagnostics.push(format!(
                "{CACHE_REPLAY_DIAGNOSTIC_PREFIX}:node={node_id}:reason={reason}"
            ));
            return Ok(false);
        }
    };
    let cached_dataframe = crate::backend::polars::runtime_table_to_data_frame(cached_output.table)
        .map_err(|error| ExecutorError::CacheError(error.to_string()))?
        .into_shared();
    let Some(output_hash) = cache_hash_or_none(state.digest_memo.cache_hash(&cached_dataframe))
    else {
        state.cache_misses = state.cache_misses.saturating_add(1);
        record_cache_replay_diagnostic(state, &node_id, "output_digest_unavailable", None);
        return Ok(false);
    };
    let expected_provenance = cache_entry_provenance(
        &pipeline.identity(),
        node_idx,
        input_hash,
        output_hash,
        &cached_dataframe,
    );
    let Some(actual_provenance) = cached_output.provenance.as_ref() else {
        tracing::warn!(
            node_id = %node_id,
            "cache replay rejected because typed artifact provenance is missing"
        );
        state.cache_misses = state.cache_misses.saturating_add(1);
        record_cache_replay_diagnostic(
            state,
            &node_id,
            CACHE_REPLAY_REASON_PROVENANCE_MISSING,
            None,
        );
        return Ok(false);
    };
    if let Err(mismatch) = actual_provenance.validate_replay(&expected_provenance) {
        tracing::warn!(
            node_id = %node_id,
            mismatch = %mismatch,
            "cache replay rejected because typed artifact provenance mismatched"
        );
        state.cache_misses = state.cache_misses.saturating_add(1);
        record_cache_replay_diagnostic(
            state,
            &node_id,
            CACHE_REPLAY_REASON_PROVENANCE_MISMATCH,
            Some(mismatch.field),
        );
        return Ok(false);
    }

    restore_cached_node_output(
        pipeline,
        node_idx,
        state,
        input_hash,
        output_hash,
        cached_dataframe,
    )?;
    state.cache_hits = state.cache_hits.saturating_add(1);
    Ok(true)
}

fn record_cache_replay_diagnostic(
    state: &mut RuntimeState,
    node_id: &str,
    reason: &str,
    provenance_field: Option<&str>,
) {
    let base = format!("{CACHE_REPLAY_DIAGNOSTIC_PREFIX}:node={node_id}:reason={reason}");
    let diagnostic = provenance_field
        .map(|field| format!("{base}:field={field}"))
        .unwrap_or(base);
    state.diagnostics.push(diagnostic);
}

fn apply_scheduled_result(
    pipeline: &mut Pipeline,
    plan: &ExecutionPlan,
    state: &mut RuntimeState,
    result: ScheduledNodeResult,
    now_utc: DateTime<Utc>,
) -> Result<(), ExecutorError> {
    debug_assert!(
        result.node_idx < pipeline.pipeline.len(),
        "scheduled node index must be within pipeline bounds"
    );
    debug_assert_ne!(
        result.node_id.len(),
        0,
        "scheduled node id must not be empty"
    );

    let should_materialize = plan
        .materialization
        .should_materialize(&pipeline.pipeline[result.node_idx], result.is_join_source)
        || plan.forces_materialization(&result.node_id);
    let node_idx = result.node_idx;
    let node_id = result.node_id.clone();
    let input_hash = result.input_hash;
    let processing_time = result.processing_time;

    let materialized_df = store_node_output(
        pipeline,
        state,
        StoredNodeOutput {
            node_idx,
            input_hash,
            should_materialize,
            output: result.output,
        },
    )?;

    store_node_cache_entry(
        pipeline,
        node_idx,
        state,
        input_hash,
        &materialized_df,
        now_utc,
    )?;
    record_node_memory_stats(
        &mut state.memory_tracker,
        &node_id,
        materialized_df.as_ref(),
        processing_time,
    );
    Ok(())
}

fn store_node_output(
    pipeline: &mut Pipeline,
    state: &mut RuntimeState,
    stored_output: StoredNodeOutput,
) -> Result<Option<SharedDataFrame>, ExecutorError> {
    debug_assert!(
        stored_output.node_idx < pipeline.pipeline.len(),
        "stored output node index must be within pipeline bounds"
    );

    let StoredNodeOutput {
        node_idx,
        input_hash,
        should_materialize,
        output,
    } = stored_output;
    let NodeOutput {
        primary,
        unmatched,
        validation_report,
        rejected_rows,
    } = output;

    pipeline.pipeline[node_idx].validation_report = Some(validation_report);
    if let Some(rejected) = rejected_rows {
        let rejected_node_id = pipeline.pipeline[node_idx].id.to_string();
        state.rejected_rows.push((rejected_node_id, rejected));
    }
    let materialized_df = store_primary_output(
        pipeline,
        state,
        PrimaryOutputWrite {
            node_idx,
            input_hash,
            should_materialize,
            primary,
        },
    )?;
    store_unmatched_output(pipeline, node_idx, unmatched, should_materialize, state)?;
    Ok(materialized_df)
}

/// Say which node's output was being collected when a lazy plan failed. The
/// failing expression may belong to any step of that node or an upstream one.
fn with_collect_context(error: ExecutorError, node_id: &str) -> ExecutorError {
    match error {
        ExecutorError::TransformationFailed(message) => {
            ExecutorError::TransformationFailed(format!(
                "while collecting node '{}' output: {message}",
                node_id.escape_debug()
            ))
        }
        other => other,
    }
}

fn store_primary_output(
    pipeline: &mut Pipeline,
    state: &mut RuntimeState,
    write: PrimaryOutputWrite,
) -> Result<Option<SharedDataFrame>, ExecutorError> {
    debug_assert!(
        write.node_idx < pipeline.pipeline.len(),
        "primary output node index must be within pipeline bounds"
    );

    let node_id = pipeline.pipeline[write.node_idx].id.to_string();
    let is_primary_retained = should_retain_primary(state, pipeline, write.node_idx, &node_id);

    if write.should_materialize || write.primary.is_materialized() {
        let df = write
            .primary
            .materialize()
            .map_err(|error| with_collect_context(error, &node_id))?;
        enforce_memory_budget(state, &df)?;
        let output_hash = cache_hash_or_none(state.digest_memo.cache_hash(&df));
        if is_primary_retained {
            state
                .materialized_outputs
                .insert(node_id.clone(), df.clone());
            state
                .node_inputs
                .insert(node_id.clone(), NodeInput::Materialized(df.clone()));
        }
        let node = &mut pipeline.pipeline[write.node_idx];
        apply_runtime_cache_state(
            node,
            NodeRuntimeCacheState::clean(
                write.input_hash.filter(|_| output_hash.is_some()),
                output_hash,
            ),
        )?;
        node.output_df = Some(df.clone());
        node.execution_state = NodeExecutionState::Completed;
        return Ok(Some(df));
    }

    if is_primary_retained {
        state
            .node_inputs
            .insert(node_id, NodeInput::Lazy(write.primary.to_lazy()));
    }
    let node = &mut pipeline.pipeline[write.node_idx];
    apply_runtime_cache_state(node, NodeRuntimeCacheState::deferred_clean())?;
    node.output_df = None;
    node.execution_state = NodeExecutionState::Completed;
    Ok(None)
}

fn store_unmatched_output(
    pipeline: &mut Pipeline,
    node_idx: usize,
    unmatched: Option<NodeInput>,
    should_materialize: bool,
    state: &mut RuntimeState,
) -> Result<(), ExecutorError> {
    debug_assert!(
        node_idx < pipeline.pipeline.len(),
        "unmatched output node index must be within pipeline bounds"
    );
    pipeline.pipeline[node_idx].split_unmatched_df = None;

    let Some(unmatched) = unmatched else {
        return Ok(());
    };

    let unmatched_key = format!("{}:unmatched", pipeline.pipeline[node_idx].id);
    let is_unmatched_retained = state.retained_output_keys.contains(&unmatched_key);

    if unmatched.is_materialized() || should_materialize {
        let df = unmatched.materialize()?;
        enforce_memory_budget(state, &df)?;
        if is_unmatched_retained {
            state
                .materialized_outputs
                .insert(unmatched_key.clone(), df.clone());
            state
                .node_inputs
                .insert(unmatched_key, NodeInput::Materialized(df.clone()));
        }
        pipeline.pipeline[node_idx].split_unmatched_df = Some(df);
        return Ok(());
    }

    if is_unmatched_retained {
        state
            .node_inputs
            .insert(unmatched_key, NodeInput::Lazy(unmatched.to_lazy()));
    }
    Ok(())
}

fn should_retain_primary(
    state: &RuntimeState,
    pipeline: &Pipeline,
    node_idx: usize,
    node_id: &str,
) -> bool {
    debug_assert!(
        node_idx < pipeline.pipeline.len(),
        "primary retention node index must be within pipeline bounds"
    );
    if node_idx < pipeline.pipeline.len() {
        debug_assert_eq!(
            pipeline.pipeline[node_idx].id.as_str(),
            node_id,
            "primary retention node id must match pipeline node"
        );
    }

    let last_node_idx = pipeline.pipeline.len().saturating_sub(1);
    state.retained_output_keys.contains(node_id) || node_idx == last_node_idx
}

fn store_node_cache_entry(
    pipeline: &Pipeline,
    node_idx: usize,
    state: &mut RuntimeState,
    input_hash: Option<u64>,
    materialized_df: &Option<SharedDataFrame>,
    now_utc: DateTime<Utc>,
) -> Result<(), ExecutorError> {
    debug_assert!(
        node_idx < pipeline.pipeline.len(),
        "cache-entry node index must be within pipeline bounds"
    );

    if !state.cache.is_enabled() {
        return Ok(());
    }
    let Some(input_hash) = input_hash else {
        return Ok(());
    };

    let Some(df) = materialized_df.as_ref() else {
        return Ok(());
    };
    let node = &pipeline.pipeline[node_idx];
    if !reusable_cache_output_supported(node) {
        return Ok(());
    }

    // The fresh materialization already computed this digest and cleared both
    // replay hashes when the output could not be canonically encoded.
    let Some(output_hash) = node.runtime_cache_state().last_output_hash() else {
        return Ok(());
    };
    debug_assert_eq!(
        node.runtime_cache_state().last_input_hash(),
        Some(input_hash)
    );
    let cache_timestamp_secs = execution_cache_timestamp_secs(now_utc)?;
    let node_id = node.id.as_str();
    let config_hash = node_behavior_cache_key(pipeline, node_idx)?;
    let provenance =
        cache_entry_provenance(&pipeline.identity(), node_idx, input_hash, output_hash, df);

    let table = crate::backend::polars::data_frame_to_runtime_table(df)
        .map_err(|error| ExecutorError::CacheError(error.to_string()))?;
    state
        .cache
        .write(crate::cache::port::CacheWriteRequest {
            node_id: node_id.to_string(),
            input_hash,
            config_hash,
            output_hash,
            now_secs: cache_timestamp_secs,
            artifact: crate::cache::port::CacheArtifact {
                table,
                provenance: Some(provenance),
            },
        })
        .map(|_| ())
        .map_err(|error| {
            ExecutorError::CacheError(format!(
                "failed to cache output for node '{node_id}': {error}"
            ))
        })
}

pub(super) fn cache_entry_provenance(
    identity: &PipelineIdentity,
    node_idx: usize,
    input_hash: u64,
    output_hash: u64,
    dataframe: &DataFrame,
) -> TypedArtifactProvenance {
    let node_fingerprint = &identity.nodes[node_idx].fingerprint;
    TypedArtifactProvenance::new(TypedArtifactProvenanceInput {
        kind: TypedArtifactKind::CacheEntry,
        pipeline_fingerprint: &identity.pipeline,
        node_fingerprint: Some(node_fingerprint),
        input_hash,
        output_hash: Some(output_hash),
        schema: dataframe_schema_provenance(dataframe),
        report_type: None,
        execution_options_fingerprint: &identity.execution_options,
        producer: ArtifactProducer::seaglass_pipeline(),
    })
}

fn record_node_memory_stats(
    memory_tracker: &mut Option<crate::memory::PipelineMemoryTracker>,
    node_id: &str,
    materialized_df: Option<&SharedDataFrame>,
    processing_time: Duration,
) {
    let Some(tracker) = memory_tracker.as_mut() else {
        return;
    };

    let stats = if let Some(df) = materialized_df {
        NodeMemoryStats::from_dataframe(df.as_ref(), processing_time)
    } else {
        NodeMemoryStats {
            processing_time,
            ..Default::default()
        }
    };
    tracker.node_stats.insert(node_id.to_string(), stats);
}

fn finalize_memory_tracker(memory_tracker: &mut Option<crate::memory::PipelineMemoryTracker>) {
    if let Some(tracker) = memory_tracker.as_mut() {
        tracker.finish();
        tracing::info!("{}", tracker.report());
    }
}

fn collect_final_output(
    pipeline: &Pipeline,
    input_df: &SharedDataFrame,
    state: &mut RuntimeState,
) -> Result<SharedDataFrame, ExecutorError> {
    debug_assert_eq!(
        input_df.height(),
        input_df.as_ref().height(),
        "shared input height must match underlying dataframe height"
    );

    let Some(last_node_id) = pipeline.pipeline.last().map(|node| node.id.as_str()) else {
        return Ok(input_df.clone());
    };

    if let Some(df) = state.materialized_outputs.get(last_node_id) {
        return Ok(df.clone());
    }

    if let Some(node_input) = state.node_inputs.remove(last_node_id) {
        let df = node_input
            .materialize()
            .map_err(|error| with_collect_context(error, last_node_id))?;
        enforce_memory_budget(state, &df)?;
        return Ok(df);
    }

    if let Some(df) = pipeline
        .pipeline
        .last()
        .and_then(|node| node.output_df.clone())
    {
        return Ok(df);
    }

    Ok(input_df.clone())
}

struct ExecutionResultInput<'a> {
    final_output: SharedDataFrame,
    state: RuntimeState<'a>,
    pipeline: &'a Pipeline,
    plan: &'a ExecutionPlan,
    options: &'a ExecutionOptions,
    start_time: web_time::Instant,
}

fn build_execution_result(
    input: ExecutionResultInput<'_>,
) -> Result<ExecutionResult, ExecutorError> {
    let final_output = input.final_output;
    let state = input.state;
    let pipeline = input.pipeline;
    let plan = input.plan;
    let options = input.options;
    let start_time = input.start_time;
    debug_assert_eq!(
        final_output.height(),
        final_output.as_ref().height(),
        "shared final output height must match underlying dataframe height"
    );

    let mut cache_stats = if state.cache.is_enabled()
        && pipeline
            .pipeline
            .iter()
            .any(reusable_cache_output_supported)
    {
        let timestamp = options.execution_timestamp.ok_or_else(|| {
            ExecutorError::Configuration(
                "execution_timestamp must be supplied before result construction".to_string(),
            )
        })?;
        get_cache_statistics_at(&state.cache, execution_cache_timestamp_secs(timestamp)?)?
    } else {
        None
    };
    if let Some(stats) = cache_stats.as_mut() {
        stats.cache_hits = state.cache_hits;
        stats.cache_misses = state.cache_misses;
    }
    let elapsed = start_time.elapsed();
    let cache_hits = cache_stats
        .as_ref()
        .map(|stats| stats.cache_hits)
        .unwrap_or(0);
    let cache_misses = cache_stats
        .as_ref()
        .map(|stats| stats.cache_misses)
        .unwrap_or(0);

    Ok(ExecutionResult {
        output: final_output.clone(),
        output_contract: super::ExecutionOutputContract::full_table(),
        output_df: final_output,
        memory_stats: state.memory_tracker,
        cache_stats,
        execution_time: elapsed.as_millis(),
        memory_usage: None,
        nodes_executed: pipeline.pipeline.len(),
        errors: state.diagnostics,
        cache_hits,
        cache_misses,
        plan_outcome: plan.outcome.clone(),
        receipt: audit_receipt::empty_execution_receipt(),
        provider_receipts: Vec::new(),
        decision_report: super::decision_report::ExecutionDecisionReport::default(),
        rejected_rows: state.rejected_rows,
    })
}

/// Prepare input DataFrame: use provided data or pipeline's existing original_df.
fn prepare_input(pipeline: &mut Pipeline, input_data: Option<DataFrame>) -> SharedDataFrame {
    match input_data {
        Some(df) => {
            let shared = df.into_shared();
            pipeline.original_df = shared.clone();
            shared
        }
        None => pipeline.original_df.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use polars::prelude::*;

    #[test]
    fn non_eager_input_hash_skips_lazy_materialization() {
        let df = df!("value" => [1i64]).unwrap();
        let input = NodeInput::Lazy(df.lazy().select([col("missing_column")]));

        let hash = input_hash_for_plan(
            MaterializationPolicy::Checkpoint,
            &input,
            None,
            &FrameDigestMemo::new(),
        )
        .expect("non-eager plans should not materialize lazy input for hashing");

        assert!(hash.is_none());
    }

    #[test]
    fn execution_cache_timestamp_uses_supplied_execution_timestamp() {
        let timestamp = Utc
            .with_ymd_and_hms(2026, 5, 19, 1, 23, 45)
            .single()
            .expect("fixed timestamp should be valid");

        let cache_timestamp = execution_cache_timestamp_secs(timestamp)
            .expect("post-epoch execution timestamp should convert");

        assert_eq!(cache_timestamp, 1_779_153_825);
    }

    #[test]
    fn execution_cache_timestamp_rejects_pre_epoch_timestamps() {
        let timestamp = Utc
            .with_ymd_and_hms(1969, 12, 31, 23, 59, 59)
            .single()
            .expect("fixed timestamp should be valid");

        let error = execution_cache_timestamp_secs(timestamp)
            .expect_err("pre-epoch execution timestamp should fail closed");

        assert_eq!(
            error.to_string(),
            "Configuration error: execution_timestamp must be at or after the Unix epoch for deterministic cache replay"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn unhashable_output_is_not_written_to_cache_with_a_valid_input_key() {
        let directory = tempfile::tempdir().expect("cache directory");
        let adapter = crate::cache::NativeCacheAdapter::new(crate::cache::CacheConfig {
            cache_dir: directory.path().join("cache"),
            max_size_mb: 16,
            expiration_seconds: 3_600,
            compress: false,
        })
        .expect("native cache");
        let mut pipeline = Pipeline::new();
        pipeline.pipeline.push(Node::new(
            ("cache-node").try_into().expect("valid node ID"),
            "Cache node",
        ));
        let input = df!("name" => ["alice"]).unwrap().into_shared();
        let input_hash = try_hash_dataframe(&input).expect("supported input cache hash");
        let mut output = input.as_ref().clone();
        let payload = Series::new("payload".into(), &["first"])
            .row_encode_unordered()
            .expect("binary offset encoding")
            .into_series();
        output.with_column(payload.into()).expect("payload column");
        let output = output.into_shared();
        assert!(crate::node_comparison::dataframe_content_digest(output.as_ref()).is_err());

        let memo = FrameDigestMemo::new();
        let mut state = RuntimeState::new(
            RuntimeStateInit {
                cache: crate::cache::port::CacheCapability::enabled(adapter),
                memory_tracker: None,
                memory_budget_bytes: None,
                retained_output_keys: Default::default(),
                initial_input: input,
                digest_memo: &memo,
            },
            &pipeline,
        );
        let now = Utc
            .with_ymd_and_hms(2026, 5, 19, 1, 23, 45)
            .single()
            .unwrap();
        let materialized = store_primary_output(
            &mut pipeline,
            &mut state,
            PrimaryOutputWrite {
                node_idx: 0,
                input_hash: Some(input_hash),
                should_materialize: true,
                primary: NodeInput::Materialized(output),
            },
        )
        .expect("unhashable output still materializes");
        assert_eq!(
            pipeline.pipeline[0].runtime_cache_state().last_input_hash(),
            None
        );
        assert_eq!(
            pipeline.pipeline[0]
                .runtime_cache_state()
                .last_output_hash(),
            None
        );
        store_node_cache_entry(
            &pipeline,
            0,
            &mut state,
            Some(input_hash),
            &materialized,
            now,
        )
        .expect("unhashable output must bypass cache write");
        let stats = state
            .cache
            .stats(execution_cache_timestamp_secs(now).unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(stats.entry_count, 0);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn unchanged_export_node_must_recheck_sink_instead_of_replaying_cached_output() {
        let directory = tempfile::Builder::new()
            .prefix(".runtime-cache-export-")
            .tempdir_in(".")
            .unwrap();
        let output_path = directory.path().join("snapshot.csv");
        let mut pipeline = Pipeline::new();
        let mut node = Node::new(
            ("export-node").try_into().expect("valid fixture ID"),
            "Export node",
        );
        let mut export = Transformation::new("Export", "", "write once");
        export.params = Some(std::collections::HashMap::from([
            (
                "output_path".to_string(),
                format!(
                    "{}/snapshot.csv",
                    directory.path().file_name().unwrap().to_string_lossy()
                ),
            ),
            ("format".to_string(), "csv".to_string()),
            ("csv_delimiter".to_string(), "comma".to_string()),
        ]));
        node.transformations.push(export);
        pipeline.pipeline.push(node);
        let cache_config = crate::cache::CacheConfig {
            cache_dir: directory.path().join("cache"),
            max_size_mb: 16,
            expiration_seconds: 3_600,
            compress: false,
        };
        let cache_adapter = crate::cache::NativeCacheAdapter::new(cache_config).unwrap();
        let options = ExecutionOptions {
            enable_cache: true,
            cache: crate::cache::provider::CacheCapability::enabled(cache_adapter),
            skip_unchanged: true,
            fully_lazy_execution: false,
            execution_timestamp: Some(
                Utc.with_ymd_and_hms(2026, 5, 19, 1, 23, 45)
                    .single()
                    .unwrap(),
            ),
            ..Default::default()
        };

        super::super::execute_pipeline_with_options(
            &mut pipeline,
            Some(df!("name" => ["alice"]).unwrap()),
            options.clone(),
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&output_path).unwrap(),
            "name\nalice\n"
        );
        let error = super::super::execute_pipeline_with_options(
            &mut pipeline,
            Some(df!("name" => ["alice"]).unwrap()),
            options,
        )
        .expect_err("second run must reach the export overwrite gate");
        assert!(error.to_string().contains("overwrite"), "{error}");
    }
}
