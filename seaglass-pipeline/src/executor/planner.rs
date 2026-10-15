use std::collections::{HashMap, HashSet};

use crate::dag::{NodeGroup, PipelineDag};
use crate::schema::Pipeline;
use seaglass_registry_model::{
    CrossNodeDependencyCapability, PlannerStreamingCapability, RegistryModelError,
    SharedSinkBoundsFacts, SharedSinkFormat, SharedSinkPolicyFacts, SharedSinkTargetFacts,
    SharedSinkTargetKind, SharedSinkWriteMode, TransformationCapabilitySnapshot,
    evaluate_shared_sink_policy, missing_planner_capability_error,
};
#[cfg(test)]
use seaglass_types::pipeline::{NodeRoleAuthority, NodeRoleKind, NodeRoleSchema};
use seaglass_types::pipeline::{NodeRoleFacts, NodeRoleMetadata, NodeRolePlan};
use seaglass_types::pipeline::{node_role_facts, plan_role_connection};

use super::materialization::MaterializationPolicy;
use super::{ExecutionOptions, ExecutorError};

const SOURCE_BOUNDED_FORMAT_CSV: &str = "csv";
const SOURCE_BOUNDED_STREAMING_SUPPORTED_REASON: &str =
    "csv source to csv sink supports source-bounded streaming";
const STREAMING_NOT_REQUESTED_REASON: &str = "streaming was not requested or selected";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulerPolicy {
    Sequential,
    Parallel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinkPolicy {
    Memory,
    NativeFile,
    StreamingFile,
    ProviderEndpoint,
}

/// Explicit sink plan that carries all shared admission facts before effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionSinkPlan {
    pub policy: SinkPolicy,
    pub target: SharedSinkTargetFacts,
    pub format: SharedSinkFormat,
    pub write_mode: SharedSinkWriteMode,
    pub allow_overwrite: bool,
    pub require_idempotency: bool,
    pub idempotency_key: Option<String>,
    pub supports_retry: bool,
    pub timeout_millis: Option<u64>,
    pub transaction_ref: Option<String>,
    pub bounds: SharedSinkBoundsFacts,
    pub accepted_schema_columns: Vec<String>,
    pub redaction_fields: Vec<String>,
    pub receipt_required: bool,
}

impl ExecutionSinkPlan {
    /// Functional core: project the execution plan into canonical shared policy facts.
    pub fn shared_policy_facts(&self) -> SharedSinkPolicyFacts {
        SharedSinkPolicyFacts {
            target: self.target.clone(),
            format: self.format,
            write_mode: self.write_mode,
            allow_overwrite: self.allow_overwrite,
            require_idempotency: self.require_idempotency,
            idempotency_key: self.idempotency_key.clone(),
            supports_retry: self.supports_retry,
            timeout_millis: self.timeout_millis,
            transaction_ref: self.transaction_ref.clone(),
            bounds: self.bounds,
            accepted_schema_columns: self.accepted_schema_columns.clone(),
            redaction_fields: self.redaction_fields.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamingExecutionMode {
    Memory,
    ChunkedOutputCompatibility,
    SourceBounded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingModeSelection {
    pub mode: StreamingExecutionMode,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyOutcome {
    Supported,
    SupportedWithBarriers,
    Downgraded { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionNodeRoleMetadata {
    pub node_id: String,
    pub metadata: NodeRoleMetadata,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeRolePreflight {
    pub facts: Vec<NodeRoleFacts>,
    pub plans: Vec<NodeRolePlan>,
}

#[derive(Debug, Clone)]
pub struct ExecutionPlan {
    pub groups: Vec<NodeGroup>,
    pub retained_output_keys: HashSet<String>,
    pub barrier_node_ids: HashSet<String>,
    pub scheduler: SchedulerPolicy,
    pub sink: SinkPolicy,
    pub sink_plan: ExecutionSinkPlan,
    pub materialization: MaterializationPolicy,
    pub outcome: PolicyOutcome,
    pub streaming_mode: StreamingModeSelection,
}

impl ExecutionPlan {
    pub fn forces_materialization(&self, node_id: &str) -> bool {
        self.barrier_node_ids.contains(node_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionFacts {
    pub first_input_file_size_bytes: Option<u64>,
    pub first_input_file_size_source: FactSource,
    pub first_input_file_size_unavailable_reason: Option<String>,
    pub streaming_chunk_estimate: StreamingChunkEstimate,
    pub streaming_progress: StreamingProgressFacts,
    pub file_artifacts: Vec<FileArtifactFact>,
}

impl Default for ExecutionFacts {
    fn default() -> Self {
        Self {
            first_input_file_size_bytes: None,
            first_input_file_size_source: FactSource::NotSupplied,
            first_input_file_size_unavailable_reason: Some("not supplied".to_string()),
            streaming_chunk_estimate: StreamingChunkEstimate::Unknown {
                reason: "not supplied".to_string(),
            },
            streaming_progress: StreamingProgressFacts::default(),
            file_artifacts: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileArtifactFact {
    pub direction: FileArtifactDirection,
    pub format: String,
    pub platform: String,
    pub artifact_identity: String,
    pub support_decision: String,
    pub digest_algorithm: Option<String>,
    pub digest_hex: Option<String>,
    pub unavailable_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileArtifactDirection {
    Source,
    Sink,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FactSource {
    NotSupplied,
    CallerSupplied,
    CapturedAtShell,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamingChunkEstimate {
    Known { chunks: usize },
    Unknown { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingProgressFacts {
    pub source_byte_count: Option<u64>,
    pub row_count: Option<u64>,
    pub chunk_row_count: Option<u32>,
    pub estimate_method: StreamingProgressEstimateMethod,
    pub approximate: bool,
    pub unknown_reason: Option<String>,
}

impl StreamingProgressFacts {
    pub fn from_byte_metadata(source_byte_count: u64, chunk_row_count: Option<u32>) -> Self {
        Self::from_byte_metadata_checked(source_byte_count, chunk_row_count)
            .unwrap_or_else(|error| Self::unknown(error.diagnostic()))
    }

    pub fn from_byte_metadata_checked(
        source_byte_count: u64,
        chunk_row_count: Option<u32>,
    ) -> Result<Self, StreamingProgressFactError> {
        validate_chunk_row_count(chunk_row_count)?;
        Ok(Self {
            source_byte_count: Some(source_byte_count),
            row_count: None,
            chunk_row_count,
            estimate_method: StreamingProgressEstimateMethod::ByteMetadata,
            approximate: true,
            unknown_reason: Some("input row count not supplied".to_string()),
        })
    }

    pub fn from_row_count(
        row_count: u64,
        chunk_row_count: Option<u32>,
    ) -> Result<Self, StreamingProgressFactError> {
        validate_chunk_row_count(chunk_row_count)?;
        Ok(Self {
            source_byte_count: None,
            row_count: Some(row_count),
            chunk_row_count,
            estimate_method: StreamingProgressEstimateMethod::RowCount,
            approximate: false,
            unknown_reason: None,
        })
    }

    pub fn unknown(reason: impl Into<String>) -> Self {
        Self {
            source_byte_count: None,
            row_count: None,
            chunk_row_count: None,
            estimate_method: StreamingProgressEstimateMethod::Unknown,
            approximate: false,
            unknown_reason: Some(reason.into()),
        }
    }
}

impl Default for StreamingProgressFacts {
    fn default() -> Self {
        Self {
            source_byte_count: None,
            row_count: None,
            chunk_row_count: None,
            estimate_method: StreamingProgressEstimateMethod::NotSupplied,
            approximate: false,
            unknown_reason: Some("not supplied".to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamingProgressEstimateMethod {
    NotSupplied,
    ByteMetadata,
    RowCount,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamingProgressFactError {
    InvalidChunkRowCount,
}

impl StreamingProgressFactError {
    pub const fn diagnostic(self) -> &'static str {
        match self {
            Self::InvalidChunkRowCount => "streaming chunk row count must be greater than zero",
        }
    }
}

fn validate_chunk_row_count(
    chunk_row_count: Option<u32>,
) -> Result<(), StreamingProgressFactError> {
    match chunk_row_count {
        Some(0) => Err(StreamingProgressFactError::InvalidChunkRowCount),
        _ => Ok(()),
    }
}

#[derive(Debug, Default)]
struct PipelineFeatures {
    retained_output_keys: HashSet<String>,
    barrier_node_ids: HashSet<String>,
    has_join_source: bool,
    has_unmatched_branching: bool,
    has_cross_node_dependencies: bool,
    streaming_incompatible_transforms: Vec<String>,
    capability_gaps: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamingRequestPolicy {
    None,
    Auto,
    Explicit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamingRequestFacts {
    pub explicit_streaming_requested: bool,
    pub first_input_file_size_bytes: Option<u64>,
}

impl StreamingRequestFacts {
    pub const fn new(
        explicit_streaming_requested: bool,
        first_input_file_size_bytes: Option<u64>,
    ) -> Self {
        Self {
            explicit_streaming_requested,
            first_input_file_size_bytes,
        }
    }
}

pub fn decide_streaming_request_policy(
    facts: StreamingRequestFacts,
    streaming_config: Option<&crate::streaming::StreamingConfig>,
) -> StreamingRequestPolicy {
    if facts.explicit_streaming_requested {
        return StreamingRequestPolicy::Explicit;
    }

    let Some(config) = streaming_config else {
        return StreamingRequestPolicy::None;
    };
    let Some(file_size_bytes) = facts.first_input_file_size_bytes else {
        return StreamingRequestPolicy::None;
    };

    if crate::streaming::should_use_streaming(file_size_bytes, config) {
        return StreamingRequestPolicy::Auto;
    }

    StreamingRequestPolicy::None
}

pub fn build_execution_plan(
    pipeline: &Pipeline,
    options: &ExecutionOptions,
    facts: &ExecutionFacts,
) -> Result<ExecutionPlan, ExecutorError> {
    let capabilities = default_capability_snapshot_for_pipeline(pipeline)?;
    build_execution_plan_with_capabilities(pipeline, options, facts, &capabilities)
}

/// RT-8: maximum enabled sequential transformations per node. Below the
/// observed SIGSEGV boundary (~250 in debug builds) so over-budget nodes are
/// rejected before transformation application can overflow.
pub const DEFAULT_MAX_ENABLED_TRANSFORMATIONS_PER_NODE: usize = 200;

/// RT-8: pure per-node transformation-count admission used by planning.
pub(crate) fn validate_per_node_transformation_budget(
    pipeline: &Pipeline,
) -> Result<(), ExecutorError> {
    for node in &pipeline.pipeline {
        let enabled = node.transformations.iter().filter(|t| t.enabled).count();
        if enabled > DEFAULT_MAX_ENABLED_TRANSFORMATIONS_PER_NODE {
            return Err(ExecutorError::PipelineExecution(format!(
                "node '{}' has {enabled} enabled transformations, exceeding the per-node limit of {DEFAULT_MAX_ENABLED_TRANSFORMATIONS_PER_NODE}",
                node.id
            )));
        }
    }
    Ok(())
}

pub fn build_execution_plan_with_capabilities(
    pipeline: &Pipeline,
    options: &ExecutionOptions,
    facts: &ExecutionFacts,
    capabilities: &TransformationCapabilitySnapshot,
) -> Result<ExecutionPlan, ExecutorError> {
    debug_assert!(pipeline.pipeline.iter().all(|node| !node.id.is_empty()));
    validate_pipeline_role_preflight(pipeline)?;
    validate_per_node_transformation_budget(pipeline)?;

    let dag = PipelineDag::from_pipeline(pipeline);
    if dag.has_cycles() {
        return Err(ExecutorError::CyclicDependency);
    }

    let groups = stable_groups(&dag, pipeline);
    let features = analyze_pipeline_with_capabilities(pipeline, capabilities);
    let streaming_request = requested_streaming(options, facts);
    let is_parallel_requested = requested_parallel(options, &groups);

    let mut scheduler = if is_parallel_requested {
        SchedulerPolicy::Parallel
    } else {
        SchedulerPolicy::Sequential
    };
    let mut sink = match streaming_request {
        StreamingRequestPolicy::None => non_streaming_sink_policy(pipeline),
        StreamingRequestPolicy::Auto | StreamingRequestPolicy::Explicit => {
            streaming_sink_policy(pipeline)
        }
    };
    let mut outcome = PolicyOutcome::Supported;

    if streaming_request != StreamingRequestPolicy::None
        && pipeline.io.input_format.as_str() == "excel"
    {
        match streaming_request {
            StreamingRequestPolicy::Explicit => {
                return Err(ExecutorError::UnsupportedFormat(
                    "Excel files don't support streaming. Convert to CSV or Parquet first."
                        .to_string(),
                ));
            }
            StreamingRequestPolicy::Auto => {
                sink = non_streaming_sink_policy(pipeline);
                outcome = PolicyOutcome::Downgraded {
                    reason: "streaming execution is not supported for Excel source files"
                        .to_string(),
                };
            }
            StreamingRequestPolicy::None => {}
        }
    }

    if streaming_request != StreamingRequestPolicy::None && scheduler == SchedulerPolicy::Parallel {
        scheduler = SchedulerPolicy::Sequential;
        outcome = PolicyOutcome::Downgraded {
            reason: "streaming requests run with sequential scheduling".to_string(),
        };
    }

    if scheduler == SchedulerPolicy::Parallel && !features.capability_gaps.is_empty() {
        scheduler = SchedulerPolicy::Sequential;
        outcome = PolicyOutcome::Downgraded {
            reason: capability_gap_reason("parallel scheduling", &features),
        };
    }

    if scheduler == SchedulerPolicy::Parallel && features.has_cross_node_dependencies {
        scheduler = SchedulerPolicy::Sequential;
        outcome = PolicyOutcome::Downgraded {
            reason:
                "parallel scheduling downgrades when transformations read additional node tables"
                    .to_string(),
        };
    }

    if streaming_request != StreamingRequestPolicy::None {
        if let Some(reason) = unsupported_streaming_reason(&features) {
            match streaming_request {
                StreamingRequestPolicy::Explicit => {
                    return Err(ExecutorError::UnsupportedFeature(reason));
                }
                StreamingRequestPolicy::Auto => {
                    sink = non_streaming_sink_policy(pipeline);
                    outcome = PolicyOutcome::Downgraded { reason };
                }
                StreamingRequestPolicy::None => {}
            }
        } else if !features.barrier_node_ids.is_empty() {
            outcome = PolicyOutcome::SupportedWithBarriers;
        }
    }

    let materialization = effective_materialization(options, sink);
    let streaming_mode = select_streaming_mode(pipeline, options, streaming_request, &features);
    let sink_plan =
        build_execution_sink_plan_with_overwrite(pipeline, sink, options.allow_output_overwrite)?;

    Ok(ExecutionPlan {
        groups,
        retained_output_keys: features.retained_output_keys,
        barrier_node_ids: if streaming_request != StreamingRequestPolicy::None {
            features.barrier_node_ids
        } else {
            HashSet::new()
        },
        scheduler,
        sink,
        sink_plan,
        materialization,
        outcome,
        streaming_mode,
    })
}

fn non_streaming_sink_policy(pipeline: &Pipeline) -> SinkPolicy {
    if pipeline.io.output_file.is_some() {
        return SinkPolicy::NativeFile;
    }
    SinkPolicy::Memory
}

fn streaming_sink_policy(pipeline: &Pipeline) -> SinkPolicy {
    if pipeline.io.output_file.is_some() {
        return SinkPolicy::StreamingFile;
    }
    SinkPolicy::Memory
}

pub fn build_execution_sink_plan(
    pipeline: &Pipeline,
    policy: SinkPolicy,
) -> Result<ExecutionSinkPlan, ExecutorError> {
    build_execution_sink_plan_with_overwrite(pipeline, policy, false)
}

fn build_execution_sink_plan_with_overwrite(
    pipeline: &Pipeline,
    policy: SinkPolicy,
    allow_overwrite: bool,
) -> Result<ExecutionSinkPlan, ExecutorError> {
    match policy {
        SinkPolicy::Memory => Ok(memory_sink_plan()),
        SinkPolicy::NativeFile => file_sink_plan(
            pipeline,
            policy,
            SharedSinkTargetKind::NativeFile,
            allow_overwrite,
        ),
        SinkPolicy::StreamingFile if allow_overwrite => Err(ExecutorError::Configuration(
            "streaming overwrite is unsupported because atomic replacement is not available"
                .to_string(),
        )),
        SinkPolicy::StreamingFile => {
            file_sink_plan(pipeline, policy, SharedSinkTargetKind::StreamingFile, false)
        }
        SinkPolicy::ProviderEndpoint => Err(ExecutorError::Configuration(
            "provider endpoint sink plans require explicit provider facts".to_string(),
        )),
    }
}

pub fn memory_sink_plan() -> ExecutionSinkPlan {
    ExecutionSinkPlan {
        policy: SinkPolicy::Memory,
        target: SharedSinkTargetFacts {
            kind: SharedSinkTargetKind::Memory,
            identity: "memory".to_string(),
            authority_ref: None,
        },
        format: SharedSinkFormat::TableRows,
        write_mode: SharedSinkWriteMode::DryRun,
        allow_overwrite: false,
        require_idempotency: false,
        idempotency_key: None,
        supports_retry: false,
        timeout_millis: None,
        transaction_ref: None,
        bounds: SharedSinkBoundsFacts {
            max_rows: None,
            max_bytes: None,
        },
        accepted_schema_columns: Vec::new(),
        redaction_fields: Vec::new(),
        receipt_required: true,
    }
}

fn file_sink_plan(
    pipeline: &Pipeline,
    policy: SinkPolicy,
    target_kind: SharedSinkTargetKind,
    allow_overwrite: bool,
) -> Result<ExecutionSinkPlan, ExecutorError> {
    let output_file = pipeline.io.output_file.as_deref().ok_or_else(|| {
        ExecutorError::Configuration("file sink plan requires pipeline.io.output_file".to_string())
    })?;
    if output_file.trim().is_empty() {
        return Err(ExecutorError::Configuration(
            "file sink plan output path cannot be empty".to_string(),
        ));
    }

    Ok(ExecutionSinkPlan {
        policy,
        target: SharedSinkTargetFacts {
            kind: target_kind,
            identity: redacted_output_identity(output_file),
            authority_ref: Some("redacted:OutputAuthority:pipeline-output-root".to_string()),
        },
        format: shared_sink_format(&pipeline.io.output_format),
        write_mode: SharedSinkWriteMode::Create,
        allow_overwrite,
        require_idempotency: false,
        idempotency_key: None,
        supports_retry: false,
        timeout_millis: None,
        transaction_ref: None,
        bounds: SharedSinkBoundsFacts {
            max_rows: Some(saturating_usize_to_u64(
                super::DEFAULT_EXECUTION_SINK_MAX_ROWS,
            )),
            max_bytes: Some(saturating_usize_to_u64(
                super::DEFAULT_EXECUTION_SINK_MAX_ESTIMATED_BYTES,
            )),
        },
        accepted_schema_columns: Vec::new(),
        redaction_fields: vec!["output_path".to_string()],
        receipt_required: true,
    })
}

fn redacted_output_identity(output_file: &str) -> String {
    let fingerprint = blake3::hash(output_file.as_bytes());
    format!("redacted:OutputPath:blake3:{fingerprint}")
}

fn shared_sink_format(format: &seaglass_types::parsed::ParsedFileFormat) -> SharedSinkFormat {
    match format {
        seaglass_types::parsed::ParsedFileFormat::Csv => SharedSinkFormat::Csv,
        seaglass_types::parsed::ParsedFileFormat::Excel => SharedSinkFormat::Xlsx,
        seaglass_types::parsed::ParsedFileFormat::Parquet => SharedSinkFormat::Parquet,
        seaglass_types::parsed::ParsedFileFormat::Json => SharedSinkFormat::Json,
        seaglass_types::parsed::ParsedFileFormat::Arrow => SharedSinkFormat::ArrowIpc,
        seaglass_types::parsed::ParsedFileFormat::Xml => SharedSinkFormat::GeneratedXml,
    }
}

fn saturating_usize_to_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}

/// Functional core: wrap admitted provider facts as an explicit provider sink plan.
pub fn provider_endpoint_sink_plan(
    facts: SharedSinkPolicyFacts,
    receipt_required: bool,
) -> Result<ExecutionSinkPlan, ExecutorError> {
    if matches!(
        facts.target.kind,
        SharedSinkTargetKind::Memory
            | SharedSinkTargetKind::NativeFile
            | SharedSinkTargetKind::StreamingFile
    ) {
        return Err(ExecutorError::Configuration(
            "provider sink plan requires a provider target kind".to_string(),
        ));
    }
    let decision = evaluate_shared_sink_policy(&facts);
    if !decision.admitted {
        return Err(ExecutorError::Configuration(format!(
            "provider sink admission denied {:?}: {}",
            decision.denial_class,
            decision
                .diagnostic
                .unwrap_or_else(|| "no diagnostic".to_string())
        )));
    }
    Ok(ExecutionSinkPlan {
        policy: SinkPolicy::ProviderEndpoint,
        target: facts.target,
        format: facts.format,
        write_mode: facts.write_mode,
        allow_overwrite: facts.allow_overwrite,
        require_idempotency: facts.require_idempotency,
        idempotency_key: facts.idempotency_key,
        supports_retry: facts.supports_retry,
        timeout_millis: facts.timeout_millis,
        transaction_ref: facts.transaction_ref,
        bounds: facts.bounds,
        accepted_schema_columns: facts.accepted_schema_columns,
        redaction_fields: facts.redaction_fields,
        receipt_required,
    })
}

pub fn validate_pipeline_role_preflight(
    pipeline: &Pipeline,
) -> Result<NodeRolePreflight, ExecutorError> {
    validate_pipeline_role_preflight_with_metadata(pipeline, &[])
}

pub fn validate_pipeline_role_preflight_with_metadata(
    pipeline: &Pipeline,
    metadata: &[ExecutionNodeRoleMetadata],
) -> Result<NodeRolePreflight, ExecutorError> {
    let facts = collect_node_role_facts(pipeline, metadata)?;
    let plans = collect_node_role_plans(pipeline, &facts)?;

    Ok(NodeRolePreflight { facts, plans })
}

fn collect_node_role_facts(
    pipeline: &Pipeline,
    metadata: &[ExecutionNodeRoleMetadata],
) -> Result<Vec<NodeRoleFacts>, ExecutorError> {
    let mut facts = Vec::with_capacity(pipeline.pipeline.len());
    let mut metadata_by_node: HashMap<&str, &NodeRoleMetadata> = HashMap::new();
    for role_metadata in metadata {
        if metadata_by_node
            .insert(role_metadata.node_id.as_str(), &role_metadata.metadata)
            .is_some()
        {
            return Err(role_preflight_error(format!(
                "duplicate role metadata for node {}",
                role_metadata.node_id
            )));
        }
    }

    for node in &pipeline.pipeline {
        let metadata = metadata_by_node.get(node.id.as_str()).copied();
        let role_facts = node_role_facts(node, metadata).map_err(role_preflight_error)?;
        facts.push(role_facts);
    }

    Ok(facts)
}

fn collect_node_role_plans(
    pipeline: &Pipeline,
    facts: &[NodeRoleFacts],
) -> Result<Vec<NodeRolePlan>, ExecutorError> {
    let facts_by_node: HashMap<&str, &NodeRoleFacts> = facts
        .iter()
        .map(|fact| (fact.node_id.as_str(), fact))
        .collect();
    let mut plans = Vec::new();

    for node in &pipeline.pipeline {
        collect_input_role_plan(
            &node.input_source,
            node.id.as_str(),
            &facts_by_node,
            &mut plans,
        )?;
        if let Some(join_source) = node.join_source.as_ref() {
            collect_input_role_plan(join_source, node.id.as_str(), &facts_by_node, &mut plans)?;
        }
    }

    Ok(plans)
}

fn collect_input_role_plan(
    input_source: &seaglass_kernel::pipeline::input::InputSource,
    target_node_id: &str,
    facts_by_node: &HashMap<&str, &NodeRoleFacts>,
    plans: &mut Vec<NodeRolePlan>,
) -> Result<(), ExecutorError> {
    let Some(source_node_id) = input_source.get_node_id() else {
        return Ok(());
    };
    let source = facts_by_node.get(source_node_id).copied().ok_or_else(|| {
        role_preflight_error(format!(
            "missing role facts for source node {source_node_id}"
        ))
    })?;
    let target = facts_by_node.get(target_node_id).copied().ok_or_else(|| {
        role_preflight_error(format!(
            "missing role facts for target node {target_node_id}"
        ))
    })?;
    let plan = plan_role_connection(source, target).map_err(role_preflight_error)?;
    plans.push(plan);

    Ok(())
}

fn role_preflight_error(message: impl ToString) -> ExecutorError {
    ExecutorError::NodeDependency(format!(
        "node role preflight failed: {}",
        message.to_string()
    ))
}

fn stable_groups(dag: &PipelineDag, pipeline: &Pipeline) -> Vec<NodeGroup> {
    let order: HashMap<&str, usize> = pipeline
        .pipeline
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.as_str(), index))
        .collect();

    let mut groups = dag.get_parallel_groups();
    groups.sort_by_key(|group| group.level);
    for group in &mut groups {
        group
            .node_ids
            .sort_by_key(|id| stable_group_rank(id, &order));
        group.can_parallelize = group.node_ids.len() > 1;
    }
    groups
}

fn stable_group_rank(id: &str, order: &HashMap<&str, usize>) -> (bool, usize) {
    match order.get(id).copied() {
        Some(index) => (false, index),
        None => (true, 0),
    }
}

fn default_capability_snapshot_for_pipeline(
    pipeline: &Pipeline,
) -> Result<TransformationCapabilitySnapshot, ExecutorError> {
    let names = enabled_transformation_names(pipeline);
    TransformationCapabilitySnapshot::from_transform_names(&names)
        .map_err(capability_snapshot_error)
}

fn enabled_transformation_names(pipeline: &Pipeline) -> Vec<String> {
    let mut names = Vec::new();
    for node in &pipeline.pipeline {
        for transformation in &node.transformations {
            if transformation.enabled {
                names.push(transformation.type_name.as_str().to_string());
            }
        }
    }
    names
}

fn capability_snapshot_error(error: RegistryModelError) -> ExecutorError {
    ExecutorError::Configuration(error.to_string())
}

fn analyze_pipeline_with_capabilities(
    pipeline: &Pipeline,
    capabilities: &TransformationCapabilitySnapshot,
) -> PipelineFeatures {
    debug_assert!(
        pipeline.pipeline.iter().all(|node| !node.id.is_empty()),
        "pipeline node ids must be non-empty during feature analysis"
    );
    debug_assert!(
        pipeline
            .pipeline
            .iter()
            .all(|node| !node.name.trim().is_empty()),
        "pipeline node names must be non-empty during feature analysis"
    );

    let mut features = PipelineFeatures::default();

    for node in &pipeline.pipeline {
        record_input_source(&node.input_source, &mut features);
        if let Some(join_source) = &node.join_source {
            features.has_join_source = true;
            record_input_source(join_source, &mut features);
        }

        if node.has_conditional_split() {
            features.has_unmatched_branching = true;
            features
                .retained_output_keys
                .insert(format!("{}:unmatched", node.id));
        }

        for transformation in &node.transformations {
            if !transformation.enabled {
                continue;
            }
            record_transformation_capabilities(
                node.id.as_str(),
                transformation,
                capabilities,
                &mut features,
            );
        }
    }

    features
}

fn record_transformation_capabilities(
    node_id: &str,
    transformation: &crate::Transformation,
    capabilities: &TransformationCapabilitySnapshot,
    features: &mut PipelineFeatures,
) {
    let transform_name = transformation.type_name.as_str();
    let Some(capability) = capabilities.get(transform_name) else {
        features
            .capability_gaps
            .push(missing_planner_capability_error(transform_name).to_string());
        return;
    };

    if let PlannerStreamingCapability::RequiresFullDataset { .. } = &capability.streaming {
        features
            .streaming_incompatible_transforms
            .push(transform_name.to_string());
    }
    if capability.materialization_barrier {
        features.barrier_node_ids.insert(node_id.to_string());
    }
    match &capability.cross_node_dependencies {
        CrossNodeDependencyCapability::None => {}
        CrossNodeDependencyCapability::AdditionalTablesParameter { parameter } => {
            record_additional_table_dependencies(parameter, transformation, features);
        }
    }
}

fn record_additional_table_dependencies(
    parameter: &str,
    transformation: &crate::Transformation,
    features: &mut PipelineFeatures,
) {
    let Some(params) = &transformation.params else {
        return;
    };
    let Some(additional_tables) = params.get(parameter) else {
        return;
    };
    let trimmed_tables = additional_tables.trim();
    if trimmed_tables.is_empty() || trimmed_tables == "{}" {
        return;
    }

    features.has_cross_node_dependencies = true;
    if let Ok(table_map) = serde_json::from_str::<HashMap<String, String>>(trimmed_tables) {
        for node_id in table_map.into_values() {
            features.retained_output_keys.insert(node_id);
        }
    }
}

fn record_input_source(source: &crate::InputSource, features: &mut PipelineFeatures) {
    match source {
        crate::InputSource::Node(node_id) => {
            features.retained_output_keys.insert(node_id.clone());
        }
        crate::InputSource::NodeUnmatched(node_id) => {
            features.has_unmatched_branching = true;
            features
                .retained_output_keys
                .insert(format!("{}:unmatched", node_id));
        }
        crate::InputSource::Original | crate::InputSource::File => {}
    }
}

fn requested_parallel(options: &ExecutionOptions, groups: &[NodeGroup]) -> bool {
    if options.enable_parallel {
        return true;
    }

    let Some(config) = &options.parallel_config else {
        return false;
    };

    config.enabled && groups.iter().any(|group| group.can_parallelize)
}

fn requested_streaming(
    options: &ExecutionOptions,
    facts: &ExecutionFacts,
) -> StreamingRequestPolicy {
    decide_streaming_request_policy(
        StreamingRequestFacts::new(options.enable_streaming, facts.first_input_file_size_bytes),
        options.streaming_config.as_ref(),
    )
}

fn select_streaming_mode(
    pipeline: &Pipeline,
    options: &ExecutionOptions,
    request: StreamingRequestPolicy,
    features: &PipelineFeatures,
) -> StreamingModeSelection {
    if request == StreamingRequestPolicy::None {
        return StreamingModeSelection {
            mode: StreamingExecutionMode::Memory,
            reason: STREAMING_NOT_REQUESTED_REASON.to_string(),
        };
    }
    if pipeline.io.input_format.as_str() == "excel" {
        return StreamingModeSelection {
            mode: StreamingExecutionMode::Memory,
            reason: "streaming execution is not supported for Excel source files".to_string(),
        };
    }
    if let Some(reason) = unsupported_streaming_reason(features) {
        return StreamingModeSelection {
            mode: StreamingExecutionMode::Memory,
            reason,
        };
    }

    if let Some(reason) = source_bounded_streaming_rejection(pipeline, options, request, features) {
        return StreamingModeSelection {
            mode: StreamingExecutionMode::ChunkedOutputCompatibility,
            reason,
        };
    }

    StreamingModeSelection {
        mode: StreamingExecutionMode::SourceBounded,
        reason: SOURCE_BOUNDED_STREAMING_SUPPORTED_REASON.to_string(),
    }
}

fn source_bounded_streaming_rejection(
    pipeline: &Pipeline,
    options: &ExecutionOptions,
    request: StreamingRequestPolicy,
    features: &PipelineFeatures,
) -> Option<String> {
    if request == StreamingRequestPolicy::None {
        return Some(STREAMING_NOT_REQUESTED_REASON.to_string());
    }
    if options.enable_cache {
        return Some("source-bounded streaming does not yet support cache replay".to_string());
    }
    if options.track_memory {
        return Some("source-bounded streaming does not yet support memory tracking".to_string());
    }
    if pipeline.io.input_files.len() != 1 {
        return Some("source-bounded streaming requires exactly one file input".to_string());
    }
    if pipeline.io.output_file.is_none() {
        return Some("source-bounded streaming requires a file output sink".to_string());
    }
    if pipeline.io.input_format.as_str() != SOURCE_BOUNDED_FORMAT_CSV {
        return Some(
            "source-bounded streaming currently supports only CSV source files".to_string(),
        );
    }
    if pipeline.io.output_format.as_str() != SOURCE_BOUNDED_FORMAT_CSV {
        return Some("source-bounded streaming currently supports only CSV sinks".to_string());
    }
    if !features.barrier_node_ids.is_empty() {
        return Some(
            "source-bounded streaming does not yet support barrier transformations".to_string(),
        );
    }
    None
}

fn capability_gap_reason(context: &str, features: &PipelineFeatures) -> String {
    debug_assert!(
        !context.trim().is_empty(),
        "capability gap context is required"
    );
    debug_assert!(
        !features.capability_gaps.is_empty(),
        "capability gap reason requires at least one gap"
    );

    format!(
        "{context} requires planner capability metadata: {}",
        features.capability_gaps.join("; ")
    )
}

fn unsupported_streaming_reason(features: &PipelineFeatures) -> Option<String> {
    debug_assert!(
        features
            .streaming_incompatible_transforms
            .iter()
            .all(|name| !name.is_empty()),
        "streaming-incompatible transform names must be non-empty"
    );
    debug_assert!(
        features
            .barrier_node_ids
            .iter()
            .all(|node_id| !node_id.is_empty()),
        "streaming barrier node ids must be non-empty"
    );

    if features.has_join_source {
        return Some("streaming execution does not yet preserve join_source semantics".to_string());
    }
    if features.has_unmatched_branching {
        return Some(
            "streaming execution does not yet preserve ConditionalSplit unmatched routing"
                .to_string(),
        );
    }
    if !features.capability_gaps.is_empty() {
        return Some(capability_gap_reason("streaming execution", features));
    }
    if features.has_cross_node_dependencies {
        return Some(
            "streaming execution does not yet preserve additional table dependency semantics"
                .to_string(),
        );
    }
    if !features.streaming_incompatible_transforms.is_empty() {
        if features.streaming_incompatible_transforms.len() == 1 {
            return Some(format!(
                "Transformation '{}' is not compatible with streaming mode",
                features.streaming_incompatible_transforms[0]
            ));
        }
        let transforms = features.streaming_incompatible_transforms.join(", ");
        return Some(format!(
            "Transformations [{transforms}] are not compatible with streaming mode"
        ));
    }
    None
}

fn effective_materialization(
    options: &ExecutionOptions,
    sink: SinkPolicy,
) -> MaterializationPolicy {
    match sink {
        SinkPolicy::StreamingFile => non_streaming_materialization(options),
        SinkPolicy::Memory | SinkPolicy::NativeFile | SinkPolicy::ProviderEndpoint => {
            if options.enable_streaming {
                non_streaming_materialization(options)
            } else {
                MaterializationPolicy::from_options(options)
            }
        }
    }
}

fn non_streaming_materialization(options: &ExecutionOptions) -> MaterializationPolicy {
    if options.track_memory || options.enable_cache || !options.fully_lazy_execution {
        MaterializationPolicy::Eager
    } else {
        MaterializationPolicy::Checkpoint
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parallel::ParallelConfig;
    use crate::streaming::StreamingConfig;
    use seaglass_types::parsed::TransformationType;
    use seaglass_types::pipeline::{InputSource, Node, Pipeline, Transformation};

    const AUTO_STREAMING_THRESHOLD_MB: u64 = 100_u64;
    const LOW_AUTO_STREAMING_THRESHOLD_MB: u64 = 1_u64;
    const AUTO_STREAMING_TEST_FILE_SIZE_BYTES: u64 = 105_906_176_u64;
    const BELOW_AUTO_STREAMING_TEST_FILE_SIZE_BYTES: u64 = 1024_u64;
    const PROGRESS_SOURCE_BYTES: u64 = 8_000;
    const PROGRESS_ROW_COUNT: u64 = 500;
    const PROGRESS_CHUNK_ROWS: u32 = 100;
    const INVALID_CHUNK_ROWS: u32 = 0;
    const ROLE_SOURCE_ID: &str = "role-source";
    const ROLE_TRANSFORM_ID: &str = "role-transform";
    const ROLE_SINK_ID: &str = "role-sink";
    const ROLE_DOWNSTREAM_ID: &str = "role-downstream";
    const ROLE_PROVIDER: &str = "plugin:role-fixture";
    const UNSUPPORTED_ROLE_PROVIDER: &str = "external-fixture";
    const ROLE_COLUMN_CUSTOMER: &str = "customer_id";
    const ROLE_COLUMN_AMOUNT: &str = "amount";
    const FACT_DRIVEN_BARRIER_TRANSFORM: &str = "FactDrivenBarrier";
    const FACT_DRIVEN_TABLE_TRANSFORM: &str = "FactDrivenTables";
    const FACT_DRIVEN_TABLE_PARAM: &str = "refs";

    fn transform(name: TransformationType) -> Transformation {
        Transformation {
            type_name: name,
            enabled: true,
            ..Default::default()
        }
    }

    fn auto_streaming_config() -> StreamingConfig {
        StreamingConfig {
            auto_streaming_threshold_mb: AUTO_STREAMING_THRESHOLD_MB,
            ..Default::default()
        }
    }

    fn role_node(id: &str) -> Node {
        Node::new(id, id)
    }

    fn custom_transform(name: &str) -> Transformation {
        transform(TransformationType::Custom(name.to_string()))
    }

    fn capability_record(
        name: &str,
        capabilities: seaglass_registry_model::PlannerCapabilities,
    ) -> seaglass_registry_model::TransformationCapabilityRecord {
        seaglass_registry_model::TransformationCapabilityRecord {
            name: name.to_string(),
            capabilities,
        }
    }

    fn capability_snapshot(
        records: Vec<seaglass_registry_model::TransformationCapabilityRecord>,
    ) -> TransformationCapabilitySnapshot {
        TransformationCapabilitySnapshot::from_records(records)
            .expect("test capability snapshot should be valid")
    }

    fn role_source_node() -> Node {
        role_node(ROLE_SOURCE_ID)
    }

    fn role_transform_node(id: &str, source_id: &str) -> Node {
        let mut node = role_node(id);
        node.input_source = InputSource::Node(source_id.to_string());
        node.transformations.push(Transformation::new(
            "UpperCase",
            ROLE_COLUMN_CUSTOMER,
            "uppercase customer",
        ));
        node
    }

    fn role_sink_node(source_id: &str) -> Node {
        let mut node = role_node(ROLE_SINK_ID);
        node.input_source = InputSource::Node(source_id.to_string());
        node.transformations
            .push(Transformation::new("Export", "", "export rows"));
        node
    }

    #[test]
    fn per_node_transformation_budget_accepts_in_budget_nodes() {
        let mut pipeline = Pipeline::new();
        let mut node = role_node("budget-ok");
        for _ in 0..100 {
            node.transformations.push(custom_transform("UpperCase"));
        }
        pipeline.pipeline = vec![node];
        validate_per_node_transformation_budget(&pipeline)
            .expect("in-budget node must be admitted");
    }

    #[test]
    fn native_sink_overwrite_requires_explicit_plan_authority() {
        let mut pipeline = Pipeline::new();
        pipeline.io.output_file = Some("out.csv".to_string());
        let denied = build_execution_sink_plan(&pipeline, SinkPolicy::NativeFile)
            .expect("default native sink plans");
        let allowed =
            build_execution_sink_plan_with_overwrite(&pipeline, SinkPolicy::NativeFile, true)
                .expect("explicit overwrite native sink plans");
        assert!(!denied.allow_overwrite);
        assert!(allowed.allow_overwrite);
    }

    #[test]
    fn streaming_overwrite_fails_during_planning() {
        let mut pipeline = Pipeline::new();
        pipeline.io.output_file = Some("out.csv".to_string());
        let error =
            build_execution_sink_plan_with_overwrite(&pipeline, SinkPolicy::StreamingFile, true)
                .expect_err("streaming overwrite must fail before file mutation");
        assert!(
            error
                .to_string()
                .contains("streaming overwrite is unsupported")
        );
    }

    #[test]
    fn per_node_transformation_budget_rejects_over_budget_nodes() {
        let mut pipeline = Pipeline::new();
        let mut node = role_node("budget-over");
        for _ in 0..(DEFAULT_MAX_ENABLED_TRANSFORMATIONS_PER_NODE + 1) {
            node.transformations.push(custom_transform("UpperCase"));
        }
        pipeline.pipeline = vec![node];
        let error = validate_per_node_transformation_budget(&pipeline)
            .expect_err("over-budget node must be rejected");
        assert!(error.to_string().contains("budget-over"));
        assert!(error.to_string().contains("per-node limit"));
    }

    fn role_pipeline(nodes: Vec<Node>) -> Pipeline {
        Pipeline::with_nodes(nodes)
    }

    fn role_schema() -> NodeRoleSchema {
        NodeRoleSchema::new(vec![
            ROLE_COLUMN_CUSTOMER.to_string(),
            ROLE_COLUMN_AMOUNT.to_string(),
        ])
    }

    fn declared_role_metadata(role: NodeRoleKind) -> NodeRoleMetadata {
        NodeRoleMetadata {
            role,
            provider: ROLE_PROVIDER.to_string(),
            authority: Some(NodeRoleAuthority::Declared),
            produced_schema: (role == NodeRoleKind::Source).then(role_schema),
            accepted_schema: (role == NodeRoleKind::Sink).then(role_schema),
            compatibility_node_id: None,
        }
    }

    fn role_metadata_fact(node_id: &str, metadata: NodeRoleMetadata) -> ExecutionNodeRoleMetadata {
        ExecutionNodeRoleMetadata {
            node_id: node_id.to_string(),
            metadata,
        }
    }

    fn assert_role_preflight_error_contains(error: ExecutorError, expected: &str) {
        let message = error.to_string();
        assert!(
            message.contains(expected),
            "expected {message:?} to contain {expected:?}"
        );
    }

    #[test]
    fn role_preflight_accepts_inferred_source_transform_sink_edges() {
        let pipeline = role_pipeline(vec![
            role_source_node(),
            role_transform_node(ROLE_TRANSFORM_ID, ROLE_SOURCE_ID),
            role_sink_node(ROLE_TRANSFORM_ID),
        ]);

        let preflight = validate_pipeline_role_preflight(&pipeline)
            .expect("inferred source-transform-sink roles should pass");

        assert_eq!(preflight.plans.len(), 2);
        assert!(
            preflight
                .facts
                .iter()
                .any(|fact| fact.node_id == ROLE_SOURCE_ID)
        );
        assert!(
            preflight
                .facts
                .iter()
                .any(|fact| fact.node_id == ROLE_SINK_ID)
        );
    }

    #[test]
    fn role_preflight_accepts_declared_plugin_sink_metadata() {
        let pipeline = role_pipeline(vec![role_source_node(), role_node(ROLE_SINK_ID)]);
        let metadata = [role_metadata_fact(
            ROLE_SINK_ID,
            declared_role_metadata(NodeRoleKind::Sink),
        )];

        let preflight = validate_pipeline_role_preflight_with_metadata(&pipeline, &metadata)
            .expect("declared plugin sink metadata should pass");

        assert_eq!(preflight.facts.len(), 2);
        assert!(
            preflight
                .facts
                .iter()
                .any(|fact| fact.node_id == ROLE_SINK_ID && fact.role == NodeRoleKind::Sink)
        );
    }

    #[test]
    fn role_preflight_rejects_sink_as_upstream_before_planning_mutation() {
        let pipeline = role_pipeline(vec![
            role_source_node(),
            role_sink_node(ROLE_SOURCE_ID),
            role_transform_node(ROLE_DOWNSTREAM_ID, ROLE_SINK_ID),
        ]);

        let error = build_execution_plan(
            &pipeline,
            &ExecutionOptions::default(),
            &ExecutionFacts::default(),
        )
        .expect_err("sink-as-source should fail before execution planning continues");

        assert_role_preflight_error_contains(error, "cannot produce rows for a target");
    }

    #[test]
    fn role_preflight_rejects_source_as_target_with_declared_metadata() {
        let mut target = role_node(ROLE_DOWNSTREAM_ID);
        target.input_source = InputSource::Node(ROLE_SOURCE_ID.to_string());
        let pipeline = role_pipeline(vec![role_source_node(), target]);
        let metadata = [role_metadata_fact(
            ROLE_DOWNSTREAM_ID,
            declared_role_metadata(NodeRoleKind::Source),
        )];

        let error = validate_pipeline_role_preflight_with_metadata(&pipeline, &metadata)
            .expect_err("source-as-target should fail role preflight");

        assert_role_preflight_error_contains(error, "cannot accept upstream rows");
    }

    #[test]
    fn role_preflight_rejects_invalid_declared_metadata() {
        let pipeline = role_pipeline(vec![role_source_node(), role_node(ROLE_SINK_ID)]);
        let mut invalid_schema = declared_role_metadata(NodeRoleKind::Sink);
        invalid_schema.accepted_schema = Some(NodeRoleSchema::new(Vec::new()));
        let mut unsupported_provider = declared_role_metadata(NodeRoleKind::Sink);
        unsupported_provider.provider = UNSUPPORTED_ROLE_PROVIDER.to_string();
        let mut missing_authority = declared_role_metadata(NodeRoleKind::Sink);
        missing_authority.authority = None;
        let mut stale_compatibility = declared_role_metadata(NodeRoleKind::Compatibility);
        stale_compatibility.provider = "legacy".to_string();
        stale_compatibility.authority = Some(NodeRoleAuthority::LegacyCompatibility);
        stale_compatibility.compatibility_node_id = Some(ROLE_DOWNSTREAM_ID.to_string());

        let cases = [
            (invalid_schema, "invalid accepted schema"),
            (unsupported_provider, "unsupported node role provider"),
            (missing_authority, "missing authority"),
            (stale_compatibility, "stale node"),
        ];

        for (metadata, expected) in cases {
            let error = validate_pipeline_role_preflight_with_metadata(
                &pipeline,
                &[role_metadata_fact(ROLE_SINK_ID, metadata)],
            )
            .expect_err("invalid role metadata should fail preflight");
            assert_role_preflight_error_contains(error, expected);
        }
    }

    #[test]
    fn role_preflight_rejects_declared_source_with_export_transform_conflict() {
        let pipeline = role_pipeline(vec![role_source_node(), role_sink_node(ROLE_SOURCE_ID)]);
        let metadata = [role_metadata_fact(
            ROLE_SINK_ID,
            declared_role_metadata(NodeRoleKind::Source),
        )];

        let error = validate_pipeline_role_preflight_with_metadata(&pipeline, &metadata)
            .expect_err("declared source with export transform should fail preflight");

        assert_role_preflight_error_contains(error, "conflicting transforms");
    }

    #[test]
    fn streaming_progress_from_byte_metadata_records_approximate_facts() {
        let facts = StreamingProgressFacts::from_byte_metadata_checked(
            PROGRESS_SOURCE_BYTES,
            Some(PROGRESS_CHUNK_ROWS),
        )
        .expect("valid byte metadata should build progress facts");

        assert_eq!(facts.source_byte_count, Some(PROGRESS_SOURCE_BYTES));
        assert_eq!(facts.row_count, None);
        assert_eq!(facts.chunk_row_count, Some(PROGRESS_CHUNK_ROWS));
        assert_eq!(
            facts.estimate_method,
            StreamingProgressEstimateMethod::ByteMetadata
        );
        assert!(facts.approximate);
        assert_eq!(
            facts.unknown_reason.as_deref(),
            Some("input row count not supplied")
        );
    }

    #[test]
    fn streaming_progress_from_row_count_records_exact_facts() {
        let facts =
            StreamingProgressFacts::from_row_count(PROGRESS_ROW_COUNT, Some(PROGRESS_CHUNK_ROWS))
                .expect("valid row count should build progress facts");

        assert_eq!(facts.source_byte_count, None);
        assert_eq!(facts.row_count, Some(PROGRESS_ROW_COUNT));
        assert_eq!(facts.chunk_row_count, Some(PROGRESS_CHUNK_ROWS));
        assert_eq!(
            facts.estimate_method,
            StreamingProgressEstimateMethod::RowCount
        );
        assert!(!facts.approximate);
        assert_eq!(facts.unknown_reason, None);
    }

    #[test]
    fn streaming_progress_rejects_zero_chunk_row_count() {
        let error =
            StreamingProgressFacts::from_row_count(PROGRESS_ROW_COUNT, Some(INVALID_CHUNK_ROWS))
                .expect_err("zero chunk row count should fail closed");

        assert_eq!(error, StreamingProgressFactError::InvalidChunkRowCount);
        assert_eq!(
            error.diagnostic(),
            "streaming chunk row count must be greater than zero"
        );
    }

    #[test]
    fn streaming_progress_unknown_records_reason_without_raw_values() {
        let facts = StreamingProgressFacts::unknown("source metadata unavailable");

        assert_eq!(facts.source_byte_count, None);
        assert_eq!(facts.row_count, None);
        assert_eq!(facts.chunk_row_count, None);
        assert_eq!(
            facts.estimate_method,
            StreamingProgressEstimateMethod::Unknown
        );
        assert!(!facts.approximate);
        assert_eq!(
            facts.unknown_reason.as_deref(),
            Some("source metadata unavailable")
        );
    }

    #[test]
    fn streaming_request_facts_constructor_uses_explicit_inputs() {
        let facts = StreamingRequestFacts::new(false, Some(AUTO_STREAMING_TEST_FILE_SIZE_BYTES));

        assert!(!facts.explicit_streaming_requested);
        assert_eq!(
            facts.first_input_file_size_bytes,
            Some(AUTO_STREAMING_TEST_FILE_SIZE_BYTES)
        );
    }

    #[test]
    fn streaming_policy_explicit_request_wins_without_shell_facts() {
        let decision = decide_streaming_request_policy(
            StreamingRequestFacts {
                explicit_streaming_requested: true,
                first_input_file_size_bytes: None,
            },
            None,
        );

        assert_eq!(decision, StreamingRequestPolicy::Explicit);
    }

    #[test]
    fn streaming_policy_missing_config_does_not_auto_stream() {
        let decision = decide_streaming_request_policy(
            StreamingRequestFacts {
                explicit_streaming_requested: false,
                first_input_file_size_bytes: Some(AUTO_STREAMING_TEST_FILE_SIZE_BYTES),
            },
            None,
        );

        assert_eq!(decision, StreamingRequestPolicy::None);
    }

    #[test]
    fn streaming_policy_missing_file_size_does_not_auto_stream() {
        let config = auto_streaming_config();
        let decision = decide_streaming_request_policy(
            StreamingRequestFacts {
                explicit_streaming_requested: false,
                first_input_file_size_bytes: None,
            },
            Some(&config),
        );

        assert_eq!(decision, StreamingRequestPolicy::None);
    }

    #[test]
    fn streaming_policy_uses_explicit_size_facts_for_auto_request() {
        let config = auto_streaming_config();
        let memory_decision = decide_streaming_request_policy(
            StreamingRequestFacts {
                explicit_streaming_requested: false,
                first_input_file_size_bytes: Some(BELOW_AUTO_STREAMING_TEST_FILE_SIZE_BYTES),
            },
            Some(&config),
        );
        let streaming_decision = decide_streaming_request_policy(
            StreamingRequestFacts {
                explicit_streaming_requested: false,
                first_input_file_size_bytes: Some(AUTO_STREAMING_TEST_FILE_SIZE_BYTES),
            },
            Some(&config),
        );

        assert_eq!(memory_decision, StreamingRequestPolicy::None);
        assert_eq!(streaming_decision, StreamingRequestPolicy::Auto);
    }

    #[test]
    fn plan_downgrades_parallel_for_cross_node_sql() {
        let mut pipeline = Pipeline::new();
        let node_a = Node::new("node_a", "A");
        let node_b = Node::new("node_b", "B");
        let mut node_sql = Node::new("node_sql", "SQL");
        node_sql.transformations.push(Transformation {
            type_name: TransformationType::SqlQuery,
            enabled: true,
            params: Some(HashMap::from([
                ("query".to_string(), "SELECT * FROM input".to_string()),
                (
                    "additional_tables".to_string(),
                    "{\"ref\":\"node_a\"}".to_string(),
                ),
            ])),
            ..Default::default()
        });
        pipeline.pipeline = vec![node_a, node_b, node_sql];

        let plan = build_execution_plan(
            &pipeline,
            &ExecutionOptions {
                enable_parallel: true,
                parallel_config: Some(ParallelConfig::default()),
                ..Default::default()
            },
            &ExecutionFacts::default(),
        )
        .unwrap();

        assert_eq!(plan.scheduler, SchedulerPolicy::Sequential);
        assert!(matches!(plan.outcome, PolicyOutcome::Downgraded { .. }));
    }

    #[test]
    fn plan_marks_sql_query_as_streaming_barrier() {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new("node_sql", "SQL");
        node.transformations
            .push(transform(TransformationType::SqlQuery));
        pipeline.pipeline = vec![node];

        pipeline.io.input_files = vec!["/missing/placeholder.csv".to_string()];

        let plan = build_execution_plan(
            &pipeline,
            &ExecutionOptions {
                enable_streaming: true,
                streaming_config: Some(StreamingConfig::default()),
                ..Default::default()
            },
            &ExecutionFacts::default(),
        )
        .unwrap();

        assert_eq!(plan.sink, SinkPolicy::Memory);
        assert_eq!(
            plan.streaming_mode.mode,
            StreamingExecutionMode::ChunkedOutputCompatibility
        );
        assert!(plan.forces_materialization("node_sql"));
        assert_eq!(plan.outcome, PolicyOutcome::SupportedWithBarriers);
    }

    #[test]
    fn injected_capability_snapshot_marks_barrier_without_name_match() {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new("node_fact", "Fact barrier");
        node.transformations
            .push(custom_transform(FACT_DRIVEN_BARRIER_TRANSFORM));
        pipeline.pipeline = vec![node];
        pipeline.io.input_files = vec!["source.csv".to_string()];

        let snapshot = capability_snapshot(vec![capability_record(
            FACT_DRIVEN_BARRIER_TRANSFORM,
            seaglass_registry_model::PlannerCapabilities {
                materialization_barrier: true,
                ..seaglass_registry_model::PlannerCapabilities::default()
            },
        )]);
        let plan = build_execution_plan_with_capabilities(
            &pipeline,
            &ExecutionOptions {
                enable_streaming: true,
                streaming_config: Some(StreamingConfig::default()),
                ..Default::default()
            },
            &ExecutionFacts::default(),
            &snapshot,
        )
        .expect("fact-driven barrier plan should build");

        assert_eq!(plan.sink, SinkPolicy::Memory);
        assert_eq!(
            plan.streaming_mode.mode,
            StreamingExecutionMode::ChunkedOutputCompatibility
        );
        assert!(plan.forces_materialization("node_fact"));
        assert_eq!(plan.outcome, PolicyOutcome::SupportedWithBarriers);
    }

    #[test]
    fn injected_capability_snapshot_drives_cross_node_dependencies() {
        let mut pipeline = Pipeline::new();
        let node_a = Node::new("node_a", "A");
        let mut node_fact = Node::new("node_fact", "Fact tables");
        node_fact.transformations.push(Transformation {
            type_name: TransformationType::Custom(FACT_DRIVEN_TABLE_TRANSFORM.to_string()),
            enabled: true,
            params: Some(HashMap::from([(
                FACT_DRIVEN_TABLE_PARAM.to_string(),
                "{\"ref\":\"node_a\"}".to_string(),
            )])),
            ..Default::default()
        });
        pipeline.pipeline = vec![node_a, node_fact];

        let snapshot = capability_snapshot(vec![capability_record(
            FACT_DRIVEN_TABLE_TRANSFORM,
            seaglass_registry_model::PlannerCapabilities {
                cross_node_dependencies:
                    seaglass_registry_model::CrossNodeDependencyCapability::AdditionalTablesParameter {
                        parameter: FACT_DRIVEN_TABLE_PARAM.to_string(),
                    },
                ..seaglass_registry_model::PlannerCapabilities::default()
            },
        )]);
        let plan = build_execution_plan_with_capabilities(
            &pipeline,
            &ExecutionOptions {
                enable_parallel: true,
                parallel_config: Some(ParallelConfig::default()),
                ..Default::default()
            },
            &ExecutionFacts::default(),
            &snapshot,
        )
        .expect("fact-driven cross-node plan should build");

        assert_eq!(plan.scheduler, SchedulerPolicy::Sequential);
        assert!(matches!(plan.outcome, PolicyOutcome::Downgraded { .. }));
        assert!(plan.retained_output_keys.contains("node_a"));
    }

    #[test]
    fn explicit_streaming_missing_capability_snapshot_fails_closed() {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new("node_unknown", "Unknown");
        node.transformations
            .push(custom_transform(FACT_DRIVEN_BARRIER_TRANSFORM));
        pipeline.pipeline = vec![node];
        pipeline.io.input_files = vec!["source.csv".to_string()];

        let error = build_execution_plan_with_capabilities(
            &pipeline,
            &ExecutionOptions {
                enable_streaming: true,
                streaming_config: Some(StreamingConfig::default()),
                ..Default::default()
            },
            &ExecutionFacts::default(),
            &TransformationCapabilitySnapshot::default(),
        )
        .expect_err("missing capability facts should fail explicit streaming");

        assert!(matches!(error, ExecutorError::UnsupportedFeature(_)));
        assert!(
            error
                .to_string()
                .contains("requires planner capability metadata")
        );
    }

    #[test]
    fn plan_uses_shell_supplied_file_size_facts_for_auto_streaming() {
        let mut pipeline = Pipeline::new();
        pipeline.io.input_files = vec!["/does/not/exist.csv".to_string()];

        let plan = build_execution_plan(
            &pipeline,
            &ExecutionOptions {
                streaming_config: Some(StreamingConfig {
                    auto_streaming_threshold_mb: AUTO_STREAMING_THRESHOLD_MB,
                    ..Default::default()
                }),
                ..Default::default()
            },
            &ExecutionFacts {
                first_input_file_size_bytes: Some(AUTO_STREAMING_TEST_FILE_SIZE_BYTES),
                first_input_file_size_source: FactSource::CallerSupplied,
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(plan.sink, SinkPolicy::Memory);
        assert_eq!(
            plan.streaming_mode.mode,
            StreamingExecutionMode::ChunkedOutputCompatibility
        );
        assert_eq!(plan.scheduler, SchedulerPolicy::Sequential);
    }

    #[test]
    fn plan_selects_source_bounded_mode_for_supported_csv_streaming() {
        let mut pipeline = Pipeline::new();
        pipeline.io.input_files = vec!["source.csv".to_string()];
        pipeline.io.output_file = Some("out.csv".to_string());
        pipeline.io.input_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;

        let plan = build_execution_plan(
            &pipeline,
            &ExecutionOptions {
                enable_streaming: true,
                streaming_config: Some(StreamingConfig::default()),
                ..Default::default()
            },
            &ExecutionFacts::default(),
        )
        .unwrap();

        assert_eq!(plan.sink, SinkPolicy::StreamingFile);
        assert_eq!(
            plan.streaming_mode.mode,
            StreamingExecutionMode::SourceBounded
        );
        assert!(
            plan.streaming_mode
                .reason
                .contains("csv source to csv sink")
        );
    }

    #[test]
    fn plan_labels_streaming_file_sink_without_source_support_as_chunked_output() {
        let mut pipeline = Pipeline::new();
        pipeline.io.input_files = vec!["source.json".to_string()];
        pipeline.io.output_file = Some("out.csv".to_string());
        pipeline.io.input_format = seaglass_types::parsed::ParsedFileFormat::Json;
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;

        let plan = build_execution_plan(
            &pipeline,
            &ExecutionOptions {
                enable_streaming: true,
                streaming_config: Some(StreamingConfig::default()),
                ..Default::default()
            },
            &ExecutionFacts::default(),
        )
        .unwrap();

        assert_eq!(plan.sink, SinkPolicy::StreamingFile);
        assert_eq!(
            plan.streaming_mode.mode,
            StreamingExecutionMode::ChunkedOutputCompatibility
        );
        assert!(plan.streaming_mode.reason.contains("only CSV source files"));
    }

    #[test]
    fn plan_rejects_cyclic_prerequisites_before_policy_decisions() {
        const NODE_A_ID: &str = "node_a";
        const NODE_B_ID: &str = "node_b";
        let mut pipeline = Pipeline::new();
        pipeline.pipeline = vec![
            role_transform_node(NODE_A_ID, NODE_B_ID),
            role_transform_node(NODE_B_ID, NODE_A_ID),
        ];
        validate_pipeline_role_preflight(&pipeline)
            .expect("cycle fixture should pass role validation before graph admission");

        let error = build_execution_plan(
            &pipeline,
            &ExecutionOptions::default(),
            &ExecutionFacts::default(),
        )
        .expect_err("cyclic pipeline should be rejected before planning policy decisions");

        assert!(
            matches!(error, ExecutorError::CyclicDependency),
            "expected cycle admission error, got {error:?}"
        );
    }

    const PROVIDER_TEST_TIMEOUT_MILLIS: u64 = 5_000;
    const PROVIDER_TEST_MAX_BYTES: u64 = 1_024;
    const FIRST_OUTPUT_PATH: &str = "exports/first.csv";
    const SECOND_OUTPUT_PATH: &str = "exports/second.csv";

    fn provider_test_facts(timeout_millis: Option<u64>) -> SharedSinkPolicyFacts {
        SharedSinkPolicyFacts {
            target: SharedSinkTargetFacts {
                kind: SharedSinkTargetKind::HttpWebhook,
                identity: "redacted:Endpoint:test".to_string(),
                authority_ref: Some("redacted:Authority:test".to_string()),
            },
            format: SharedSinkFormat::Json,
            write_mode: SharedSinkWriteMode::Append,
            allow_overwrite: false,
            require_idempotency: true,
            idempotency_key: Some("redacted:Idempotency:test".to_string()),
            supports_retry: true,
            timeout_millis,
            transaction_ref: None,
            bounds: SharedSinkBoundsFacts {
                max_rows: None,
                max_bytes: Some(PROVIDER_TEST_MAX_BYTES),
            },
            accepted_schema_columns: Vec::new(),
            redaction_fields: vec!["endpoint".to_string()],
        }
    }

    #[test]
    fn native_file_sink_identity_is_deterministic_and_target_specific() {
        let mut first_pipeline = Pipeline::new();
        first_pipeline.io.output_file = Some(FIRST_OUTPUT_PATH.to_string());
        let mut second_pipeline = first_pipeline.clone();
        second_pipeline.io.output_file = Some(SECOND_OUTPUT_PATH.to_string());

        let first_plan = build_execution_sink_plan(&first_pipeline, SinkPolicy::NativeFile)
            .expect("first native file sink should plan");
        let repeated_plan = build_execution_sink_plan(&first_pipeline, SinkPolicy::NativeFile)
            .expect("repeated native file sink should plan");
        let second_plan = build_execution_sink_plan(&second_pipeline, SinkPolicy::NativeFile)
            .expect("second native file sink should plan");

        assert_eq!(first_plan.target.identity, repeated_plan.target.identity);
        assert_ne!(first_plan.target.identity, second_plan.target.identity);
        assert!(!first_plan.target.identity.contains(FIRST_OUTPUT_PATH));
    }

    #[test]
    fn provider_endpoint_plan_accepts_admitted_shared_facts() {
        let plan = provider_endpoint_sink_plan(
            provider_test_facts(Some(PROVIDER_TEST_TIMEOUT_MILLIS)),
            true,
        )
        .expect("admitted provider sink facts should build a plan");

        assert_eq!(plan.policy, SinkPolicy::ProviderEndpoint);
        assert_eq!(plan.target.kind, SharedSinkTargetKind::HttpWebhook);
        assert!(plan.receipt_required);
    }

    #[test]
    fn provider_endpoint_plan_rejects_missing_network_timeout() {
        let error = provider_endpoint_sink_plan(provider_test_facts(None), true)
            .expect_err("provider sink without timeout should fail closed");

        assert!(error.to_string().contains("TimeoutRequired"));
    }

    #[test]
    fn plan_without_shell_facts_does_not_auto_stream() {
        let mut pipeline = Pipeline::new();
        pipeline.io.input_files = vec!["/does/not/exist.csv".to_string()];

        let plan = build_execution_plan(
            &pipeline,
            &ExecutionOptions {
                streaming_config: Some(StreamingConfig {
                    auto_streaming_threshold_mb: LOW_AUTO_STREAMING_THRESHOLD_MB,
                    ..Default::default()
                }),
                ..Default::default()
            },
            &ExecutionFacts::default(),
        )
        .unwrap();

        assert_eq!(plan.sink, SinkPolicy::Memory);
        assert_eq!(plan.outcome, PolicyOutcome::Supported);
    }

    #[test]
    fn changed_shell_file_size_facts_change_auto_streaming_plan() {
        let mut pipeline = Pipeline::new();
        pipeline.io.input_files = vec!["/does/not/exist.csv".to_string()];
        let options = ExecutionOptions {
            streaming_config: Some(StreamingConfig {
                auto_streaming_threshold_mb: AUTO_STREAMING_THRESHOLD_MB,
                ..Default::default()
            }),
            ..Default::default()
        };

        let memory_plan = build_execution_plan(
            &pipeline,
            &options,
            &ExecutionFacts {
                first_input_file_size_bytes: Some(BELOW_AUTO_STREAMING_TEST_FILE_SIZE_BYTES),
                first_input_file_size_source: FactSource::CallerSupplied,
                first_input_file_size_unavailable_reason: None,
                ..Default::default()
            },
        )
        .unwrap();
        let streaming_plan = build_execution_plan(
            &pipeline,
            &options,
            &ExecutionFacts {
                first_input_file_size_bytes: Some(AUTO_STREAMING_TEST_FILE_SIZE_BYTES),
                first_input_file_size_source: FactSource::CallerSupplied,
                first_input_file_size_unavailable_reason: None,
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(memory_plan.sink, SinkPolicy::Memory);
        assert_eq!(streaming_plan.sink, SinkPolicy::Memory);
        assert_eq!(
            streaming_plan.streaming_mode.mode,
            StreamingExecutionMode::ChunkedOutputCompatibility
        );
    }
}
