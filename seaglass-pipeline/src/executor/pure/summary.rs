//! Pure receipt projections from execution options, facts, plans, and outcomes.

type ExecOptions = super::super::ExecutionOptions;
type ExecFacts = super::super::planner::ExecutionFacts;
type ExecPlan = super::super::planner::ExecutionPlan;
type FactSrc = super::super::planner::FactSource;
type ArtifactDir = super::super::planner::FileArtifactDirection;
type ArtifactFact = super::super::planner::FileArtifactFact;
type OutcomePolicy = super::super::planner::PolicyOutcome;
type SchedPolicy = super::super::planner::SchedulerPolicy;
type SinkPol = super::super::planner::SinkPolicy;
type ChunkEst = super::super::planner::StreamingChunkEstimate;
type StreamMode = super::super::planner::StreamingExecutionMode;
type ProgressMethod = super::super::planner::StreamingProgressEstimateMethod;
type MatPolicy = super::super::materialization::MaterializationPolicy;
type AuditDigestVal = super::super::audit_receipt::AuditDigest;
type OptionsReceipt = super::super::audit_receipt::ExecutionOptionsReceipt;
type FactsReceipt = super::super::audit_receipt::ExecutionFactsReceipt;
type ProgressReceipt = super::super::audit_receipt::StreamingProgressFactsReceipt;
type ChunkEstReceipt = super::super::audit_receipt::StreamingChunkEstimateReceipt;
type FileArtifactRec = super::super::audit_receipt::FileArtifactReceipt;
type GroupReceipt = super::super::audit_receipt::ExecutionGroupReceipt;
type PlanReceipt = super::super::audit_receipt::ExecutionPlanReceipt;
type OutcomeReceipt = super::super::audit_receipt::PolicyOutcomeReceipt;

pub(in crate::executor) const PROOF_MODE_IDENTITY: &str = "deterministic_execution_request_v1";
pub(in crate::executor) const COMPATIBILITY_MODE_IDENTITY: &str =
    "compatibility_execution_options_v1";

pub(in crate::executor) fn receipt_options(options: &ExecOptions) -> OptionsReceipt {
    let is_proof = is_proof_mode_options(options);
    let identity = if is_proof {
        PROOF_MODE_IDENTITY
    } else {
        COMPATIBILITY_MODE_IDENTITY
    };
    debug_assert_ne!(identity.len(), 0);
    let result = OptionsReceipt {
        skip_unchanged: options.skip_unchanged,
        enable_cache: options.enable_cache,
        enable_streaming: options.enable_streaming,
        track_memory: options.track_memory,
        enable_type_inference: options.enable_type_inference,
        dry_run: options.dry_run,
        enable_memory_budget: options.enable_memory_budget,
        memory_budget_mb: options.memory_budget_mb,
        enable_parallel: options.enable_parallel,
        fully_lazy_execution: options.fully_lazy_execution,
        allow_output_overwrite: options.allow_output_overwrite,
        has_cache_config: options.cache.is_enabled(),
        has_streaming_config: options.streaming_config.is_some(),
        has_parallel_config: options.parallel_config.is_some(),
        has_input_load_policy: options.input_load_policy.is_some(),
        has_execution_facts: options.execution_facts.is_some(),
        require_explicit_execution_timestamp: options.require_explicit_execution_timestamp,
        proof_mode: is_proof,
        proof_mode_identity: identity.to_string(),
        extension_policy_fingerprint: options.extension_policy.fingerprint(),
    };
    debug_assert_eq!(result.proof_mode, is_proof);
    result
}

const fn is_proof_mode_options(options: &ExecOptions) -> bool {
    options.require_explicit_execution_timestamp
        && options.execution_timestamp.is_some()
        && options.execution_facts.is_some()
}

pub(in crate::executor) fn receipt_facts(facts: &ExecFacts) -> FactsReceipt {
    let chunk_estimate = if let ChunkEst::Known { chunks } = &facts.streaming_chunk_estimate {
        ChunkEstReceipt::Known { chunks: *chunks }
    } else if let ChunkEst::Unknown { reason } = &facts.streaming_chunk_estimate {
        ChunkEstReceipt::Unknown {
            reason: reason.clone(),
        }
    } else {
        ChunkEstReceipt::Unknown {
            reason: "unspecified chunk estimate".to_string(),
        }
    };
    let file_artifacts = receipt_file_artifacts(&facts.file_artifacts);
    debug_assert_eq!(file_artifacts.len(), facts.file_artifacts.len());
    let source_name = fact_source_name(&facts.first_input_file_size_source);
    debug_assert_ne!(source_name.len(), 0);
    FactsReceipt {
        first_input_file_size_bytes: facts.first_input_file_size_bytes,
        first_input_file_size_source: source_name.to_string(),
        first_input_file_size_unavailable_reason: facts
            .first_input_file_size_unavailable_reason
            .clone(),
        streaming_chunk_estimate: chunk_estimate,
        streaming_progress: receipt_streaming_progress(facts),
        file_artifacts,
    }
}

fn receipt_streaming_progress(facts: &ExecFacts) -> ProgressReceipt {
    ProgressReceipt {
        source_byte_count: facts.streaming_progress.source_byte_count,
        row_count: facts.streaming_progress.row_count,
        chunk_row_count: facts.streaming_progress.chunk_row_count,
        estimate_method: streaming_progress_method_name(&facts.streaming_progress.estimate_method)
            .to_string(),
        approximate: facts.streaming_progress.approximate,
        unknown_reason: facts.streaming_progress.unknown_reason.clone(),
    }
}

pub(in crate::executor) fn receipt_file_artifacts(
    artifacts: &[ArtifactFact],
) -> Vec<FileArtifactRec> {
    let mut receipts: Vec<FileArtifactRec> = artifacts
        .iter()
        .map(|artifact| FileArtifactRec {
            direction: file_artifact_direction_name(artifact.direction).to_string(),
            format: artifact.format.clone(),
            platform: artifact.platform.clone(),
            artifact_identity: artifact.artifact_identity.clone(),
            support_decision: artifact.support_decision.clone(),
            digest: artifact.digest_hex.as_ref().map(|hex| AuditDigestVal {
                algorithm: artifact.digest_algorithm.clone().unwrap_or_else(|| {
                    super::super::audit_receipt::AUDIT_DIGEST_ALGORITHM.to_string()
                }),
                hex: hex.clone(),
            }),
            unavailable_reason: artifact.unavailable_reason.clone(),
        })
        .collect();
    debug_assert_eq!(receipts.len(), artifacts.len());
    receipts.sort_by(|left, right| {
        (
            &left.direction,
            &left.artifact_identity,
            &left.format,
            &left.platform,
        )
            .cmp(&(
                &right.direction,
                &right.artifact_identity,
                &right.format,
                &right.platform,
            ))
    });
    debug_assert_eq!(receipts.len(), artifacts.len());
    receipts
}

const fn file_artifact_direction_name(direction: ArtifactDir) -> &'static str {
    if matches!(direction, ArtifactDir::Source) {
        "source"
    } else {
        "sink"
    }
}

const fn fact_source_name(source: &FactSrc) -> &'static str {
    if matches!(source, FactSrc::NotSupplied) {
        "not_supplied"
    } else if matches!(source, FactSrc::CallerSupplied) {
        "caller_supplied"
    } else {
        "captured_at_shell"
    }
}

const fn streaming_progress_method_name(method: &ProgressMethod) -> &'static str {
    if matches!(method, ProgressMethod::NotSupplied) {
        "not_supplied"
    } else if matches!(method, ProgressMethod::ByteMetadata) {
        "byte_metadata"
    } else if matches!(method, ProgressMethod::RowCount) {
        "row_count"
    } else {
        "unknown"
    }
}

fn sorted_plan_keys(keys: &std::collections::HashSet<String>) -> Vec<String> {
    let mut sorted: Vec<String> = keys.iter().cloned().collect();
    sorted.sort();
    sorted
}

fn receipt_groups(plan: &ExecPlan) -> Vec<GroupReceipt> {
    plan.groups
        .iter()
        .map(|group| GroupReceipt {
            level: group.level,
            node_ids: group.node_ids.clone(),
            can_parallelize: group.can_parallelize,
        })
        .collect()
}

pub fn receipt_plan(plan: &ExecPlan) -> PlanReceipt {
    let is_csv_file_sink = matches!(plan.sink, SinkPol::NativeFile | SinkPol::StreamingFile)
        && plan.sink_plan.format == seaglass_registry_model::SharedSinkFormat::Csv;
    let scheduler = scheduler_name(plan.scheduler);
    let sink = sink_name(plan.sink);
    debug_assert_ne!(scheduler.len(), 0);
    debug_assert_ne!(sink.len(), 0);
    PlanReceipt {
        scheduler: scheduler.to_string(),
        sink: sink.to_string(),
        csv_formula_policy: is_csv_file_sink
            .then_some(seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape),
        allow_output_overwrite: plan.sink_plan.allow_overwrite,
        materialization: materialization_name(plan.materialization).to_string(),
        streaming_mode: streaming_mode_name(plan.streaming_mode.mode).to_string(),
        streaming_mode_reason: plan.streaming_mode.reason.clone(),
        outcome: receipt_outcome(&plan.outcome),
        groups: receipt_groups(plan),
        retained_output_keys: sorted_plan_keys(&plan.retained_output_keys),
        barrier_node_ids: sorted_plan_keys(&plan.barrier_node_ids),
    }
}

pub(in crate::executor) const fn is_false(value: &bool) -> bool {
    !*value
}

fn receipt_outcome(outcome: &OutcomePolicy) -> OutcomeReceipt {
    if matches!(outcome, OutcomePolicy::Supported) {
        OutcomeReceipt::Supported
    } else if matches!(outcome, OutcomePolicy::SupportedWithBarriers) {
        OutcomeReceipt::SupportedWithBarriers
    } else if let OutcomePolicy::Downgraded { reason } = outcome {
        OutcomeReceipt::Downgraded {
            reason: reason.clone(),
        }
    } else {
        OutcomeReceipt::Supported
    }
}

const fn scheduler_name(policy: SchedPolicy) -> &'static str {
    if matches!(policy, SchedPolicy::Sequential) {
        "sequential"
    } else {
        "parallel"
    }
}

const fn streaming_mode_name(mode: StreamMode) -> &'static str {
    if matches!(mode, StreamMode::Memory) {
        "memory"
    } else if matches!(mode, StreamMode::ChunkedOutputCompatibility) {
        "chunked_output_compatibility"
    } else {
        "source_bounded"
    }
}

const fn sink_name(policy: SinkPol) -> &'static str {
    if matches!(policy, SinkPol::Memory) {
        "memory"
    } else if matches!(policy, SinkPol::NativeFile) {
        "native_file"
    } else if matches!(policy, SinkPol::StreamingFile) {
        "streaming_file"
    } else {
        "provider_endpoint"
    }
}

const fn materialization_name(policy: MatPolicy) -> &'static str {
    if matches!(policy, MatPolicy::Lazy) {
        "lazy"
    } else if matches!(policy, MatPolicy::Eager) {
        "eager"
    } else if matches!(policy, MatPolicy::Checkpoint) {
        "checkpoint"
    } else {
        "streaming"
    }
}
