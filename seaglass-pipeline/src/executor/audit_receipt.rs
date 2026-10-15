//! Replayable execution receipts and audit-grade content digests.
//!
//! This module is a functional-core receipt builder: callers provide the
//! already-selected plan, facts, options, pipeline state, and final output. It
//! does not read clocks, paths, random IDs, or process state.
//!
//! Receipt construction is the source for the bounded Valence evidence projection.
// r[impl polars-compat.engine-policy.rails]
// r[impl pipeline-execution.valence-evidence-ir-projection]
// r[verify pipeline-execution.valence-evidence-ir-projection.scenario.authority]
// r[verify pipeline-execution.valence-evidence-ir-projection.scenario.consumed]
// r[verify pipeline-execution.valence-evidence-ir-projection.scenario.lossy]
// r[verify pipeline-execution.valence-evidence-ir-projection.scenario.non-claim]
// r[verify pipeline-execution.valence-evidence-ir-projection.scenario.projected]
// r[verify pipeline-execution.valence-evidence-ir-projection.scenario.source]

use polars::prelude::DataFrame;
use seaglass_content_identity::{
    DomainSeparatedFingerprint, FingerprintDomain, FingerprintMaterialError,
    PRESERVES_PACKED_CANONICALIZATION, fingerprint_labeled_canonical_bytes,
};
use seaglass_dataframe_model::polars_engine::IN_MEMORY_ENGINE_POLICY_CONTEXT;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_preserves::{
    CanonicalPreservesArtifact, PreservesError, PreservesLimits, PreservesProfile, PreservesSyntax,
    decode_preserves, encode_preserves,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::node_comparison::{DataFrameDigestError, dataframe_content_digest};
use crate::schema::Pipeline;

use super::ExecutionOptions;
use super::materialization::MaterializationPolicy;
use super::planner::{
    ExecutionFacts, ExecutionPlan, FactSource, FileArtifactDirection, FileArtifactFact,
    PolicyOutcome, SchedulerPolicy, SinkPolicy, StreamingChunkEstimate, StreamingExecutionMode,
    StreamingProgressEstimateMethod,
};

/// Hash algorithm used for audit-grade digests.
pub const AUDIT_DIGEST_ALGORITHM: &str = "blake3-256";
pub const EXECUTION_RECEIPT_SCHEMA_VERSION: u32 = 1;
pub const EXECUTION_RECEIPT_PRESERVES_VERSION: &str = "seaglass.execution-receipt-preserves.v1";
pub const SUCCESS_RECEIPT_PRESERVES_KIND: &str = "execution-success-receipt";
pub const FAILURE_RECEIPT_PRESERVES_KIND: &str = "execution-failure-receipt";
const PROOF_MODE_IDENTITY: &str = "deterministic_execution_request_v1";
const FORBIDDEN_RECEIPT_KEYS: &[&str] = &[
    "credential",
    "cookie",
    "password",
    "raw_row",
    "secret",
    "token",
];
const FORBIDDEN_RECEIPT_VALUE_MARKERS: &[&str] = &[
    "Bearer ",
    "cookie=",
    "credential=",
    "password=",
    "raw_row=",
    "secret=",
    "sensitive_column=",
    "token=",
];
const COMPATIBILITY_MODE_IDENTITY: &str = "compatibility_execution_options_v1";

/// Full-width audit digest with an explicit algorithm label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditDigest {
    /// Digest algorithm name.
    pub algorithm: String,
    /// Lowercase hexadecimal full-width digest.
    pub hex: String,
}

impl AuditDigest {
    /// Build a BLAKE3-256 digest from canonical bytes.
    pub fn blake3(bytes: &[u8]) -> Self {
        Self {
            algorithm: AUDIT_DIGEST_ALGORITHM.to_string(),
            hex: blake3::hash(bytes).to_hex().to_string(),
        }
    }
}

/// Content-addressed behavior digest with canonicalization metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentAddressedDigest {
    /// Canonicalization version used before hashing.
    pub canonicalization: String,
    /// Digest algorithm name.
    pub algorithm: String,
    /// Lowercase hexadecimal full-width digest.
    pub hex: String,
}

/// Canonical packed receipt material and its central domain-separated identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalReceiptIdentity {
    pub schema_version: String,
    pub kind: String,
    pub canonicalization: String,
    pub packed_bytes: Vec<u8>,
    pub fingerprint: DomainSeparatedFingerprint,
}

/// Stable, canonical execution receipt for one successful pipeline run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionReceipt {
    /// Schema version for receipt consumers.
    pub schema_version: u32,
    /// Deterministic run identifier derived from the semantic receipt content.
    pub run_id: String,
    /// Caller-supplied semantic execution timestamp.
    pub execution_timestamp: String,
    /// Stable digest of the durable pipeline payload used for execution.
    pub pipeline_digest: AuditDigest,
    /// Content-addressed digest of durable pipeline behavior, excluding UI/display metadata.
    pub pipeline_behavior_digest: ContentAddressedDigest,
    /// Content-addressed digest of execution options that affect observable behavior.
    pub execution_options_digest: ContentAddressedDigest,
    /// Stable digest of the final output table.
    pub output_digest: AuditDigest,
    /// Planner and executor options relevant to replay.
    pub options: ExecutionOptionsReceipt,
    /// Planner facts observed or supplied before plan construction.
    pub facts: ExecutionFactsReceipt,
    /// Planner decision summary with ordered groups/barriers.
    pub plan: ExecutionPlanReceipt,
    /// Per-node receipts in pipeline order.
    pub nodes: Vec<NodeExecutionReceipt>,
    /// Aggregate cache hits visible at the executor boundary.
    pub cache_hits: u64,
    /// Aggregate cache misses visible at the executor boundary.
    pub cache_misses: u64,
    /// Redaction-safe execution diagnostics and fixed engine-policy context.
    pub diagnostics: Vec<String>,
}

/// Structured failure returned by execution paths that expose no-mutation receipts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionFailure {
    /// Human-readable executor error.
    pub error: String,
    /// Stable receipt describing the failed phase and pre-failure state.
    pub receipt: ExecutionFailureReceipt,
}

/// Stable receipt for a failed execution attempt before successful mutation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionFailureReceipt {
    /// Schema version for failure receipt consumers.
    pub schema_version: u32,
    /// Caller-supplied semantic execution timestamp.
    pub execution_timestamp: String,
    /// Stable digest of the durable pipeline payload submitted for execution.
    pub pipeline_digest: AuditDigest,
    /// Content-addressed digest of durable pipeline behavior, excluding UI/display metadata.
    pub pipeline_behavior_digest: ContentAddressedDigest,
    /// Content-addressed digest of execution options that affect observable behavior.
    pub execution_options_digest: ContentAddressedDigest,
    /// Planner and executor options relevant to replay.
    pub options: ExecutionOptionsReceipt,
    /// Planner facts available before the failure.
    pub facts: ExecutionFactsReceipt,
    /// Phase that rejected the execution.
    pub failed_phase: String,
    /// Structured executor error text.
    pub error: String,
    /// Per-node receipts captured before any successful completion mutation.
    pub nodes: Vec<NodeExecutionReceipt>,
    /// Aggregate cache hits visible before failure.
    pub cache_hits: u64,
    /// Aggregate cache misses visible before failure.
    pub cache_misses: u64,
    /// Failure diagnostics and fixed engine-policy context.
    pub diagnostics: Vec<String>,
}

/// Replay-relevant execution options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionOptionsReceipt {
    pub skip_unchanged: bool,
    pub enable_cache: bool,
    pub enable_streaming: bool,
    pub track_memory: bool,
    pub enable_type_inference: bool,
    pub dry_run: bool,
    pub enable_memory_budget: bool,
    pub memory_budget_mb: Option<usize>,
    pub enable_parallel: bool,
    pub fully_lazy_execution: bool,
    pub allow_output_overwrite: bool,
    pub has_cache_config: bool,
    pub has_streaming_config: bool,
    pub has_parallel_config: bool,
    pub has_input_load_policy: bool,
    pub has_execution_facts: bool,
    pub require_explicit_execution_timestamp: bool,
    pub proof_mode: bool,
    pub proof_mode_identity: String,
    pub extension_policy_fingerprint: String,
}

/// Replay-relevant fact snapshot used by the planner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionFactsReceipt {
    pub first_input_file_size_bytes: Option<u64>,
    pub first_input_file_size_source: String,
    pub first_input_file_size_unavailable_reason: Option<String>,
    pub streaming_chunk_estimate: StreamingChunkEstimateReceipt,
    pub streaming_progress: StreamingProgressFactsReceipt,
    pub file_artifacts: Vec<FileArtifactReceipt>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamingProgressFactsReceipt {
    pub source_byte_count: Option<u64>,
    pub row_count: Option<u64>,
    pub chunk_row_count: Option<u32>,
    pub estimate_method: String,
    pub approximate: bool,
    pub unknown_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileArtifactReceipt {
    pub direction: String,
    pub format: String,
    pub platform: String,
    pub artifact_identity: String,
    pub support_decision: String,
    pub digest: Option<AuditDigest>,
    pub unavailable_reason: Option<String>,
}

/// Receipt-visible streaming progress facts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StreamingChunkEstimateReceipt {
    Known { chunks: usize },
    Unknown { reason: String },
}

/// Stable planner decision summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionPlanReceipt {
    pub scheduler: String,
    pub sink: String,
    pub allow_output_overwrite: bool,
    pub materialization: String,
    pub streaming_mode: String,
    pub streaming_mode_reason: String,
    pub outcome: PolicyOutcomeReceipt,
    pub groups: Vec<ExecutionGroupReceipt>,
    pub retained_output_keys: Vec<String>,
    pub barrier_node_ids: Vec<String>,
}

/// Stable planner outcome summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PolicyOutcomeReceipt {
    Supported,
    SupportedWithBarriers,
    Downgraded { reason: String },
}

/// One ordered execution group from the planner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionGroupReceipt {
    pub level: usize,
    pub node_ids: Vec<String>,
    pub can_parallelize: bool,
}

/// Per-node execution receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeExecutionReceipt {
    pub node_id: String,
    pub node_name: String,
    /// Content-addressed digest of this node's durable behavior.
    pub node_behavior_digest: Option<ContentAddressedDigest>,
    pub execution_state: String,
    /// Full-width digest for materialized node input when available.
    pub input_digest: Option<AuditDigest>,
    /// Existing truncated compatibility/cache key for the node input.
    pub input_cache_key_u64: Option<u64>,
    /// Full-width digest for materialized node output when available.
    pub output_digest: Option<AuditDigest>,
    /// Existing truncated compatibility/cache key for the node output.
    pub output_cache_key_u64: Option<u64>,
    pub dirty: bool,
    pub validation_error_count: usize,
    pub validation_warning_count: usize,
}

/// Aggregate cache counters visible at the executor boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheAuditSummary {
    /// Successful cache lookups.
    pub hits: u64,
    /// Cache lookup misses.
    pub misses: u64,
}

/// Named inputs for stable successful execution receipt construction.
pub struct ExecutionReceiptInput<'a> {
    pub pipeline: &'a Pipeline,
    pub final_output: &'a SharedDataFrame,
    pub options: &'a ExecutionOptions,
    pub facts: &'a ExecutionFacts,
    pub plan: &'a ExecutionPlan,
    pub cache: CacheAuditSummary,
    pub diagnostics: &'a [String],
}

/// Named inputs for stable failure receipt construction.
pub struct ExecutionFailureInput<'a> {
    pub pipeline: &'a Pipeline,
    pub options: &'a ExecutionOptions,
    pub facts: &'a ExecutionFacts,
    pub failed_phase: &'a str,
    pub error: &'a str,
    pub diagnostics: &'a [String],
}

struct RunIdInput<'a> {
    execution_timestamp: &'a str,
    pipeline_digest: &'a AuditDigest,
    output_digest: &'a AuditDigest,
    options: &'a ExecutionOptionsReceipt,
    facts: &'a ExecutionFactsReceipt,
    plan: &'a ExecutionPlanReceipt,
    nodes: &'a [NodeExecutionReceipt],
}

/// Receipt construction failure surfaced instead of silently substituting fallback bytes/text.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AuditReceiptError {
    /// Receipt projection could not be serialized or decoded.
    #[error("audit receipt canonical projection failed: {0}")]
    CanonicalProjection(String),
    /// Preserves canonicalization failed closed.
    #[error("audit receipt Preserves canonicalization failed: {0}")]
    Preserves(#[from] PreservesError),
    /// Central domain-separated fingerprinting rejected canonical material.
    #[error("audit receipt content identity failed: {0}")]
    Fingerprint(#[from] FingerprintMaterialError),
    /// Receipt schema version is not supported by this canonicalizer.
    #[error("audit receipt schema version {actual} is unsupported; expected {expected}")]
    UnsupportedReceiptSchemaVersion { expected: u32, actual: u32 },
    /// Material that must be redacted was present before canonicalization.
    #[error("audit receipt contains non-redacted material: {reason}")]
    NonRedactedMaterial { reason: String },
    /// Run identifier input could not be serialized.
    #[error("audit receipt run id serialization failed: {0}")]
    RunIdSerialization(String),
    /// Semantic execution timestamp was omitted by the shell boundary.
    #[error("audit receipt execution timestamp is required")]
    MissingExecutionTimestamp,
    /// Durable pipeline spec could not be serialized for digesting.
    #[error("audit receipt pipeline digest serialization failed: {0}")]
    PipelineDigestSerialization(String),
    /// Durable pipeline behavior identity could not be serialized for digesting.
    #[error("audit receipt pipeline identity serialization failed: {0}")]
    PipelineIdentitySerialization(String),
    /// Node execution state could not be converted to a receipt value.
    #[error("audit receipt node execution state conversion failed for node '{node_id}': {reason}")]
    NodeExecutionState { node_id: String, reason: String },
    /// DataFrame digest material could not be encoded for an authoritative receipt.
    #[error("audit receipt DataFrame digest failed: {source}")]
    DataFrameDigest { source: DataFrameDigestError },
}

/// Canonicalize one redacted successful receipt and derive its central BLAKE3 identity.
pub fn canonicalize_execution_receipt(
    receipt: &ExecutionReceipt,
    limits: PreservesLimits,
) -> Result<CanonicalReceiptIdentity, AuditReceiptError> {
    validate_receipt_schema_version(receipt.schema_version)?;
    canonicalize_receipt_value(receipt, SUCCESS_RECEIPT_PRESERVES_KIND, limits)
}

/// Canonicalize one redacted failure receipt and derive its central BLAKE3 identity.
pub fn canonicalize_execution_failure_receipt(
    receipt: &ExecutionFailureReceipt,
    limits: PreservesLimits,
) -> Result<CanonicalReceiptIdentity, AuditReceiptError> {
    validate_receipt_schema_version(receipt.schema_version)?;
    canonicalize_receipt_value(receipt, FAILURE_RECEIPT_PRESERVES_KIND, limits)
}

/// Decode and validate one canonical packed successful receipt.
pub fn decode_canonical_execution_receipt(
    packed_bytes: &[u8],
    limits: PreservesLimits,
) -> Result<ExecutionReceipt, AuditReceiptError> {
    let projection =
        decode_receipt_projection(packed_bytes, SUCCESS_RECEIPT_PRESERVES_KIND, limits)?;
    let receipt: ExecutionReceipt = serde_json::from_value(projection)
        .map_err(|error| AuditReceiptError::CanonicalProjection(error.to_string()))?;
    validate_receipt_schema_version(receipt.schema_version)?;
    Ok(receipt)
}

/// Decode and validate one canonical packed failure receipt.
pub fn decode_canonical_execution_failure_receipt(
    packed_bytes: &[u8],
    limits: PreservesLimits,
) -> Result<ExecutionFailureReceipt, AuditReceiptError> {
    let projection =
        decode_receipt_projection(packed_bytes, FAILURE_RECEIPT_PRESERVES_KIND, limits)?;
    let receipt: ExecutionFailureReceipt = serde_json::from_value(projection)
        .map_err(|error| AuditReceiptError::CanonicalProjection(error.to_string()))?;
    validate_receipt_schema_version(receipt.schema_version)?;
    Ok(receipt)
}

fn canonicalize_receipt_value<T: Serialize>(
    receipt: &T,
    kind: &'static str,
    limits: PreservesLimits,
) -> Result<CanonicalReceiptIdentity, AuditReceiptError> {
    let projection = serde_json::to_value(receipt)
        .map_err(|error| AuditReceiptError::CanonicalProjection(error.to_string()))?;
    validate_redacted_receipt_projection(&projection)?;
    let artifact = encode_preserves(&projection, receipt_preserves_profile(kind), limits)?;
    canonical_identity_from_artifact(artifact)
}

fn decode_receipt_projection(
    packed_bytes: &[u8],
    kind: &'static str,
    limits: PreservesLimits,
) -> Result<serde_json::Value, AuditReceiptError> {
    let projection = decode_preserves(
        packed_bytes,
        PreservesSyntax::Packed,
        receipt_preserves_profile(kind),
        limits,
    )?;
    validate_redacted_receipt_projection(&projection)?;
    Ok(projection)
}

fn canonical_identity_from_artifact(
    artifact: CanonicalPreservesArtifact,
) -> Result<CanonicalReceiptIdentity, AuditReceiptError> {
    let fingerprint = fingerprint_labeled_canonical_bytes(
        FingerprintDomain::ExecutionReceipt,
        PRESERVES_PACKED_CANONICALIZATION,
        &artifact.packed_bytes,
    )?;
    Ok(CanonicalReceiptIdentity {
        schema_version: artifact.schema_version,
        kind: artifact.kind,
        canonicalization: fingerprint.canonicalization.clone(),
        packed_bytes: artifact.packed_bytes,
        fingerprint,
    })
}

fn validate_receipt_schema_version(actual: u32) -> Result<(), AuditReceiptError> {
    if actual == EXECUTION_RECEIPT_SCHEMA_VERSION {
        return Ok(());
    }
    Err(AuditReceiptError::UnsupportedReceiptSchemaVersion {
        expected: EXECUTION_RECEIPT_SCHEMA_VERSION,
        actual,
    })
}

fn validate_redacted_receipt_projection(
    projection: &serde_json::Value,
) -> Result<(), AuditReceiptError> {
    let mut pending = vec![projection];
    while let Some(value) = pending.pop() {
        match value {
            serde_json::Value::Array(values) => pending.extend(values),
            serde_json::Value::Object(fields) => {
                for (key, field_value) in fields {
                    let lowered = key.to_ascii_lowercase();
                    if FORBIDDEN_RECEIPT_KEYS
                        .iter()
                        .any(|marker| lowered.contains(marker))
                    {
                        return Err(AuditReceiptError::NonRedactedMaterial {
                            reason: format!("forbidden field name {key:?}"),
                        });
                    }
                    pending.push(field_value);
                }
            }
            serde_json::Value::String(text) => validate_redacted_receipt_string(text)?,
            serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {
            }
        }
    }
    Ok(())
}

fn validate_redacted_receipt_string(text: &str) -> Result<(), AuditReceiptError> {
    if text.contains("://") {
        return Err(AuditReceiptError::NonRedactedMaterial {
            reason: "raw URL is present".to_string(),
        });
    }
    if looks_like_private_path(text) {
        return Err(AuditReceiptError::NonRedactedMaterial {
            reason: "absolute private path is present".to_string(),
        });
    }
    if let Some(marker) = FORBIDDEN_RECEIPT_VALUE_MARKERS
        .iter()
        .find(|marker| text.contains(**marker))
    {
        return Err(AuditReceiptError::NonRedactedMaterial {
            reason: format!("forbidden sensitive marker {marker:?} is present"),
        });
    }
    Ok(())
}

fn looks_like_private_path(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.starts_with('/')
        || text.starts_with('\\')
        || (bytes.len() >= 3 && bytes[1] == b':' && matches!(bytes[2], b'/' | b'\\'))
}

const fn receipt_preserves_profile(kind: &'static str) -> PreservesProfile<'static> {
    PreservesProfile {
        schema_version: EXECUTION_RECEIPT_PRESERVES_VERSION,
        kind,
    }
}

fn required_execution_timestamp(options: &ExecutionOptions) -> Result<String, AuditReceiptError> {
    options
        .execution_timestamp
        .map(|timestamp| timestamp.to_rfc3339())
        .ok_or(AuditReceiptError::MissingExecutionTimestamp)
}

/// Build a deterministic placeholder receipt for `ExecutionResult::default()`.
pub fn empty_execution_receipt() -> ExecutionReceipt {
    let digest = AuditDigest::blake3(b"empty execution result");
    ExecutionReceipt {
        schema_version: EXECUTION_RECEIPT_SCHEMA_VERSION,
        run_id: "empty-execution-result".to_string(),
        execution_timestamp: String::new(),
        pipeline_digest: digest.clone(),
        pipeline_behavior_digest: empty_content_addressed_digest(),
        execution_options_digest: empty_content_addressed_digest(),
        output_digest: digest,
        options: receipt_options(&ExecutionOptions::default()),
        facts: receipt_facts(&ExecutionFacts::default()),
        plan: empty_receipt_plan(),
        nodes: Vec::new(),
        cache_hits: 0,
        cache_misses: 0,
        diagnostics: canonical_diagnostics(&[]),
    }
}

fn empty_receipt_plan() -> ExecutionPlanReceipt {
    ExecutionPlanReceipt {
        scheduler: "sequential".to_string(),
        sink: "memory".to_string(),
        allow_output_overwrite: false,
        materialization: "lazy".to_string(),
        streaming_mode: "memory".to_string(),
        streaming_mode_reason: "streaming was not requested or selected".to_string(),
        outcome: PolicyOutcomeReceipt::Supported,
        groups: Vec::new(),
        retained_output_keys: Vec::new(),
        barrier_node_ids: Vec::new(),
    }
}

/// Build a stable execution receipt from completed executor state.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "receipt builder is pure field normalization with focused replay tests"
    )
)]
pub fn build_execution_receipt(
    input: ExecutionReceiptInput<'_>,
) -> Result<ExecutionReceipt, AuditReceiptError> {
    let execution_timestamp = required_execution_timestamp(input.options)?;
    let pipeline_digest = digest_pipeline(input.pipeline)?;
    let identity = input
        .pipeline
        .try_identity()
        .map_err(|error| AuditReceiptError::PipelineIdentitySerialization(error.to_string()))?;
    let output_digest = audit_digest_shared_dataframe(input.final_output)?;
    let options_receipt = receipt_options(input.options);
    let facts_receipt = receipt_facts(input.facts);
    let plan_receipt = receipt_plan(input.plan);
    let nodes = receipt_nodes(input.pipeline, &identity)?;
    let run_id = derive_run_id(RunIdInput {
        execution_timestamp: &execution_timestamp,
        pipeline_digest: &pipeline_digest,
        output_digest: &output_digest,
        options: &options_receipt,
        facts: &facts_receipt,
        plan: &plan_receipt,
        nodes: &nodes,
    })?;

    Ok(ExecutionReceipt {
        schema_version: EXECUTION_RECEIPT_SCHEMA_VERSION,
        run_id,
        execution_timestamp,
        pipeline_digest,
        pipeline_behavior_digest: content_digest_from_fingerprint(&identity.pipeline),
        execution_options_digest: content_digest_from_fingerprint(&identity.execution_options),
        output_digest,
        options: options_receipt,
        facts: facts_receipt,
        plan: plan_receipt,
        nodes,
        cache_hits: input.cache.hits,
        cache_misses: input.cache.misses,
        diagnostics: canonical_diagnostics(input.diagnostics),
    })
}

/// Build a stable no-mutation receipt for an execution failure.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "failure receipt builder is pure field normalization with focused replay tests"
    )
)]
pub fn build_execution_failure(
    input: ExecutionFailureInput<'_>,
) -> Result<ExecutionFailure, AuditReceiptError> {
    let execution_timestamp = required_execution_timestamp(input.options)?;
    let identity = input
        .pipeline
        .try_identity()
        .map_err(|error| AuditReceiptError::PipelineIdentitySerialization(error.to_string()))?;
    let receipt = ExecutionFailureReceipt {
        schema_version: EXECUTION_RECEIPT_SCHEMA_VERSION,
        execution_timestamp,
        pipeline_digest: digest_pipeline(input.pipeline)?,
        pipeline_behavior_digest: content_digest_from_fingerprint(&identity.pipeline),
        execution_options_digest: content_digest_from_fingerprint(&identity.execution_options),
        options: receipt_options(input.options),
        facts: receipt_facts(input.facts),
        failed_phase: input.failed_phase.to_string(),
        error: input.error.to_string(),
        nodes: receipt_nodes(input.pipeline, &identity)?,
        cache_hits: 0,
        cache_misses: 0,
        diagnostics: canonical_diagnostics(input.diagnostics),
    };

    Ok(ExecutionFailure {
        error: input.error.to_string(),
        receipt,
    })
}

fn canonical_diagnostics(diagnostics: &[String]) -> Vec<String> {
    let mut sorted = diagnostics.to_vec();
    if !diagnostics
        .iter()
        .any(|diagnostic| diagnostic == IN_MEMORY_ENGINE_POLICY_CONTEXT)
    {
        sorted.push(IN_MEMORY_ENGINE_POLICY_CONTEXT.to_string());
    }
    sorted.sort();
    sorted
}

fn empty_content_addressed_digest() -> ContentAddressedDigest {
    ContentAddressedDigest {
        canonicalization: "empty".to_string(),
        algorithm: AUDIT_DIGEST_ALGORITHM.to_string(),
        hex: AuditDigest::blake3(b"empty execution result").hex,
    }
}

fn content_digest_from_fingerprint(
    fingerprint: &seaglass_types::pipeline::ContentFingerprint,
) -> ContentAddressedDigest {
    ContentAddressedDigest {
        canonicalization: fingerprint.canonicalization.clone(),
        algorithm: fingerprint.algorithm.clone(),
        hex: fingerprint.hex.clone(),
    }
}

/// Compute a full-width audit digest for a shared DataFrame.
pub fn audit_digest_shared_dataframe(
    df: &SharedDataFrame,
) -> Result<AuditDigest, AuditReceiptError> {
    audit_digest_dataframe(df.as_ref())
}

/// Compute a full-width audit digest for a DataFrame.
pub fn audit_digest_dataframe(df: &DataFrame) -> Result<AuditDigest, AuditReceiptError> {
    let digest = dataframe_content_digest(df)
        .map_err(|source| AuditReceiptError::DataFrameDigest { source })?;
    Ok(AuditDigest {
        algorithm: digest.algorithm,
        hex: digest.digest,
    })
}

fn derive_run_id(input: RunIdInput<'_>) -> Result<String, AuditReceiptError> {
    run_id_from_serialized_bytes(serde_json::to_vec(&(
        input.execution_timestamp,
        input.pipeline_digest,
        input.output_digest,
        input.options,
        input.facts,
        input.plan,
        input.nodes,
    )))
}

fn run_id_from_serialized_bytes(
    bytes: serde_json::Result<Vec<u8>>,
) -> Result<String, AuditReceiptError> {
    let bytes = bytes.map_err(|error| AuditReceiptError::RunIdSerialization(error.to_string()))?;
    Ok(AuditDigest::blake3(&bytes).hex)
}

fn digest_pipeline(pipeline: &Pipeline) -> Result<AuditDigest, AuditReceiptError> {
    let spec = pipeline.durable_spec();
    digest_pipeline_spec_with_serializer(&spec, serde_json::to_vec)
}

fn digest_pipeline_spec_with_serializer<F>(
    spec: &seaglass_kernel::pipeline::PipelineSpec,
    serializer: F,
) -> Result<AuditDigest, AuditReceiptError>
where
    F: FnOnce(&seaglass_kernel::pipeline::PipelineSpec) -> serde_json::Result<Vec<u8>>,
{
    let bytes = serializer(spec)
        .map_err(|error| AuditReceiptError::PipelineDigestSerialization(error.to_string()))?;
    Ok(AuditDigest::blake3(&bytes))
}

fn receipt_options(options: &ExecutionOptions) -> ExecutionOptionsReceipt {
    ExecutionOptionsReceipt {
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
        proof_mode: is_proof_mode_options(options),
        proof_mode_identity: proof_mode_identity(options).to_string(),
        extension_policy_fingerprint: options.extension_policy.fingerprint(),
    }
}

fn is_proof_mode_options(options: &ExecutionOptions) -> bool {
    options.require_explicit_execution_timestamp
        && options.execution_timestamp.is_some()
        && options.execution_facts.is_some()
}

fn proof_mode_identity(options: &ExecutionOptions) -> &'static str {
    if is_proof_mode_options(options) {
        return PROOF_MODE_IDENTITY;
    }
    COMPATIBILITY_MODE_IDENTITY
}

fn receipt_facts(facts: &ExecutionFacts) -> ExecutionFactsReceipt {
    ExecutionFactsReceipt {
        first_input_file_size_bytes: facts.first_input_file_size_bytes,
        first_input_file_size_source: fact_source_name(&facts.first_input_file_size_source)
            .to_string(),
        first_input_file_size_unavailable_reason: facts
            .first_input_file_size_unavailable_reason
            .clone(),
        streaming_chunk_estimate: match &facts.streaming_chunk_estimate {
            StreamingChunkEstimate::Known { chunks } => {
                StreamingChunkEstimateReceipt::Known { chunks: *chunks }
            }
            StreamingChunkEstimate::Unknown { reason } => StreamingChunkEstimateReceipt::Unknown {
                reason: reason.clone(),
            },
        },
        streaming_progress: receipt_streaming_progress(facts),
        file_artifacts: receipt_file_artifacts(&facts.file_artifacts),
    }
}

fn receipt_streaming_progress(facts: &ExecutionFacts) -> StreamingProgressFactsReceipt {
    StreamingProgressFactsReceipt {
        source_byte_count: facts.streaming_progress.source_byte_count,
        row_count: facts.streaming_progress.row_count,
        chunk_row_count: facts.streaming_progress.chunk_row_count,
        estimate_method: streaming_progress_method_name(&facts.streaming_progress.estimate_method)
            .to_string(),
        approximate: facts.streaming_progress.approximate,
        unknown_reason: facts.streaming_progress.unknown_reason.clone(),
    }
}

fn receipt_file_artifacts(artifacts: &[FileArtifactFact]) -> Vec<FileArtifactReceipt> {
    let mut receipts: Vec<_> = artifacts
        .iter()
        .map(|artifact| FileArtifactReceipt {
            direction: file_artifact_direction_name(artifact.direction).to_string(),
            format: artifact.format.clone(),
            platform: artifact.platform.clone(),
            artifact_identity: artifact.artifact_identity.clone(),
            support_decision: artifact.support_decision.clone(),
            digest: artifact.digest_hex.as_ref().map(|hex| AuditDigest {
                algorithm: artifact
                    .digest_algorithm
                    .clone()
                    .unwrap_or_else(|| AUDIT_DIGEST_ALGORITHM.to_string()),
                hex: hex.clone(),
            }),
            unavailable_reason: artifact.unavailable_reason.clone(),
        })
        .collect();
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
    receipts
}

const fn file_artifact_direction_name(direction: FileArtifactDirection) -> &'static str {
    match direction {
        FileArtifactDirection::Source => "source",
        FileArtifactDirection::Sink => "sink",
    }
}

const fn fact_source_name(source: &FactSource) -> &'static str {
    match source {
        FactSource::NotSupplied => "not_supplied",
        FactSource::CallerSupplied => "caller_supplied",
        FactSource::CapturedAtShell => "captured_at_shell",
    }
}

const fn streaming_progress_method_name(method: &StreamingProgressEstimateMethod) -> &'static str {
    match method {
        StreamingProgressEstimateMethod::NotSupplied => "not_supplied",
        StreamingProgressEstimateMethod::ByteMetadata => "byte_metadata",
        StreamingProgressEstimateMethod::RowCount => "row_count",
        StreamingProgressEstimateMethod::Unknown => "unknown",
    }
}

fn sorted_plan_keys(keys: &std::collections::HashSet<String>) -> Vec<String> {
    let mut sorted: Vec<String> = keys.iter().cloned().collect();
    sorted.sort();
    sorted
}

fn receipt_groups(plan: &ExecutionPlan) -> Vec<ExecutionGroupReceipt> {
    plan.groups
        .iter()
        .map(|group| ExecutionGroupReceipt {
            level: group.level,
            node_ids: group.node_ids.clone(),
            can_parallelize: group.can_parallelize,
        })
        .collect()
}

fn receipt_plan(plan: &ExecutionPlan) -> ExecutionPlanReceipt {
    ExecutionPlanReceipt {
        scheduler: scheduler_name(plan.scheduler).to_string(),
        sink: sink_name(plan.sink).to_string(),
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

fn receipt_nodes(
    pipeline: &Pipeline,
    identity: &seaglass_types::pipeline::PipelineIdentity,
) -> Result<Vec<NodeExecutionReceipt>, AuditReceiptError> {
    pipeline
        .pipeline
        .iter()
        .map(|node| {
            let runtime_cache_state = node.runtime_cache_state();
            Ok(NodeExecutionReceipt {
                node_id: node.id.clone(),
                node_name: node.name.clone(),
                node_behavior_digest: identity
                    .nodes
                    .iter()
                    .find(|entry| entry.node_id == node.id)
                    .map(|entry| content_digest_from_fingerprint(&entry.fingerprint)),
                execution_state: receipt_node_execution_state(&node.id, &node.execution_state)?,
                input_digest: optional_audit_digest_shared_dataframe(node.input_df.as_ref())?,
                input_cache_key_u64: runtime_cache_state.last_input_hash(),
                output_digest: optional_audit_digest_shared_dataframe(node.output_df.as_ref())?,
                output_cache_key_u64: runtime_cache_state.last_output_hash(),
                dirty: runtime_cache_state.is_dirty(),
                validation_error_count: node
                    .validation_report
                    .as_ref()
                    .map(|report| report.errors.len())
                    .unwrap_or(0),
                validation_warning_count: node
                    .validation_report
                    .as_ref()
                    .map(|report| report.warnings.len())
                    .unwrap_or(0),
            })
        })
        .collect()
}

fn optional_audit_digest_shared_dataframe(
    dataframe: Option<&SharedDataFrame>,
) -> Result<Option<AuditDigest>, AuditReceiptError> {
    dataframe.map(audit_digest_shared_dataframe).transpose()
}

fn receipt_node_execution_state(
    node_id: &str,
    state: &seaglass_types::pipeline::NodeExecutionState,
) -> Result<String, AuditReceiptError> {
    use seaglass_types::pipeline::NodeExecutionState;

    let state_name = match state {
        NodeExecutionState::Idle => "idle",
        NodeExecutionState::Running => "running",
        NodeExecutionState::Completed => "completed",
        NodeExecutionState::Error(_) => "error",
        NodeExecutionState::Cached => "cached",
    };
    if state_name.is_empty() {
        return Err(AuditReceiptError::NodeExecutionState {
            node_id: node_id.to_string(),
            reason: "empty state name".to_string(),
        });
    }
    Ok(state_name.to_string())
}

fn receipt_outcome(outcome: &PolicyOutcome) -> PolicyOutcomeReceipt {
    match outcome {
        PolicyOutcome::Supported => PolicyOutcomeReceipt::Supported,
        PolicyOutcome::SupportedWithBarriers => PolicyOutcomeReceipt::SupportedWithBarriers,
        PolicyOutcome::Downgraded { reason } => PolicyOutcomeReceipt::Downgraded {
            reason: reason.clone(),
        },
    }
}

const fn scheduler_name(policy: SchedulerPolicy) -> &'static str {
    match policy {
        SchedulerPolicy::Sequential => "sequential",
        SchedulerPolicy::Parallel => "parallel",
    }
}

const fn streaming_mode_name(mode: StreamingExecutionMode) -> &'static str {
    match mode {
        StreamingExecutionMode::Memory => "memory",
        StreamingExecutionMode::ChunkedOutputCompatibility => "chunked_output_compatibility",
        StreamingExecutionMode::SourceBounded => "source_bounded",
    }
}

const fn sink_name(policy: SinkPolicy) -> &'static str {
    match policy {
        SinkPolicy::Memory => "memory",
        SinkPolicy::NativeFile => "native_file",
        SinkPolicy::StreamingFile => "streaming_file",
        SinkPolicy::ProviderEndpoint => "provider_endpoint",
    }
}

const fn materialization_name(policy: MaterializationPolicy) -> &'static str {
    match policy {
        MaterializationPolicy::Lazy => "lazy",
        MaterializationPolicy::Eager => "eager",
        MaterializationPolicy::Checkpoint => "checkpoint",
        MaterializationPolicy::Streaming => "streaming",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use polars::df;
    use std::collections::HashSet;

    const UNSUPPORTED_RECEIPT_SCHEMA_VERSION: u32 = EXECUTION_RECEIPT_SCHEMA_VERSION + 1;
    const EMPTY_SUCCESS_RECEIPT_FINGERPRINT: &str =
        "90269ad656247d04372ef3d2584a4029b1a00398a032966410dccbe853d85704";
    const FIXED_FAILURE_RECEIPT_FINGERPRINT: &str =
        "0090e76caa2809957cf295bf799134174474bbe007fca9f78a473d6bb07c17b9";

    fn empty_execution_plan() -> ExecutionPlan {
        ExecutionPlan {
            groups: Vec::new(),
            retained_output_keys: HashSet::new(),
            barrier_node_ids: HashSet::new(),
            scheduler: SchedulerPolicy::Sequential,
            sink: SinkPolicy::Memory,
            sink_plan: crate::executor::planner::memory_sink_plan(),
            materialization: MaterializationPolicy::Lazy,
            outcome: PolicyOutcome::Supported,
            streaming_mode: crate::executor::planner::StreamingModeSelection {
                mode: StreamingExecutionMode::Memory,
                reason: "streaming was not requested or selected".to_string(),
            },
        }
    }

    fn timestamped_options() -> ExecutionOptions {
        ExecutionOptions {
            execution_timestamp: Some(
                chrono::Utc
                    .with_ymd_and_hms(2026, 5, 11, 23, 45, 0)
                    .single()
                    .expect("fixed test timestamp should be valid"),
            ),
            ..ExecutionOptions::default()
        }
    }

    fn proof_mode_options() -> ExecutionOptions {
        let mut options = timestamped_options();
        options.execution_facts = Some(ExecutionFacts::default());
        options.require_explicit_execution_timestamp = true;
        options
    }

    fn failure_receipt_fixture() -> ExecutionFailureReceipt {
        let pipeline = Pipeline::new();
        build_execution_failure(ExecutionFailureInput {
            pipeline: &pipeline,
            options: &timestamped_options(),
            facts: &ExecutionFacts::default(),
            failed_phase: "planning",
            error: "policy rejected execution",
            diagnostics: &["bounded failure".to_string()],
        })
        .expect("fixed failure receipt should build")
        .receipt
    }

    #[test]
    fn canonical_success_and_failure_receipts_are_stable_and_decodable() {
        let success = empty_execution_receipt();
        let first_success = canonicalize_execution_receipt(&success, PreservesLimits::default())
            .expect("redacted success receipt should canonicalize");
        let second_success = canonicalize_execution_receipt(&success, PreservesLimits::default())
            .expect("equivalent success receipt should canonicalize");
        let decoded_success = decode_canonical_execution_receipt(
            &first_success.packed_bytes,
            PreservesLimits::default(),
        )
        .expect("canonical success receipt should decode");

        let failure = failure_receipt_fixture();
        let first_failure =
            canonicalize_execution_failure_receipt(&failure, PreservesLimits::default())
                .expect("redacted failure receipt should canonicalize");
        let second_failure =
            canonicalize_execution_failure_receipt(&failure, PreservesLimits::default())
                .expect("equivalent failure receipt should canonicalize");
        let decoded_failure = decode_canonical_execution_failure_receipt(
            &first_failure.packed_bytes,
            PreservesLimits::default(),
        )
        .expect("canonical failure receipt should decode");

        assert_eq!(first_success, second_success);
        assert_eq!(first_failure, second_failure);
        assert_eq!(decoded_success, success);
        assert_eq!(decoded_failure, failure);
        assert_eq!(first_success.kind, SUCCESS_RECEIPT_PRESERVES_KIND);
        assert_eq!(first_failure.kind, FAILURE_RECEIPT_PRESERVES_KIND);
        assert_eq!(
            first_success.fingerprint.domain,
            FingerprintDomain::ExecutionReceipt.as_str()
        );
        assert_eq!(
            first_success.canonicalization,
            PRESERVES_PACKED_CANONICALIZATION
        );
        assert_eq!(
            (
                first_success.fingerprint.digest.as_str(),
                first_failure.fingerprint.digest.as_str(),
            ),
            (
                EMPTY_SUCCESS_RECEIPT_FINGERPRINT,
                FIXED_FAILURE_RECEIPT_FINGERPRINT,
            )
        );
    }

    #[test]
    fn canonical_receipts_reject_malformed_stale_and_non_redacted_material() {
        let malformed = decode_canonical_execution_receipt(
            b"not-canonical-preserves",
            PreservesLimits::default(),
        )
        .expect_err("malformed canonical bytes must fail closed");
        let mut stale = empty_execution_receipt();
        stale.schema_version = UNSUPPORTED_RECEIPT_SCHEMA_VERSION;
        let stale_error = canonicalize_execution_receipt(&stale, PreservesLimits::default())
            .expect_err("unsupported receipt schema must fail closed");

        let sensitive_values = [
            "Bearer private-token",
            "token=private-token",
            "raw_row=alice,123",
            "sensitive_column=ssn",
            "/home/operator/private.csv",
            "https://private.example/data",
        ];
        for sensitive in sensitive_values {
            let mut receipt = empty_execution_receipt();
            receipt.diagnostics = vec![sensitive.to_string()];
            let error = canonicalize_execution_receipt(&receipt, PreservesLimits::default())
                .expect_err("non-redacted receipt material must fail closed");
            assert!(matches!(
                error,
                AuditReceiptError::NonRedactedMaterial { .. }
            ));
        }

        assert!(matches!(malformed, AuditReceiptError::Preserves(_)));
        assert_eq!(
            stale_error,
            AuditReceiptError::UnsupportedReceiptSchemaVersion {
                expected: EXECUTION_RECEIPT_SCHEMA_VERSION,
                actual: UNSUPPORTED_RECEIPT_SCHEMA_VERSION,
            }
        );
    }

    #[test]
    fn canonical_receipt_support_keeps_json_projection_unchanged() {
        let receipt = empty_execution_receipt();
        let before = serde_json::to_vec(&receipt).expect("JSON receipt should serialize");
        let _identity = canonicalize_execution_receipt(&receipt, PreservesLimits::default())
            .expect("redacted receipt should canonicalize");
        let after = serde_json::to_vec(&receipt).expect("JSON receipt should still serialize");

        assert_eq!(before, after);
        assert_eq!(
            serde_json::from_slice::<ExecutionReceipt>(&after)
                .expect("JSON receipt should still deserialize"),
            receipt
        );
    }

    #[test]
    fn receipt_options_record_output_overwrite_authority() {
        let denied = receipt_options(&ExecutionOptions::default());
        let allowed = receipt_options(&ExecutionOptions {
            allow_output_overwrite: true,
            ..ExecutionOptions::default()
        });

        assert!(!denied.allow_output_overwrite);
        assert!(allowed.allow_output_overwrite);
    }

    #[test]
    fn receipt_options_record_proof_mode_identity_for_complete_request() {
        let receipt = receipt_options(&proof_mode_options());

        assert!(receipt.proof_mode);
        assert_eq!(receipt.proof_mode_identity, PROOF_MODE_IDENTITY);
        assert!(receipt.has_execution_facts);
        assert!(receipt.require_explicit_execution_timestamp);
    }

    #[test]
    fn receipt_options_record_compatibility_identity_without_proof_facts() {
        let mut options = timestamped_options();
        options.require_explicit_execution_timestamp = true;
        let receipt = receipt_options(&options);

        assert!(!receipt.proof_mode);
        assert_eq!(receipt.proof_mode_identity, COMPATIBILITY_MODE_IDENTITY);
        assert!(!receipt.has_execution_facts);
        assert!(receipt.require_explicit_execution_timestamp);
    }

    #[test]
    fn nested_json_dataframe_digest_is_stable() -> Result<(), Box<dyn std::error::Error>> {
        let dataframe = crate::executor::data_loading::load_json_from_bytes(
            br#"[{"id":1,"profile":{"name":"alpha"},"tags":["red","blue"]},{"id":2,"profile":null,"tags":[]}]"#,
        )?;

        let first = audit_digest_dataframe(&dataframe)?;
        let second = audit_digest_dataframe(&dataframe)?;

        assert_eq!(first, second);
        assert_eq!(first.algorithm, AUDIT_DIGEST_ALGORITHM);
        Ok(())
    }

    #[test]
    fn dataframe_digest_is_full_width_and_stable() -> Result<(), AuditReceiptError> {
        let df = df!("name" => &["a", "b"], "value" => &[1_i64, 2_i64]).unwrap();
        let first = audit_digest_dataframe(&df)?;
        let second = audit_digest_dataframe(&df)?;

        assert_eq!(first, second);
        assert_eq!(first.algorithm, AUDIT_DIGEST_ALGORITHM);
        assert_eq!(first.hex.len(), 64);
        Ok(())
    }

    #[test]
    fn dataframe_digest_changes_with_content() -> Result<(), AuditReceiptError> {
        let first = df!("value" => &[1_i64]).unwrap();
        let second = df!("value" => &[2_i64]).unwrap();

        assert_ne!(
            audit_digest_dataframe(&first)?.hex,
            audit_digest_dataframe(&second)?.hex
        );
        Ok(())
    }

    #[test]
    fn receipt_diagnostics_are_canonicalized() {
        let diagnostics = vec![
            "zeta warning".to_string(),
            "alpha warning".to_string(),
            "alpha warning".to_string(),
        ];

        assert_eq!(
            canonical_diagnostics(&diagnostics),
            vec![
                "alpha warning".to_string(),
                "alpha warning".to_string(),
                IN_MEMORY_ENGINE_POLICY_CONTEXT.to_string(),
                "zeta warning".to_string()
            ]
        );
        assert_eq!(
            canonical_diagnostics(&[IN_MEMORY_ENGINE_POLICY_CONTEXT.to_string()]),
            vec![IN_MEMORY_ENGINE_POLICY_CONTEXT.to_string()]
        );
    }

    #[test]
    fn successful_receipts_are_deterministic() {
        let pipeline = Pipeline::new();
        let df = df!("name" => &["a", "b"], "value" => &[1_i64, 2_i64]).unwrap();
        let shared = SharedDataFrame::from(df);
        let options = timestamped_options();
        let facts = ExecutionFacts::default();
        let plan = empty_execution_plan();
        let diagnostics = vec!["zeta".to_string(), "alpha".to_string()];
        let first = build_execution_receipt(ExecutionReceiptInput {
            pipeline: &pipeline,
            final_output: &shared,
            options: &options,
            facts: &facts,
            plan: &plan,
            cache: CacheAuditSummary { hits: 1, misses: 2 },
            diagnostics: &diagnostics,
        })
        .unwrap();
        let second = build_execution_receipt(ExecutionReceiptInput {
            pipeline: &pipeline,
            final_output: &shared,
            options: &options,
            facts: &facts,
            plan: &plan,
            cache: CacheAuditSummary { hits: 1, misses: 2 },
            diagnostics: &diagnostics,
        })
        .unwrap();

        assert_eq!(first.run_id, second.run_id);
        assert_eq!(first.pipeline_digest, second.pipeline_digest);
        assert_eq!(
            first.pipeline_behavior_digest,
            second.pipeline_behavior_digest
        );
        assert_eq!(
            first.pipeline_behavior_digest.canonicalization,
            "seaglass.pipeline-behavior.v1"
        );
        assert_eq!(first.pipeline_behavior_digest.hex.len(), 64);
        assert_eq!(first.execution_options_digest.hex.len(), 64);
        assert_eq!(first.output_digest, second.output_digest);
        assert_eq!(
            first.diagnostics,
            vec![
                "alpha".to_string(),
                IN_MEMORY_ENGINE_POLICY_CONTEXT.to_string(),
                "zeta".to_string()
            ]
        );
        assert_eq!(first.nodes, second.nodes);
    }

    #[test]
    fn execution_receipt_records_supported_file_artifact_decision() {
        let pipeline = Pipeline::new();
        let df = df!("value" => &[1_i64]).unwrap();
        let shared = SharedDataFrame::from(df);
        let options = timestamped_options();
        let facts = ExecutionFacts {
            file_artifacts: vec![FileArtifactFact {
                direction: FileArtifactDirection::Source,
                format: "xml".to_string(),
                platform: "native".to_string(),
                artifact_identity: "input.xml".to_string(),
                support_decision: "supported".to_string(),
                digest_algorithm: Some(AUDIT_DIGEST_ALGORITHM.to_string()),
                digest_hex: Some("a".repeat(64)),
                unavailable_reason: None,
            }],
            ..ExecutionFacts::default()
        };
        let receipt = build_execution_receipt(ExecutionReceiptInput {
            pipeline: &pipeline,
            final_output: &shared,
            options: &options,
            facts: &facts,
            plan: &empty_execution_plan(),
            cache: CacheAuditSummary { hits: 0, misses: 0 },
            diagnostics: &[],
        })
        .unwrap();

        let artifact = receipt
            .facts
            .file_artifacts
            .first()
            .expect("supported source artifact should be recorded");
        assert_eq!(artifact.direction, "source");
        assert_eq!(artifact.format, "xml");
        assert_eq!(artifact.artifact_identity, "input.xml");
        assert_eq!(artifact.support_decision, "supported");
        assert_eq!(
            artifact.digest.as_ref().unwrap().algorithm,
            AUDIT_DIGEST_ALGORITHM
        );
    }

    #[test]
    fn failure_receipt_records_unsupported_file_artifact_reason() {
        let pipeline = Pipeline::new();
        let options = timestamped_options();
        let facts = ExecutionFacts {
            file_artifacts: vec![FileArtifactFact {
                direction: FileArtifactDirection::Sink,
                format: "yaml".to_string(),
                platform: "native".to_string(),
                artifact_identity: "output.yaml".to_string(),
                support_decision: "unsupported: format is not part of the CSV/Parquet/Excel/JSON/generated XML tabular source/sink matrix".to_string(),
                digest_algorithm: None,
                digest_hex: None,
                unavailable_reason: Some("unsupported format was rejected before writing".to_string()),
            }],
            ..ExecutionFacts::default()
        };
        let failure = build_execution_failure(ExecutionFailureInput {
            pipeline: &pipeline,
            options: &options,
            facts: &facts,
            failed_phase: "validate",
            error: "unsupported YAML tabular sink",
            diagnostics: &[],
        })
        .unwrap();

        let artifact = failure
            .receipt
            .facts
            .file_artifacts
            .first()
            .expect("unsupported sink artifact should be recorded");
        assert_eq!(artifact.direction, "sink");
        assert_eq!(artifact.format, "yaml");
        assert_eq!(artifact.artifact_identity, "output.yaml");
        assert!(
            artifact
                .support_decision
                .starts_with("unsupported: format is not part")
        );
        assert_eq!(
            artifact.unavailable_reason.as_deref(),
            Some("unsupported format was rejected before writing")
        );
    }

    #[test]
    fn preserves_rejection_receipt_cannot_claim_a_committed_tabular_artifact() {
        let pipeline = Pipeline::new();
        let options = timestamped_options();
        let reason = seaglass_data_io::file_formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON;
        let facts = ExecutionFacts {
            file_artifacts: vec![FileArtifactFact {
                direction: FileArtifactDirection::Sink,
                format: "prb".to_string(),
                platform: "native".to_string(),
                artifact_identity: "output.prb".to_string(),
                support_decision: format!("unsupported: {reason}"),
                digest_algorithm: None,
                digest_hex: None,
                unavailable_reason: Some(
                    "Preserves tabular sink was rejected before file creation or truncation"
                        .to_string(),
                ),
            }],
            ..ExecutionFacts::default()
        };
        let failure = build_execution_failure(ExecutionFailureInput {
            pipeline: &pipeline,
            options: &options,
            facts: &facts,
            failed_phase: "validate",
            error: reason,
            diagnostics: &[],
        })
        .expect("unsupported Preserves receipt should build");

        let artifact = failure
            .receipt
            .facts
            .file_artifacts
            .first()
            .expect("unsupported Preserves sink should be recorded");
        assert_eq!(artifact.support_decision, format!("unsupported: {reason}"));
        assert!(artifact.digest.is_none());
        assert_eq!(
            artifact.unavailable_reason.as_deref(),
            Some("Preserves tabular sink was rejected before file creation or truncation")
        );
    }

    #[test]
    fn receipt_exposes_execution_time_and_cache_counters_not_storage_timestamp() {
        let pipeline = Pipeline::new();
        let df = df!("value" => &[1_i64]).unwrap();
        let shared = SharedDataFrame::from(df);
        let options = timestamped_options();
        let facts = ExecutionFacts::default();
        let plan = empty_execution_plan();
        let diagnostics = Vec::new();

        let receipt = build_execution_receipt(ExecutionReceiptInput {
            pipeline: &pipeline,
            final_output: &shared,
            options: &options,
            facts: &facts,
            plan: &plan,
            cache: CacheAuditSummary { hits: 3, misses: 4 },
            diagnostics: &diagnostics,
        })
        .unwrap();
        let json = serde_json::to_value(&receipt).unwrap();
        let object = json
            .as_object()
            .expect("receipt should serialize as object");

        assert!(object.contains_key("execution_timestamp"));
        assert_eq!(json["cache_hits"], 3);
        assert_eq!(json["cache_misses"], 4);
        assert!(!object.contains_key("cache_timestamp"));
        assert!(!object.contains_key("cache_timestamp_secs"));
        assert!(!object.contains_key("storage_timestamp"));
    }

    #[test]
    fn run_id_serialization_failure_is_structured_error() {
        let error =
            run_id_from_serialized_bytes(Err(serde_json::Error::io(std::io::Error::other("boom"))))
                .unwrap_err();

        assert_eq!(
            error,
            AuditReceiptError::RunIdSerialization("boom".to_string())
        );
    }

    #[test]
    fn pipeline_digest_serialization_failure_is_structured_error() {
        let pipeline = Pipeline::new();
        let spec = pipeline.durable_spec();

        let error = digest_pipeline_spec_with_serializer(&spec, |_| {
            Err(serde_json::Error::io(std::io::Error::other("digest boom")))
        })
        .unwrap_err();

        assert_eq!(
            error,
            AuditReceiptError::PipelineDigestSerialization("digest boom".to_string())
        );
    }

    #[test]
    fn receipt_builders_fail_closed_without_execution_timestamp() {
        let pipeline = Pipeline::new();
        let df = df!("value" => &[1_i64]).unwrap();
        let shared = SharedDataFrame::from(df);
        let options = ExecutionOptions::default();
        let facts = ExecutionFacts::default();
        let plan = empty_execution_plan();
        let diagnostics = Vec::new();

        let receipt_error = build_execution_receipt(ExecutionReceiptInput {
            pipeline: &pipeline,
            final_output: &shared,
            options: &options,
            facts: &facts,
            plan: &plan,
            cache: CacheAuditSummary { hits: 0, misses: 0 },
            diagnostics: &diagnostics,
        })
        .unwrap_err();

        let failure_error = build_execution_failure(ExecutionFailureInput {
            pipeline: &pipeline,
            options: &options,
            facts: &facts,
            failed_phase: "validate",
            error: "missing timestamp",
            diagnostics: &diagnostics,
        })
        .unwrap_err();

        assert_eq!(receipt_error, AuditReceiptError::MissingExecutionTimestamp);
        assert_eq!(failure_error, AuditReceiptError::MissingExecutionTimestamp);
    }

    #[test]
    fn node_execution_state_uses_canonical_values_without_debug_fallback() {
        use seaglass_types::pipeline::NodeExecutionState;

        assert_eq!(
            receipt_node_execution_state("node", &NodeExecutionState::Idle).unwrap(),
            "idle"
        );
        assert_eq!(
            receipt_node_execution_state("node", &NodeExecutionState::Error("boom".to_string()))
                .unwrap(),
            "error"
        );
    }

    #[test]
    fn failure_receipt_preserves_structured_error_and_redaction_diagnostics() {
        let pipeline = Pipeline::new();
        let options = timestamped_options();
        let facts = ExecutionFacts::default();
        let diagnostics = vec![
            "redacted credential-ref material absent from receipt".to_string(),
            "missing node output digest before mutation".to_string(),
        ];

        let failure = build_execution_failure(ExecutionFailureInput {
            pipeline: &pipeline,
            options: &options,
            facts: &facts,
            failed_phase: "validate",
            error: "audit input rejected",
            diagnostics: &diagnostics,
        })
        .unwrap();

        assert_eq!(failure.error, "audit input rejected");
        assert_eq!(failure.receipt.failed_phase, "validate");
        assert_eq!(failure.receipt.error, "audit input rejected");
        assert_eq!(
            failure.receipt.pipeline_digest.algorithm,
            AUDIT_DIGEST_ALGORITHM
        );
        assert_eq!(failure.receipt.pipeline_digest.hex.len(), 64);
        assert_eq!(failure.receipt.pipeline_behavior_digest.hex.len(), 64);
        assert_eq!(failure.receipt.execution_options_digest.hex.len(), 64);
        assert_eq!(
            failure.receipt.diagnostics,
            vec![
                "missing node output digest before mutation".to_string(),
                IN_MEMORY_ENGINE_POLICY_CONTEXT.to_string(),
                "redacted credential-ref material absent from receipt".to_string()
            ]
        );
    }
}
