//! Redaction-safe pipeline execution decision reports.
//!
//! Functional core: all semantic action/reason codes are derived from explicit
//! planner, option, fact, and node-state inputs. No filesystem, cache, Polars,
//! logging, clock, or UI work happens in this module.

use serde::{Deserialize, Serialize};

use crate::schema::{Node, NodeExecutionState, Pipeline};
use seaglass_kernel::pipeline::input::InputSource;

use super::materialization::MaterializationPolicy;
use super::planner::{
    ExecutionFacts, ExecutionPlan, FactSource, FileArtifactDirection, PolicyOutcome,
    SchedulerPolicy, SinkPolicy, StreamingChunkEstimate, StreamingExecutionMode,
};
use super::ExecutionOptions;

const DECISION_REPORT_SCHEMA_VERSION: u32 = 1;
const FACT_FIRST_INPUT_SIZE: &str = "first_input_file_size_bytes";
const FACT_STREAMING_CHUNK_ESTIMATE: &str = "streaming_chunk_estimate";
const FACT_FILE_ARTIFACT: &str = "file_artifact";
const DIAGNOSTIC_FACT_UNKNOWN: &str = "fact_unknown";
const DIAGNOSTIC_PLAN_DOWNGRADED: &str = "plan_downgraded";
const DIAGNOSTIC_CACHE_REPLAY_REJECTED: &str = "cache_replay_rejected";
const CACHE_REPLAY_DIAGNOSTIC_PREFIX: &str = "cache_replay_rejected";
const CACHE_REPLAY_NODE_PREFIX: &str = "node=";
const CACHE_REPLAY_REASON_PREFIX: &str = "reason=";
const CACHE_REPLAY_FIELD_PREFIX: &str = "field=";
const DEFAULT_TRANSFORMATION_FAMILY: &str = "none";

/// Whether the report describes real execution or a side-effect-free preflight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionReportMode {
    /// Report was produced before node execution.
    Preflight,
    /// Report was produced after node execution completed.
    Executed,
}

/// Stable report shape consumed by runtime, CLI, and UI/viewmodel shells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionDecisionReport {
    /// Schema version for additive report evolution.
    pub schema_version: u32,
    /// Report production mode.
    pub mode: DecisionReportMode,
    /// Top-level planner and policy decision.
    pub plan: PlanDecision,
    /// Ordered node decisions in planner execution order.
    pub nodes: Vec<NodeDecision>,
    /// Bounded redaction-safe diagnostics for unknown facts or downgrades.
    pub diagnostics: Vec<DecisionDiagnostic>,
}

impl ExecutionDecisionReport {
    /// Empty compatibility report used for defaults and tests that construct
    /// legacy execution results directly.
    pub fn empty(mode: DecisionReportMode) -> Self {
        Self {
            schema_version: DECISION_REPORT_SCHEMA_VERSION,
            mode,
            plan: PlanDecision::default(),
            nodes: Vec::new(),
            diagnostics: Vec::new(),
        }
    }
}

impl Default for ExecutionDecisionReport {
    fn default() -> Self {
        Self::empty(DecisionReportMode::Executed)
    }
}

/// Top-level execution-plan decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanDecision {
    pub outcome: PlanOutcomeDecision,
    pub scheduler: SchedulerDecision,
    pub sink: SinkDecision,
    pub allow_output_overwrite: bool,
    pub materialization: MaterializationDecision,
    pub streaming_mode: StreamingModeDecision,
    pub fact_summary: FactSummary,
}

impl Default for PlanDecision {
    fn default() -> Self {
        Self {
            outcome: PlanOutcomeDecision::Supported,
            scheduler: SchedulerDecision::Sequential,
            sink: SinkDecision::Memory,
            allow_output_overwrite: false,
            materialization: MaterializationDecision::Checkpoint,
            streaming_mode: StreamingModeDecision::default(),
            fact_summary: FactSummary::default(),
        }
    }
}

/// Planner outcome code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanOutcomeDecision {
    Supported,
    SupportedWithBarriers,
    Downgraded { reason: String },
}

/// Scheduler policy code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SchedulerDecision {
    Sequential,
    Parallel,
}

/// Sink policy code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SinkDecision {
    Memory,
    NativeFile,
    StreamingFile,
    ProviderEndpoint,
}

/// Materialization policy code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterializationDecision {
    Lazy,
    Eager,
    Checkpoint,
    Streaming,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamingModeDecision {
    pub mode: StreamingModeCode,
    pub reason: String,
}

impl Default for StreamingModeDecision {
    fn default() -> Self {
        Self {
            mode: StreamingModeCode::Memory,
            reason: "streaming was not requested or selected".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamingModeCode {
    Memory,
    ChunkedOutputCompatibility,
    SourceBounded,
}

/// Summary of shell-supplied and unavailable facts that affected planning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactSummary {
    pub first_input_file_size_source: FactSourceDecision,
    pub first_input_file_size_available: bool,
    pub streaming_chunk_estimate_available: bool,
    pub file_artifact_count: usize,
}

impl Default for FactSummary {
    fn default() -> Self {
        Self {
            first_input_file_size_source: FactSourceDecision::NotSupplied,
            first_input_file_size_available: false,
            streaming_chunk_estimate_available: false,
            file_artifact_count: 0,
        }
    }
}

/// Fact provenance code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactSourceDecision {
    NotSupplied,
    CallerSupplied,
    CapturedAtShell,
}

/// Per-node semantic decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDecision {
    pub node_id: String,
    pub transformation_family: String,
    pub action: NodeActionCode,
    pub reason: NodeReasonCode,
    pub materialization: MaterializationDecision,
    pub input_provenance: InputProvenanceCode,
    pub validation: ValidationDecision,
    pub cache: CacheDecision,
    pub sink: NodeSinkDecision,
}

/// Stable action code for one node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeActionCode {
    WouldRun,
    Ran,
    Cached,
    Rejected,
    NotReached,
}

/// Stable reason code for one node action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeReasonCode {
    PreflightPlanned,
    ExecutionCompleted,
    CacheHit,
    NodeError,
    ExecutionNotReached,
}

/// Primary input provenance class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputProvenanceCode {
    Original,
    File,
    Node,
    NodeUnmatched,
}

/// Validation decision/status for one node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationDecision {
    pub status: ValidationStatusCode,
    pub error_count: usize,
    pub warning_count: usize,
}

/// Stable validation status code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationStatusCode {
    NotApplicable,
    NotChecked,
    Passed,
    Warned,
    Failed,
}

/// Cache/reuse decision for one node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheDecision {
    pub status: CacheStatusCode,
    pub reason: CacheReasonCode,
    pub identity_fingerprint: Option<String>,
}

/// Stable cache status code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheStatusCode {
    Eligible,
    Hit,
    Miss,
    Bypassed,
    NotApplicable,
}

/// Stable cache reason code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheReasonCode {
    EligibleForLookup,
    CacheHit,
    CacheMissOrFreshExecution,
    CacheDisabled,
    NonEagerMaterialization,
    ValidationPresent,
    ConditionalSplit,
}

/// Sink decision scoped to one node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeSinkDecision {
    NotApplicable,
    MemoryOnly,
    NativeFileAllowed,
    StreamingFileAllowed,
    ProviderEndpointAllowed,
}

/// Redaction-safe report diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionDiagnostic {
    pub code: String,
    pub field: String,
    pub message: String,
}

/// Explicit inputs for report construction.
pub struct DecisionReportInput<'a> {
    pub pipeline: &'a Pipeline,
    pub plan: &'a ExecutionPlan,
    pub options: &'a ExecutionOptions,
    pub facts: &'a ExecutionFacts,
    pub mode: DecisionReportMode,
    pub diagnostics: &'a [String],
}

/// Functional core: build a deterministic redaction-safe decision report.
pub fn build_execution_decision_report(input: DecisionReportInput<'_>) -> ExecutionDecisionReport {
    let mut diagnostics = fact_diagnostics(input.facts);
    diagnostics.extend(plan_diagnostics(&input.plan.outcome));
    diagnostics.extend(
        input
            .diagnostics
            .iter()
            .map(String::as_str)
            .map(execution_diagnostic),
    );

    ExecutionDecisionReport {
        schema_version: DECISION_REPORT_SCHEMA_VERSION,
        mode: input.mode,
        plan: plan_decision(input.plan, input.facts),
        nodes: node_decisions(input),
        diagnostics,
    }
}

fn plan_decision(plan: &ExecutionPlan, facts: &ExecutionFacts) -> PlanDecision {
    PlanDecision {
        outcome: plan_outcome_decision(&plan.outcome),
        scheduler: scheduler_decision(plan.scheduler),
        sink: sink_decision(plan.sink),
        allow_output_overwrite: plan.sink_plan.allow_overwrite,
        materialization: materialization_decision(plan.materialization),
        streaming_mode: streaming_mode_decision(plan),
        fact_summary: fact_summary(facts),
    }
}

fn plan_outcome_decision(outcome: &PolicyOutcome) -> PlanOutcomeDecision {
    match outcome {
        PolicyOutcome::Supported => PlanOutcomeDecision::Supported,
        PolicyOutcome::SupportedWithBarriers => PlanOutcomeDecision::SupportedWithBarriers,
        PolicyOutcome::Downgraded { reason } => PlanOutcomeDecision::Downgraded {
            reason: reason.clone(),
        },
    }
}

fn scheduler_decision(scheduler: SchedulerPolicy) -> SchedulerDecision {
    match scheduler {
        SchedulerPolicy::Sequential => SchedulerDecision::Sequential,
        SchedulerPolicy::Parallel { .. } => SchedulerDecision::Parallel,
    }
}

fn streaming_mode_decision(plan: &ExecutionPlan) -> StreamingModeDecision {
    StreamingModeDecision {
        mode: match plan.streaming_mode.mode {
            StreamingExecutionMode::Memory => StreamingModeCode::Memory,
            StreamingExecutionMode::ChunkedOutputCompatibility => {
                StreamingModeCode::ChunkedOutputCompatibility
            }
            StreamingExecutionMode::SourceBounded => StreamingModeCode::SourceBounded,
        },
        reason: plan.streaming_mode.reason.clone(),
    }
}

fn sink_decision(sink: SinkPolicy) -> SinkDecision {
    match sink {
        SinkPolicy::Memory => SinkDecision::Memory,
        SinkPolicy::NativeFile => SinkDecision::NativeFile,
        SinkPolicy::StreamingFile => SinkDecision::StreamingFile,
        SinkPolicy::ProviderEndpoint => SinkDecision::ProviderEndpoint,
    }
}

fn materialization_decision(policy: MaterializationPolicy) -> MaterializationDecision {
    match policy {
        MaterializationPolicy::Lazy => MaterializationDecision::Lazy,
        MaterializationPolicy::Eager => MaterializationDecision::Eager,
        MaterializationPolicy::Checkpoint => MaterializationDecision::Checkpoint,
        MaterializationPolicy::Streaming => MaterializationDecision::Streaming,
    }
}

fn fact_summary(facts: &ExecutionFacts) -> FactSummary {
    FactSummary {
        first_input_file_size_source: fact_source_decision(&facts.first_input_file_size_source),
        first_input_file_size_available: facts.first_input_file_size_bytes.is_some(),
        streaming_chunk_estimate_available: matches!(
            facts.streaming_chunk_estimate,
            StreamingChunkEstimate::Known { .. }
        ),
        file_artifact_count: facts.file_artifacts.len(),
    }
}

fn fact_source_decision(source: &FactSource) -> FactSourceDecision {
    match source {
        FactSource::NotSupplied => FactSourceDecision::NotSupplied,
        FactSource::CallerSupplied => FactSourceDecision::CallerSupplied,
        FactSource::CapturedAtShell => FactSourceDecision::CapturedAtShell,
    }
}

fn node_decisions(input: DecisionReportInput<'_>) -> Vec<NodeDecision> {
    let mut decisions = Vec::with_capacity(input.pipeline.pipeline.len());
    for group in &input.plan.groups {
        for node_id in &group.node_ids {
            if let Some(node) = input
                .pipeline
                .pipeline
                .iter()
                .find(|node| node.id == *node_id)
            {
                decisions.push(node_decision(node, input.plan, input.options, input.mode));
            }
        }
    }
    decisions
}

fn node_decision(
    node: &Node,
    plan: &ExecutionPlan,
    options: &ExecutionOptions,
    mode: DecisionReportMode,
) -> NodeDecision {
    NodeDecision {
        node_id: node.id.to_string(),
        transformation_family: transformation_family(node),
        action: node_action(node, mode),
        reason: node_reason(node, mode),
        materialization: materialization_decision(plan.materialization),
        input_provenance: input_provenance(&node.input_source),
        validation: validation_decision(node, mode),
        cache: cache_decision(node, plan, options, mode),
        sink: node_sink_decision(node, plan),
    }
}

fn transformation_family(node: &Node) -> String {
    node.transformations
        .iter()
        .find(|transformation| transformation.enabled)
        .map(|transformation| transformation.type_name.as_str().to_string())
        .unwrap_or_else(|| DEFAULT_TRANSFORMATION_FAMILY.to_string())
}

fn node_action(node: &Node, mode: DecisionReportMode) -> NodeActionCode {
    if mode == DecisionReportMode::Preflight {
        return NodeActionCode::WouldRun;
    }
    match &node.execution_state {
        NodeExecutionState::Completed => NodeActionCode::Ran,
        NodeExecutionState::Cached => NodeActionCode::Cached,
        NodeExecutionState::Error(_) => NodeActionCode::Rejected,
        NodeExecutionState::Idle | NodeExecutionState::Running => NodeActionCode::NotReached,
    }
}

fn node_reason(node: &Node, mode: DecisionReportMode) -> NodeReasonCode {
    if mode == DecisionReportMode::Preflight {
        return NodeReasonCode::PreflightPlanned;
    }
    match &node.execution_state {
        NodeExecutionState::Completed => NodeReasonCode::ExecutionCompleted,
        NodeExecutionState::Cached => NodeReasonCode::CacheHit,
        NodeExecutionState::Error(_) => NodeReasonCode::NodeError,
        NodeExecutionState::Idle | NodeExecutionState::Running => {
            NodeReasonCode::ExecutionNotReached
        }
    }
}

fn input_provenance(source: &InputSource) -> InputProvenanceCode {
    match source {
        InputSource::Original => InputProvenanceCode::Original,
        InputSource::File => InputProvenanceCode::File,
        InputSource::Node(_) => InputProvenanceCode::Node,
        InputSource::NodeUnmatched(_) => InputProvenanceCode::NodeUnmatched,
    }
}

fn validation_decision(node: &Node, mode: DecisionReportMode) -> ValidationDecision {
    if node.validations.is_empty() {
        return ValidationDecision {
            status: ValidationStatusCode::NotApplicable,
            error_count: 0,
            warning_count: 0,
        };
    }
    if mode == DecisionReportMode::Preflight {
        return ValidationDecision {
            status: ValidationStatusCode::NotChecked,
            error_count: 0,
            warning_count: 0,
        };
    }
    let Some(report) = node.validation_report.as_ref() else {
        return ValidationDecision {
            status: ValidationStatusCode::NotChecked,
            error_count: 0,
            warning_count: 0,
        };
    };
    let counts = report.issue_counts();
    let error_count = counts.errors;
    let warning_count = counts.warnings;
    let status = if error_count > 0 {
        ValidationStatusCode::Failed
    } else if warning_count > 0 {
        ValidationStatusCode::Warned
    } else {
        ValidationStatusCode::Passed
    };
    ValidationDecision {
        status,
        error_count,
        warning_count,
    }
}

fn cache_decision(
    node: &Node,
    plan: &ExecutionPlan,
    options: &ExecutionOptions,
    mode: DecisionReportMode,
) -> CacheDecision {
    if !options.enable_cache {
        return cache_status(
            CacheStatusCode::NotApplicable,
            CacheReasonCode::CacheDisabled,
            None,
        );
    }
    if plan.materialization != MaterializationPolicy::Eager {
        return cache_status(
            CacheStatusCode::NotApplicable,
            CacheReasonCode::NonEagerMaterialization,
            None,
        );
    }
    if !node.validations.is_empty() {
        return cache_status(
            CacheStatusCode::Bypassed,
            CacheReasonCode::ValidationPresent,
            Some(node_identity_fingerprint(node)),
        );
    }
    if node.has_enabled_conditional_split() {
        return cache_status(
            CacheStatusCode::Bypassed,
            CacheReasonCode::ConditionalSplit,
            Some(node_identity_fingerprint(node)),
        );
    }
    if mode == DecisionReportMode::Preflight {
        return cache_status(
            CacheStatusCode::Eligible,
            CacheReasonCode::EligibleForLookup,
            Some(node_identity_fingerprint(node)),
        );
    }
    match node.execution_state {
        NodeExecutionState::Cached => cache_status(
            CacheStatusCode::Hit,
            CacheReasonCode::CacheHit,
            Some(node_identity_fingerprint(node)),
        ),
        _ => cache_status(
            CacheStatusCode::Miss,
            CacheReasonCode::CacheMissOrFreshExecution,
            Some(node_identity_fingerprint(node)),
        ),
    }
}

fn cache_status(
    status: CacheStatusCode,
    reason: CacheReasonCode,
    identity_fingerprint: Option<String>,
) -> CacheDecision {
    CacheDecision {
        status,
        reason,
        identity_fingerprint,
    }
}

fn node_identity_fingerprint(node: &Node) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"seaglass:execution-decision-report:node:v1");
    hasher.update(node.id.as_bytes());
    hasher.update(node.name.as_bytes());
    for transformation in &node.transformations {
        hasher.update(transformation.type_name.as_str().as_bytes());
        hasher.update(&[u8::from(transformation.enabled)]);
    }
    format!("blake3:{}", hasher.finalize().to_hex())
}

fn node_sink_decision(node: &Node, plan: &ExecutionPlan) -> NodeSinkDecision {
    if plan.sink == SinkPolicy::Memory {
        return NodeSinkDecision::MemoryOnly;
    }
    let is_last_planned_node = plan
        .groups
        .last()
        .and_then(|group| group.node_ids.last())
        .is_some_and(|last_id| last_id == node.id.as_str());
    if is_last_planned_node {
        return match plan.sink {
            SinkPolicy::Memory => NodeSinkDecision::MemoryOnly,
            SinkPolicy::NativeFile => NodeSinkDecision::NativeFileAllowed,
            SinkPolicy::StreamingFile => NodeSinkDecision::StreamingFileAllowed,
            SinkPolicy::ProviderEndpoint => NodeSinkDecision::ProviderEndpointAllowed,
        };
    }
    NodeSinkDecision::NotApplicable
}

fn execution_diagnostic(message: &str) -> DecisionDiagnostic {
    if let Some(diagnostic) = parse_cache_replay_diagnostic(message) {
        return DecisionDiagnostic {
            code: DIAGNOSTIC_CACHE_REPLAY_REJECTED.to_string(),
            field: diagnostic.field_name(),
            message: diagnostic.reason,
        };
    }
    DecisionDiagnostic {
        code: "execution_diagnostic".to_string(),
        field: "execution".to_string(),
        message: message.to_owned(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CacheReplayDiagnostic {
    node_id: String,
    reason: String,
    provenance_field: Option<String>,
}

impl CacheReplayDiagnostic {
    fn field_name(&self) -> String {
        self.provenance_field
            .as_ref()
            .map(|field| format!("cache.{}.{}", self.node_id, field))
            .unwrap_or_else(|| format!("cache.{}", self.node_id))
    }
}

fn parse_cache_replay_diagnostic(message: &str) -> Option<CacheReplayDiagnostic> {
    let mut parts = message.split(':');
    if parts.next()? != CACHE_REPLAY_DIAGNOSTIC_PREFIX {
        return None;
    }
    let node = parts.next()?.strip_prefix(CACHE_REPLAY_NODE_PREFIX)?;
    let reason = parts.next()?.strip_prefix(CACHE_REPLAY_REASON_PREFIX)?;
    let provenance_field = match parts.next() {
        Some(field) => Some(field.strip_prefix(CACHE_REPLAY_FIELD_PREFIX)?),
        None => None,
    };
    if node.trim().is_empty()
        || reason.trim().is_empty()
        || provenance_field.is_some_and(|field| field.trim().is_empty())
        || parts.next().is_some()
    {
        return None;
    }
    Some(CacheReplayDiagnostic {
        node_id: node.to_string(),
        reason: reason.to_string(),
        provenance_field: provenance_field.map(ToString::to_string),
    })
}

fn fact_diagnostics(facts: &ExecutionFacts) -> Vec<DecisionDiagnostic> {
    let mut diagnostics = Vec::new();
    if facts.first_input_file_size_bytes.is_none() {
        diagnostics.push(DecisionDiagnostic {
            code: DIAGNOSTIC_FACT_UNKNOWN.to_string(),
            field: FACT_FIRST_INPUT_SIZE.to_string(),
            message: facts
                .first_input_file_size_unavailable_reason
                .clone()
                .unwrap_or_else(|| "input file size was not supplied".to_string()),
        });
    }
    if let StreamingChunkEstimate::Unknown { reason } = &facts.streaming_chunk_estimate {
        diagnostics.push(DecisionDiagnostic {
            code: DIAGNOSTIC_FACT_UNKNOWN.to_string(),
            field: FACT_STREAMING_CHUNK_ESTIMATE.to_string(),
            message: reason.clone(),
        });
    }
    for artifact in &facts.file_artifacts {
        if let Some(reason) = artifact.unavailable_reason.as_ref() {
            diagnostics.push(DecisionDiagnostic {
                code: DIAGNOSTIC_FACT_UNKNOWN.to_string(),
                field: file_artifact_field(artifact.direction),
                message: reason.clone(),
            });
        }
    }
    diagnostics
}

fn file_artifact_field(direction: FileArtifactDirection) -> String {
    let suffix = match direction {
        FileArtifactDirection::Source => "source",
        FileArtifactDirection::Sink => "sink",
    };
    format!("{FACT_FILE_ARTIFACT}.{suffix}")
}

fn plan_diagnostics(outcome: &PolicyOutcome) -> Vec<DecisionDiagnostic> {
    match outcome {
        PolicyOutcome::Downgraded { reason } => vec![DecisionDiagnostic {
            code: DIAGNOSTIC_PLAN_DOWNGRADED.to_string(),
            field: "plan_outcome".to_string(),
            message: reason.clone(),
        }],
        PolicyOutcome::Supported | PolicyOutcome::SupportedWithBarriers => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::executor::planner::{ExecutionFacts, FactSource, StreamingChunkEstimate};
    use crate::executor::{planner, ExecutionOptions, StreamingProgressFacts};
    use crate::schema::{NodeExecutionState, Pipeline};
    use seaglass_types::parsed::TransformationType;
    use seaglass_types::pipeline::{Node, Transformation};

    const TEST_NODE_ID: &str = "node_a";
    const TEST_NODE_NAME: &str = "Node A";
    const TEST_INPUT_SIZE_BYTES: u64 = 4096;
    const TEST_CHUNK_COUNT: usize = 2;

    fn pipeline_with_transform() -> Pipeline {
        let mut node = Node::new(
            (TEST_NODE_ID).try_into().expect("valid fixture ID"),
            TEST_NODE_NAME,
        );
        node.transformations.push(Transformation {
            type_name: TransformationType::RenameColumn,
            enabled: true,
            params: Some(HashMap::from([
                ("from".to_string(), "old".to_string()),
                ("to".to_string(), "new".to_string()),
            ])),
            ..Transformation::default()
        });
        let mut pipeline = Pipeline::new();
        pipeline.pipeline = vec![node];
        pipeline
    }

    fn known_facts() -> ExecutionFacts {
        ExecutionFacts {
            first_input_file_size_bytes: Some(TEST_INPUT_SIZE_BYTES),
            first_input_file_size_source: FactSource::CallerSupplied,
            first_input_file_size_unavailable_reason: None,
            streaming_chunk_estimate: StreamingChunkEstimate::Known {
                chunks: TEST_CHUNK_COUNT,
            },
            streaming_progress: StreamingProgressFacts::from_byte_metadata(
                TEST_INPUT_SIZE_BYTES,
                None,
            ),
            file_artifacts: Vec::new(),
        }
    }

    fn plan_for(
        pipeline: &Pipeline,
        options: &ExecutionOptions,
        facts: &ExecutionFacts,
    ) -> planner::ExecutionPlan {
        planner::build_execution_plan(pipeline, options, facts).expect("test plan should build")
    }

    #[test]
    fn preflight_report_names_planned_node_without_execution_state() {
        let pipeline = pipeline_with_transform();
        let facts = known_facts();
        let options = ExecutionOptions::default();
        let plan = plan_for(&pipeline, &options, &facts);

        let report = build_execution_decision_report(DecisionReportInput {
            pipeline: &pipeline,
            plan: &plan,
            options: &options,
            facts: &facts,
            mode: DecisionReportMode::Preflight,
            diagnostics: &[],
        });

        assert_eq!(report.schema_version, DECISION_REPORT_SCHEMA_VERSION);
        assert_eq!(report.mode, DecisionReportMode::Preflight);
        assert_eq!(report.nodes.len(), 1);
        assert_eq!(report.nodes[0].node_id, TEST_NODE_ID);
        assert_eq!(report.nodes[0].action, NodeActionCode::WouldRun);
        assert_eq!(report.nodes[0].reason, NodeReasonCode::PreflightPlanned);
        assert_eq!(
            report.nodes[0].validation.status,
            ValidationStatusCode::NotApplicable
        );
        assert_eq!(report.diagnostics.len(), 0);
    }

    #[test]
    fn executed_report_marks_cached_node_and_redacted_identity() {
        let mut pipeline = pipeline_with_transform();
        pipeline.pipeline[0].execution_state = NodeExecutionState::Cached;
        let facts = known_facts();
        let options = ExecutionOptions {
            enable_cache: true,
            fully_lazy_execution: false,
            ..ExecutionOptions::default()
        };
        let plan = plan_for(&pipeline, &options, &facts);

        let report = build_execution_decision_report(DecisionReportInput {
            pipeline: &pipeline,
            plan: &plan,
            options: &options,
            facts: &facts,
            mode: DecisionReportMode::Executed,
            diagnostics: &[],
        });

        let node = &report.nodes[0];
        assert_eq!(node.action, NodeActionCode::Cached);
        assert_eq!(node.cache.status, CacheStatusCode::Hit);
        assert_eq!(node.cache.reason, CacheReasonCode::CacheHit);
        let fingerprint = node
            .cache
            .identity_fingerprint
            .as_ref()
            .expect("cacheable node should include redacted identity");
        assert!(fingerprint.starts_with("blake3:"));
        assert!(!fingerprint.contains(TEST_NODE_NAME));
    }

    #[test]
    fn streaming_mode_is_reported_without_inferring_from_sink_side_effects() {
        let mut pipeline = pipeline_with_transform();
        pipeline.io.input =
            seaglass_kernel::pipeline::InputEndpoint::Files(vec!["source.csv".to_string()]);
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File("out.csv".to_string());
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
        let facts = known_facts();
        let options = ExecutionOptions {
            enable_streaming: true,
            streaming_config: Some(crate::streaming::StreamingConfig::default()),
            ..ExecutionOptions::default()
        };
        let plan = plan_for(&pipeline, &options, &facts);

        let report = build_execution_decision_report(DecisionReportInput {
            pipeline: &pipeline,
            plan: &plan,
            options: &options,
            facts: &facts,
            mode: DecisionReportMode::Preflight,
            diagnostics: &[],
        });

        assert_eq!(report.plan.sink, SinkDecision::StreamingFile);
        assert_eq!(
            report.plan.streaming_mode.mode,
            StreamingModeCode::SourceBounded
        );
        assert!(report
            .plan
            .streaming_mode
            .reason
            .contains("csv source to csv sink"));
    }

    #[test]
    fn cache_replay_diagnostics_are_reported_as_structured_cache_decisions() {
        let pipeline = pipeline_with_transform();
        let facts = known_facts();
        let options = ExecutionOptions::default();
        let plan = plan_for(&pipeline, &options, &facts);
        let diagnostics = vec![
            "cache_replay_rejected:node=node_a:reason=miss_or_expired".to_string(),
            "cache_replay_rejected:node=node_a:reason=provenance_missing".to_string(),
            "cache_replay_rejected:node=node_a:reason=provenance_mismatch:field=input_fingerprint.digest_hex".to_string(),
        ];

        let report = build_execution_decision_report(DecisionReportInput {
            pipeline: &pipeline,
            plan: &plan,
            options: &options,
            facts: &facts,
            mode: DecisionReportMode::Executed,
            diagnostics: &diagnostics,
        });

        let cache_diagnostics: Vec<_> = report
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == DIAGNOSTIC_CACHE_REPLAY_REJECTED)
            .collect();
        let reason_classes: Vec<&str> = cache_diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();

        assert_eq!(cache_diagnostics.len(), diagnostics.len());
        assert!(cache_diagnostics.iter().any(|diagnostic| {
            diagnostic.field == "cache.node_a"
                && (diagnostic.message == "miss_or_expired"
                    || diagnostic.message == "provenance_missing")
        }));
        assert!(cache_diagnostics.iter().any(|diagnostic| {
            diagnostic.field == "cache.node_a.input_fingerprint.digest_hex"
                && diagnostic.message == "provenance_mismatch"
        }));
        assert!(reason_classes.contains(&"miss_or_expired"));
        assert!(reason_classes.contains(&"provenance_missing"));
        assert!(reason_classes.contains(&"provenance_mismatch"));
    }

    #[test]
    fn missing_facts_are_reported_as_unknown_diagnostics() {
        let pipeline = pipeline_with_transform();
        let facts = ExecutionFacts::default();
        let options = ExecutionOptions::default();
        let plan = plan_for(&pipeline, &options, &facts);

        let report = build_execution_decision_report(DecisionReportInput {
            pipeline: &pipeline,
            plan: &plan,
            options: &options,
            facts: &facts,
            mode: DecisionReportMode::Preflight,
            diagnostics: &[],
        });

        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == DIAGNOSTIC_FACT_UNKNOWN && diagnostic.field == FACT_FIRST_INPUT_SIZE
        }));
        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == DIAGNOSTIC_FACT_UNKNOWN
                && diagnostic.field == FACT_STREAMING_CHUNK_ESTIMATE
        }));
        assert!(!serde_json::to_string(&report)
            .expect("report should serialize")
            .contains("secret"));
    }
}
