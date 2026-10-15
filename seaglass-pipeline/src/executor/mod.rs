//! Modular pipeline executor components.
//!
//! This module provides a clean separation of concerns for pipeline execution:
//! - Node execution and transformation logic
//! - Cache strategy and memory management  
//! - Data loading and saving operations
//! - DAG traversal and dependency management

#[cfg(test)]
use crate::cache::CacheConfig;
use crate::memory::PipelineMemoryTracker;
use artifact_digest::{
    ArtifactDigestCapture, ArtifactDigestPhase, ArtifactDigestPolicy, ArtifactDigestRequest,
};
use chrono::{DateTime, Utc};
use options::{
    missing_replay_timestamp_error, options_with_execution_timestamp,
    require_execution_timestamp_for_replay,
};
use polars::prelude::DataFrame;
use polars_io::SerReader;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
#[cfg(test)]
use seaglass_pipeline_runtime_state::NodeRuntimeCacheState;
use seaglass_types::pipeline::{Node, Pipeline};
#[cfg(test)]
use seaglass_types::pipeline::{NodeExecutionState, Transformation};
use std::path::{Path, PathBuf};
use tracing::{debug, info};

pub mod aggregate_parser;
pub mod aggregate_validation;
pub(crate) mod artifact_digest;
#[cfg(not(target_arch = "wasm32"))]
pub mod async_data_loading;
pub mod audit_receipt;
pub mod cache_strategy;
pub mod dag_traversal;
pub mod data_format;
pub mod data_loading;
pub mod dataframe_cache;
pub mod decision_report;
pub mod deterministic_request;
pub mod errors;
#[path = "input/resolver.rs"]
pub mod input_resolver;
pub mod lazy_utils;
pub mod materialization;
pub mod memory_budget;
pub mod node_execution;
pub mod node_processor;
pub mod options;
pub mod orchestrator;
pub mod output_path_policy;
pub mod pipeline_format;
pub mod planner;
#[cfg(test)]
pub(crate) mod replay_properties;
pub mod runtime_state;
pub mod scheduler;
pub mod transformation_executor;
pub mod transformations;
pub mod validation;

// Re-export commonly used types and functions
pub use audit_receipt::{AuditDigest, ExecutionFailure, ExecutionFailureReceipt, ExecutionReceipt};
pub use cache_strategy::{
    get_cache_statistics, initialize_cache, initialize_memory_tracker, initialize_node_outputs,
};
#[allow(deprecated)]
pub use dag_traversal::{
    execute_nodes_in_order, execute_nodes_in_order_at, finalize_execution, get_final_output,
    get_node_input_dataframe,
};
pub use data_format::save_output;
pub use data_loading::load_input_data;
pub use decision_report::{
    build_execution_decision_report, CacheDecision, CacheReasonCode, CacheStatusCode,
    DecisionDiagnostic, DecisionReportInput, DecisionReportMode, ExecutionDecisionReport,
    FactSourceDecision, FactSummary, InputProvenanceCode, MaterializationDecision, NodeActionCode,
    NodeDecision, NodeReasonCode, NodeSinkDecision, PlanDecision, PlanOutcomeDecision,
    SchedulerDecision, SinkDecision, StreamingModeCode, StreamingModeDecision, ValidationDecision,
    ValidationStatusCode,
};
pub use deterministic_request::{
    execute_pipeline_with_deterministic_request, DeterministicExecutionRequest,
    DeterministicExecutionRequestError,
};
pub use errors::{ExecutionFailureReceiptError, ExecutorError};
pub use node_execution::apply_node_processing;
pub use options::{ExecutionOptions, RuntimeExtensionPolicy, SteelRuntimePolicy};
pub use output_path_policy::{OutputPathPolicy, RelativeOutputPath};
pub use pipeline_format::{
    deserialize_pipeline, deserialize_pipeline_str, nickel_to_pipeline, pipeline_to_nickel,
    pipeline_to_nickel_styled, serialize_pipeline, PipelineFormat, ALL_FORMATS,
};
pub use planner::{
    decide_streaming_request_policy, ExecutionFacts, FactSource, FileArtifactDirection,
    FileArtifactFact, StreamingChunkEstimate, StreamingProgressEstimateMethod,
    StreamingProgressFacts, StreamingRequestFacts, StreamingRequestPolicy,
};

pub mod data_format_owner {
    pub use super::data_format::{
        plan_native_file_sink, validate_native_file_sink_request, write_planned_dataframe_to_file,
        DataFrameWriteTarget, NativeFileSinkFormat, NativeFileSinkLimits, NativeFileSinkPlan,
        NativeFileSinkPolicyRequest, NativeFileSinkShape,
    };
}

pub mod materialization_owner {
    pub use super::materialization::{
        decide_materialization, should_materialize_node, MaterializationDecision,
        MaterializationDecisionInput, MaterializationDecisionReason, MaterializationPolicy,
    };
}

pub mod memory_budget_owner {
    pub use super::memory_budget::configured_memory_budget_bytes;
}

pub mod planner_owner {
    pub use super::planner::{
        build_execution_plan, decide_streaming_request_policy, validate_pipeline_role_preflight,
        validate_pipeline_role_preflight_with_metadata, ExecutionFacts, ExecutionNodeRoleMetadata,
        ExecutionPlan, FactSource, FileArtifactDirection, FileArtifactFact, NodeRolePreflight,
        PolicyOutcome, SchedulerPolicy, SinkPolicy, StreamingChunkEstimate,
        StreamingProgressEstimateMethod, StreamingProgressFacts, StreamingRequestFacts,
        StreamingRequestPolicy,
    };
}

pub mod output_policy_owner {
    pub use super::output_path_policy::{
        open_default_output_file, validate_default_output_path, validate_relative_output_path,
        OutputPathPolicy, RelativeOutputPath, RelativeOutputPathDecision, TrustedOutputPath,
    };
}

#[cfg(test)]
mod owner_export_tests {
    use super::data_format_owner::{
        plan_native_file_sink, DataFrameWriteTarget, NativeFileSinkFormat,
        NativeFileSinkPolicyRequest, NativeFileSinkShape,
    };
    use super::materialization_owner::{
        decide_materialization, MaterializationDecisionInput, MaterializationDecisionReason,
        MaterializationPolicy,
    };
    use super::output_policy_owner::RelativeOutputPath;
    use super::{
        errors, options, ExecutionFailureReceiptError, ExecutionOptions, ExecutorError,
        RuntimeExtensionPolicy, SteelRuntimePolicy,
    };
    use seaglass_types::pipeline::Node;

    const TEST_NODE_ID: &str = "owner-node";
    const TEST_NODE_NAME: &str = "Owner Node";
    const DATA_FORMAT_OWNER_TEST_ROWS: usize = 1;
    const DATA_FORMAT_OWNER_TEST_COLUMNS: usize = 1;
    const DATA_FORMAT_OWNER_TEST_ESTIMATED_BYTES: usize = 64;

    fn node_without_checkpoint() -> Node {
        Node::new(TEST_NODE_ID, TEST_NODE_NAME)
    }

    fn node_with_validation_checkpoint() -> Node {
        let mut node = node_without_checkpoint();
        node.validations.push(seaglass_types::pipeline::Validation {
            name: "owner_not_null".to_string(),
            description: None,
            expression: Some("col IS NOT NULL".to_string()),
            column: Some("col".to_string()),
            severity: Some("error".to_string()),
            active: true,
            where_clause: None,
            enabled: true,
            error_message: String::new(),
            mode: Default::default(),
            index: 0,
            color: None,
            tags: Vec::new(),
        });
        node
    }

    #[test]
    fn data_format_owner_exports_native_sink_plan_core() {
        let path = RelativeOutputPath::try_from("owner-data-format.csv".to_string())
            .expect("relative owner test path should parse");
        let target = DataFrameWriteTarget::new(&path, "csv").with_overwrite(true);
        let shape = NativeFileSinkShape {
            row_count: DATA_FORMAT_OWNER_TEST_ROWS,
            column_count: DATA_FORMAT_OWNER_TEST_COLUMNS,
            schema_field_count: DATA_FORMAT_OWNER_TEST_COLUMNS,
            estimated_byte_count: DATA_FORMAT_OWNER_TEST_ESTIMATED_BYTES,
            has_empty_column_name: false,
        };

        let plan = plan_native_file_sink(NativeFileSinkPolicyRequest::new(target, shape))
            .expect("owner export should expose pure native sink planning");

        assert_eq!(plan.file_path, &path);
        assert_eq!(plan.format, NativeFileSinkFormat::Csv);
        assert!(plan.allow_overwrite);
    }

    #[test]
    fn materialization_owner_accepts_validation_checkpoint() {
        let node = node_with_validation_checkpoint();
        let decision = decide_materialization(MaterializationDecisionInput {
            policy: MaterializationPolicy::Checkpoint,
            node: &node,
            is_join_source: false,
        });

        assert!(decision.materialize);
        assert_eq!(
            decision.reason,
            MaterializationDecisionReason::ValidationCheckpoint
        );
    }

    #[test]
    fn materialization_owner_skips_plain_lazy_node() {
        let node = node_without_checkpoint();
        let decision = decide_materialization(MaterializationDecisionInput {
            policy: MaterializationPolicy::Lazy,
            node: &node,
            is_join_source: false,
        });

        assert!(!decision.materialize);
        assert_eq!(
            decision.reason,
            MaterializationDecisionReason::LazyNoCheckpointRequired
        );
    }

    #[test]
    fn executor_facade_reexports_options_and_errors() {
        let options = ExecutionOptions::new();
        assert!(!options.enable_cache);

        let policy = RuntimeExtensionPolicy::allow_steel_scripted_transformations("owner-policy");
        assert!(matches!(
            policy.steel_scripted_transformations,
            SteelRuntimePolicy::AllowBuiltInEvaluator { .. }
        ));

        let error = ExecutorError::Configuration("owner error".to_string());
        let receipt_error = ExecutionFailureReceiptError::ReceiptConstruction(error);
        let mapped: ExecutorError = receipt_error.into();
        assert_eq!(
            mapped,
            ExecutorError::Configuration("owner error".to_string())
        );
    }

    #[test]
    fn owner_modules_expose_narrow_import_paths() {
        let options = options::ExecutionOptions::default();
        assert!(!options.require_explicit_execution_timestamp);

        let error = errors::ExecutorError::UnsupportedFeature("owner path".to_string());
        assert_eq!(
            error,
            ExecutorError::UnsupportedFeature("owner path".to_string())
        );
    }
}

#[cfg(target_arch = "wasm32")]
const DEFAULT_MEMORY_BUDGET_MB: usize = 512;
#[cfg(not(target_arch = "wasm32"))]
const DEFAULT_MEMORY_BUDGET_MB: usize = 2048;
const DEFAULT_EXECUTION_SINK_MAX_ROWS: usize = 1_000_000;
const DEFAULT_EXECUTION_SINK_MAX_COLUMNS: usize = 10_000;
const DEFAULT_EXECUTION_SINK_MAX_SCHEMA_FIELDS: usize = DEFAULT_EXECUTION_SINK_MAX_COLUMNS;
const DEFAULT_EXECUTION_SINK_MAX_ESTIMATED_BYTES: usize = 256_000_000;
const DEFAULT_EXECUTION_SINK_BYTES_PER_CELL: usize = 64;
const PRE_WRITE_SINK_ARTIFACT_REASON: &str =
    "sink artifact digest is unavailable before sink write";
const FAILED_SINK_ARTIFACT_REASON: &str =
    "sink artifact digest is unavailable because output publication failed";
const SOURCE_BOUNDED_CHUNK_EXECUTION_REASON: &str =
    "source-bounded streaming chunks execute through memory sink semantics";
const SOURCE_BOUNDED_OMITTED_FULL_OUTPUT_REASON: &str = "source-bounded file-sink execution writes the durable artifact and omits full in-memory output";
const FULL_TABLE_OUTPUT_REASON: &str = "execution result contains complete in-memory output table";
const DEFAULT_SOURCE_BOUNDED_PREVIEW_ROW_LIMIT: usize = 1;

// AIDEV-NOTE: Helper functions to reduce complexity of main executor functions

/// Imperative shell: helper to create output directory if needed
pub fn ensure_output_directory(file_path: &RelativeOutputPath) -> Result<(), ExecutorError> {
    let path = file_path.as_path();
    debug_assert!(!path.as_os_str().is_empty(), "file path must not be empty");

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| ExecutorError::IoError(format!("Failed to create directory: {e}")))?;
    }

    debug_assert!(
        path.parent().is_none_or(|parent| parent.exists()),
        "output directory should exist after creation"
    );
    Ok(())
}

/// Functional core: check if a node has valid input source.
pub fn validate_node_input_source(
    node: &Node,
    available_nodes: &[String],
) -> Result<(), ExecutorError> {
    debug_assert!(!node.id.is_empty(), "node id must not be empty");
    debug_assert!(
        available_nodes.iter().all(|id| !id.is_empty()),
        "available node ids must not be empty"
    );

    let result = match &node.input_source {
        crate::InputSource::File | crate::InputSource::Original => Ok(()),
        crate::InputSource::Node(node_id) | crate::InputSource::NodeUnmatched(node_id) => {
            debug_assert!(!node_id.is_empty(), "node_id must not be empty");
            if !available_nodes.contains(node_id) {
                return Err(ExecutorError::NodeDependency(format!(
                    "Node '{}' has invalid input source: '{}'",
                    node.id, node_id
                )));
            }
            Ok(())
        }
    };

    debug_assert!(
        result.is_ok() || matches!(result, Err(ExecutorError::NodeDependency(_))),
        "result should be Ok or NodeDependency error"
    );
    result?;

    // Also validate join_source if present
    if let Some(crate::InputSource::Node(join_id) | crate::InputSource::NodeUnmatched(join_id)) =
        &node.join_source
    {
        debug_assert!(!join_id.is_empty(), "join_id must not be empty");
        if !available_nodes.contains(join_id) {
            return Err(ExecutorError::NodeDependency(format!(
                "Node '{}' has invalid join source: '{}'",
                node.id, join_id
            )));
        }
    }

    // Validate that Join is the sole transformation on its node.
    // Join replaces the entire DataFrame, so mixing it with other transforms
    // would produce confusing results.
    let has_join = node
        .transformations
        .iter()
        .any(|t| t.enabled && t.type_name == seaglass_types::parsed::TransformationType::Join);
    if has_join {
        let enabled_count = node.transformations.iter().filter(|t| t.enabled).count();
        if enabled_count > 1 {
            return Err(ExecutorError::PipelineExecution(format!(
                "Node '{}' has a Join transformation mixed with {} other transform(s). \
                 Join must be the only transformation on a node.",
                node.id,
                enabled_count.saturating_sub(1)
            )));
        }
    }

    Ok(())
}

/// Caller-visible contract for the `ExecutionResult::output` compatibility field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionOutputContract {
    /// The compatibility output contains the complete in-memory table.
    FullTable { reason: String },
    /// Source-bounded file-sink execution wrote a durable artifact and returned bounded facts.
    SourceBoundedFileSink(SourceBoundedOutputSummary),
}

impl ExecutionOutputContract {
    fn full_table() -> Self {
        Self::FullTable {
            reason: FULL_TABLE_OUTPUT_REASON.to_string(),
        }
    }
}

/// Bounded source-bounded file-sink result facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceBoundedOutputSummary {
    pub artifact_identity: Option<String>,
    pub row_count: u64,
    pub chunk_count: u64,
    pub schema_columns: Vec<String>,
    pub preview_row_count: u64,
    pub omitted_full_output_reason: String,
}

/// Pipeline execution result
#[derive(Debug, Clone)]
pub struct ExecutionResult {
    /// Output SharedDataFrame (avoids unnecessary cloning)
    pub output: SharedDataFrame,
    /// Explicit semantics for the compatibility output field.
    pub output_contract: ExecutionOutputContract,
    /// Memory statistics if tracking was enabled
    pub memory_stats: Option<PipelineMemoryTracker>,
    /// Cache statistics if caching was enabled
    pub cache_stats: Option<crate::cache::CacheStats>,
    /// Alias for output for backwards compatibility
    pub output_df: SharedDataFrame,
    /// Execution time in milliseconds
    pub execution_time: u128,
    /// Memory usage in bytes
    pub memory_usage: Option<usize>,
    /// Number of nodes executed
    pub nodes_executed: usize,
    /// Execution errors that occurred
    pub errors: Vec<String>,
    /// Cache hits count
    pub cache_hits: usize,
    /// Cache misses count
    pub cache_misses: usize,
    /// Planner-visible policy outcome for this execution.
    pub plan_outcome: planner::PolicyOutcome,
    /// Stable, replayable audit receipt for this execution.
    pub receipt: ExecutionReceipt,
    /// Redaction-safe explanation of planner, cache, validation, and node decisions.
    pub decision_report: decision_report::ExecutionDecisionReport,
}

impl Default for ExecutionResult {
    fn default() -> Self {
        use polars::prelude::DataFrame;
        let empty_df = DataFrame::empty();
        let shared_df: SharedDataFrame = empty_df.into();

        Self {
            output: shared_df.clone(),
            output_contract: ExecutionOutputContract::full_table(),
            output_df: shared_df.clone(),
            memory_stats: None,
            cache_stats: None,
            execution_time: 0,
            memory_usage: None,
            nodes_executed: 0,
            errors: Vec::new(),
            cache_hits: 0,
            cache_misses: 0,
            plan_outcome: planner::PolicyOutcome::Supported,
            receipt: audit_receipt::empty_execution_receipt(),
            decision_report: decision_report::ExecutionDecisionReport::default(),
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "pipeline execution shell timestamp boundary"
    )
)]
pub(crate) fn execution_timestamp_boundary() -> DateTime<Utc> {
    Utc::now()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "source-bounded streaming shell timing boundary"
    )
)]
fn source_bounded_execution_start_time() -> web_time::Instant {
    web_time::Instant::now()
}

/// Imperative shell: execute a pipeline on input data with default options.
pub fn execute_pipeline(
    pipeline: &mut Pipeline,
    input_data: Option<DataFrame>,
) -> Result<DataFrame, ExecutorError> {
    debug_assert!(
        pipeline.pipeline.iter().all(|n| !n.id.is_empty()),
        "all node ids must be non-empty"
    );

    execute_pipeline_with_options(pipeline, input_data, ExecutionOptions::default())
        .map(|result| (*result.output).clone()) // Only clone when compatibility is required
}

// AIDEV-NOTE: ExecutionContext struct removed — replaced by PipelineOrchestrator.

struct ValidatedExecutionPipeline<'a> {
    pipeline: &'a mut Pipeline,
}

impl ValidatedExecutionPipeline<'_> {
    fn as_ref(&self) -> &Pipeline {
        self.pipeline
    }

    fn as_mut(&mut self) -> &mut Pipeline {
        self.pipeline
    }
}

fn failure_receipt_error(
    failure: Result<audit_receipt::ExecutionFailure, audit_receipt::AuditReceiptError>,
) -> ExecutionFailureReceiptError {
    match failure {
        Ok(failure) => ExecutionFailureReceiptError::Failure(Box::new(failure)),
        Err(error) => ExecutionFailureReceiptError::ReceiptConstruction(error.into()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ExecutionSinkLimits {
    max_rows: usize,
    max_columns: usize,
    max_schema_fields: usize,
    max_estimated_bytes: usize,
}

impl Default for ExecutionSinkLimits {
    fn default() -> Self {
        Self {
            max_rows: DEFAULT_EXECUTION_SINK_MAX_ROWS,
            max_columns: DEFAULT_EXECUTION_SINK_MAX_COLUMNS,
            max_schema_fields: DEFAULT_EXECUTION_SINK_MAX_SCHEMA_FIELDS,
            max_estimated_bytes: DEFAULT_EXECUTION_SINK_MAX_ESTIMATED_BYTES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ExecutionSinkShape {
    row_count: usize,
    column_count: usize,
    schema_field_count: usize,
    estimated_byte_count: usize,
    has_empty_column_name: bool,
}

impl ExecutionSinkShape {
    fn from_dataframe(dataframe: &DataFrame) -> Self {
        let row_count = dataframe.height();
        let column_count = dataframe.width();
        let schema_field_count = dataframe.columns().len();
        let estimated_byte_count = estimate_execution_sink_byte_count(row_count, column_count);
        let has_empty_column_name = dataframe
            .columns()
            .iter()
            .any(|column| column.name().as_str().trim().is_empty());
        Self {
            row_count,
            column_count,
            schema_field_count,
            estimated_byte_count,
            has_empty_column_name,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ExecutionSinkPolicyRequest<'a> {
    pipeline: &'a Pipeline,
    plan: &'a planner::ExecutionSinkPlan,
    limits: ExecutionSinkLimits,
}

#[derive(Debug, Clone, Copy)]
struct ExecutionSinkResultRequest<'a> {
    sink: planner::SinkPolicy,
    output: &'a SharedDataFrame,
    limits: ExecutionSinkLimits,
}

/// Configurable execution sink bounds, with caller-requested overrides.
fn execution_sink_limits(options: &ExecutionOptions) -> ExecutionSinkLimits {
    let defaults = ExecutionSinkLimits::default();
    ExecutionSinkLimits {
        max_rows: options.max_output_rows.unwrap_or(defaults.max_rows),
        max_estimated_bytes: options
            .max_output_estimated_bytes
            .unwrap_or(defaults.max_estimated_bytes),
        ..defaults
    }
}

fn validate_execution_sink_policy(
    request: ExecutionSinkPolicyRequest<'_>,
) -> Result<(), ExecutorError> {
    validate_execution_sink_limits(request.limits)?;
    validate_shared_execution_sink_plan(request.plan)?;
    match request.plan.policy {
        planner::SinkPolicy::Memory => Ok(()),
        planner::SinkPolicy::NativeFile => {
            validate_native_file_sink_policy(request.pipeline, request.plan.allow_overwrite)
        }
        planner::SinkPolicy::StreamingFile => validate_streaming_file_sink_policy(request.pipeline),
        planner::SinkPolicy::ProviderEndpoint => Err(ExecutorError::UnsupportedFeature(
            "provider endpoint sink dispatch is not configured on the pipeline executor path"
                .to_string(),
        )),
    }
}

fn validate_shared_execution_sink_plan(
    plan: &planner::ExecutionSinkPlan,
) -> Result<(), ExecutorError> {
    let decision =
        seaglass_registry_model::evaluate_shared_sink_policy(&plan.shared_policy_facts());
    if decision.admitted {
        return Ok(());
    }
    Err(ExecutorError::Configuration(format!(
        "shared sink admission denied {:?}: {}",
        decision.denial_class,
        decision
            .diagnostic
            .unwrap_or_else(|| "no diagnostic".to_string())
    )))
}

fn validate_native_file_sink_policy(
    pipeline: &Pipeline,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    let output_file = pipeline.io.output_file.as_ref().ok_or_else(|| {
        ExecutorError::Configuration("No output file specified for native file sink".to_string())
    })?;
    let output_path = RelativeOutputPath::try_from(output_file.as_str())?;
    output_path_policy::validate_default_output_path(&output_path, allow_overwrite)?;
    Ok(())
}

fn validate_streaming_file_sink_policy(pipeline: &Pipeline) -> Result<(), ExecutorError> {
    let output_file = pipeline.io.output_file.as_ref().ok_or_else(|| {
        ExecutorError::Configuration("No output file specified for streaming mode".to_string())
    })?;
    let output_path = RelativeOutputPath::try_from(output_file.as_str())?;
    output_path_policy::validate_default_output_path(&output_path, false)?;
    crate::streaming::writer::validate_streaming_sink_policy(
        crate::streaming::writer::StreamingSinkPolicyRequest {
            file_path: &output_path,
            format: pipeline.io.output_format.as_str(),
            limits: crate::streaming::writer::StreamingSinkLimits::default(),
        },
    )?;
    Ok(())
}

fn validate_execution_sink_result(
    request: ExecutionSinkResultRequest<'_>,
) -> Result<(), ExecutorError> {
    match request.sink {
        planner::SinkPolicy::Memory
        | planner::SinkPolicy::NativeFile
        | planner::SinkPolicy::StreamingFile
        | planner::SinkPolicy::ProviderEndpoint => {
            let shape = ExecutionSinkShape::from_dataframe(request.output.as_ref());
            validate_execution_sink_shape(shape, request.limits)
        }
    }
}

fn validate_execution_sink_limits(limits: ExecutionSinkLimits) -> Result<(), ExecutorError> {
    if limits.max_columns == 0 {
        return Err(ExecutorError::Configuration(
            "execution sink max_columns must be positive".to_string(),
        ));
    }
    if limits.max_schema_fields == 0 {
        return Err(ExecutorError::Configuration(
            "execution sink max_schema_fields must be positive".to_string(),
        ));
    }
    Ok(())
}

fn validate_execution_sink_shape(
    shape: ExecutionSinkShape,
    limits: ExecutionSinkLimits,
) -> Result<(), ExecutorError> {
    if shape.has_empty_column_name {
        return Err(ExecutorError::Configuration(
            "execution sink schema contains an empty column name".to_string(),
        ));
    }
    if shape.row_count > limits.max_rows {
        return Err(ExecutorError::MemoryBudgetExceeded {
            requested_bytes: saturating_usize_to_u64(shape.row_count),
            limit_bytes: saturating_usize_to_u64(limits.max_rows),
        });
    }
    if shape.column_count > limits.max_columns {
        return Err(ExecutorError::Configuration(format!(
            "execution sink has {} columns, exceeding limit {}",
            shape.column_count, limits.max_columns
        )));
    }
    if shape.schema_field_count > limits.max_schema_fields {
        return Err(ExecutorError::Configuration(format!(
            "execution sink has {} schema fields, exceeding limit {}",
            shape.schema_field_count, limits.max_schema_fields
        )));
    }
    if shape.estimated_byte_count > limits.max_estimated_bytes {
        return Err(ExecutorError::MemoryBudgetExceeded {
            requested_bytes: saturating_usize_to_u64(shape.estimated_byte_count),
            limit_bytes: saturating_usize_to_u64(limits.max_estimated_bytes),
        });
    }
    Ok(())
}

const fn estimate_execution_sink_byte_count(row_count: usize, column_count: usize) -> usize {
    row_count
        .saturating_mul(column_count)
        .saturating_mul(DEFAULT_EXECUTION_SINK_BYTES_PER_CELL)
}

fn saturating_usize_to_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}

fn validate_execution_pipeline(
    pipeline: &mut Pipeline,
) -> Result<ValidatedExecutionPipeline<'_>, ExecutorError> {
    crate::validation::pipeline::validate_pipeline(pipeline)
        .map_err(|error| ExecutorError::ValidationFailed(error.to_string()))?;
    Ok(ValidatedExecutionPipeline { pipeline })
}

/// Imperative shell: capture filesystem-derived planner facts before execution.
pub fn capture_execution_facts(
    pipeline: &Pipeline,
    input_data_provided: bool,
    options: &ExecutionOptions,
) -> Result<planner::ExecutionFacts, ExecutorError> {
    let mut facts = capture_streaming_file_facts(pipeline, input_data_provided, options);
    facts.file_artifacts = capture_file_artifact_facts(pipeline, input_data_provided, options);
    Ok(facts)
}

fn capture_streaming_file_facts(
    pipeline: &Pipeline,
    input_data_provided: bool,
    options: &ExecutionOptions,
) -> planner::ExecutionFacts {
    if input_data_provided || options.enable_streaming || options.streaming_config.is_none() {
        return planner::ExecutionFacts::default();
    }

    let Some(input_file) = pipeline.io.input_files.first() else {
        return planner::ExecutionFacts::default();
    };
    if let Err(error) = seaglass_data_io::file_formats::ensure_tabular_path_supported(input_file) {
        return unavailable_input_file_facts_with_reason(error.to_string());
    }

    match std::fs::metadata(input_file) {
        Ok(metadata) => captured_input_file_facts(metadata.len(), options),
        Err(error) => unavailable_input_file_facts(input_file, &error),
    }
}

fn captured_input_file_facts(
    file_size_bytes: u64,
    options: &ExecutionOptions,
) -> planner::ExecutionFacts {
    planner::ExecutionFacts {
        first_input_file_size_bytes: Some(file_size_bytes),
        first_input_file_size_source: planner::FactSource::CapturedAtShell,
        first_input_file_size_unavailable_reason: None,
        streaming_chunk_estimate: streaming_chunk_estimate(file_size_bytes, options),
        streaming_progress: planner::StreamingProgressFacts::from_byte_metadata(
            file_size_bytes,
            options
                .streaming_config
                .as_ref()
                .map(|config| config.chunk_size),
        ),
        file_artifacts: Vec::new(),
    }
}

fn unavailable_input_file_facts(
    input_file: &str,
    error: &std::io::Error,
) -> planner::ExecutionFacts {
    let reason = format!("failed to read metadata for '{input_file}': {error}");
    unavailable_input_file_facts_with_reason(reason)
}

fn unavailable_input_file_facts_with_reason(reason: String) -> planner::ExecutionFacts {
    planner::ExecutionFacts {
        first_input_file_size_bytes: None,
        first_input_file_size_source: planner::FactSource::CapturedAtShell,
        first_input_file_size_unavailable_reason: Some(reason.clone()),
        streaming_chunk_estimate: planner::StreamingChunkEstimate::Unknown {
            reason: reason.clone(),
        },
        streaming_progress: planner::StreamingProgressFacts::unknown(reason),
        file_artifacts: Vec::new(),
    }
}

fn capture_file_artifact_facts(
    pipeline: &Pipeline,
    input_data_provided: bool,
    options: &ExecutionOptions,
) -> Vec<planner::FileArtifactFact> {
    let mut artifacts = Vec::new();
    if !input_data_provided {
        if let Some(input_file) = pipeline.io.input_files.first() {
            if let Some(source) =
                preserves_tabular_rejection_fact(planner::FileArtifactDirection::Source, input_file)
            {
                artifacts.push(source);
            } else {
                let policy = source_artifact_digest_policy(pipeline, options);
                if let Some(source) =
                    source_file_artifact_fact(input_file, &pipeline.io.input_format, &policy)
                {
                    artifacts.push(source);
                }
            }
        }
    }
    if let Some(output_file) = pipeline.io.output_file.as_ref() {
        if let Some(sink) =
            preserves_tabular_rejection_fact(planner::FileArtifactDirection::Sink, output_file)
        {
            artifacts.push(sink);
        } else if let Some(sink) = sink_file_artifact_fact(output_file, &pipeline.io.output_format)
        {
            artifacts.push(sink);
        }
    }
    artifacts
}

fn preserves_tabular_rejection_fact(
    direction: planner::FileArtifactDirection,
    path: &str,
) -> Option<planner::FileArtifactFact> {
    let error = seaglass_data_io::file_formats::ensure_tabular_path_supported(path).err()?;
    let format = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("preserves")
        .to_ascii_lowercase();
    Some(planner::FileArtifactFact {
        direction,
        format,
        platform: current_file_artifact_platform().to_string(),
        artifact_identity: receipt_safe_file_artifact_identity(path),
        support_decision: format!("unsupported: {error}"),
        digest_algorithm: None,
        digest_hex: None,
        unavailable_reason: Some(
            "Preserves tabular request was rejected before file or connector I/O".to_string(),
        ),
    })
}

const fn current_file_artifact_platform() -> &'static str {
    #[cfg(not(target_arch = "wasm32"))]
    {
        "native"
    }
    #[cfg(target_arch = "wasm32")]
    {
        "wasm"
    }
}

fn source_file_artifact_fact(
    path: &str,
    format: &seaglass_types::parsed::ParsedFileFormat,
    policy: &ArtifactDigestPolicy,
) -> Option<planner::FileArtifactFact> {
    tabular_file_artifact_fact(
        planner::FileArtifactDirection::Source,
        path,
        format,
        digest_file_artifact(path, ArtifactDigestPhase::SourcePreRun, policy),
    )
}

fn sink_file_artifact_fact(
    path: &str,
    format: &seaglass_types::parsed::ParsedFileFormat,
) -> Option<planner::FileArtifactFact> {
    sink_file_artifact_fact_with_digest(
        path,
        format,
        ArtifactDigestCapture::Unavailable(PRE_WRITE_SINK_ARTIFACT_REASON.to_string()),
    )
}

fn published_sink_file_artifact_fact(
    path: &str,
    format: &seaglass_types::parsed::ParsedFileFormat,
) -> Option<planner::FileArtifactFact> {
    let policy = sink_artifact_digest_policy(path);
    sink_file_artifact_fact_with_digest(
        path,
        format,
        digest_file_artifact(path, ArtifactDigestPhase::SinkPostPublication, &policy),
    )
}

fn failed_sink_file_artifact_fact(
    path: &str,
    format: &seaglass_types::parsed::ParsedFileFormat,
) -> Option<planner::FileArtifactFact> {
    sink_file_artifact_fact_with_digest(
        path,
        format,
        ArtifactDigestCapture::Unavailable(FAILED_SINK_ARTIFACT_REASON.to_string()),
    )
}

fn sink_file_artifact_fact_with_digest(
    path: &str,
    format: &seaglass_types::parsed::ParsedFileFormat,
    digest: ArtifactDigestCapture,
) -> Option<planner::FileArtifactFact> {
    tabular_file_artifact_fact(planner::FileArtifactDirection::Sink, path, format, digest)
}

fn tabular_file_artifact_fact(
    direction: planner::FileArtifactDirection,
    path: &str,
    format: &seaglass_types::parsed::ParsedFileFormat,
    digest: ArtifactDigestCapture,
) -> Option<planner::FileArtifactFact> {
    let data_format = data_loading::DataFormat::from_config_string(format.as_str()).ok()?;
    let tabular_direction = match direction {
        planner::FileArtifactDirection::Source => {
            seaglass_data_io::file_formats::TabularFileDirection::Source
        }
        planner::FileArtifactDirection::Sink => {
            seaglass_data_io::file_formats::TabularFileDirection::Sink
        }
    };
    let boundary = data_loading::tabular_boundary_for_format(&data_format, tabular_direction)?;
    let (digest_algorithm, digest_hex, unavailable_reason) = digest.into_receipt_parts();
    Some(planner::FileArtifactFact {
        direction,
        format: data_format.as_str().to_ascii_lowercase(),
        platform: format!("{:?}", boundary.platform).to_ascii_lowercase(),
        artifact_identity: receipt_safe_file_artifact_identity(path),
        support_decision: support_decision(&boundary),
        digest_algorithm,
        digest_hex,
        unavailable_reason,
    })
}

fn receipt_safe_file_artifact_identity(path: &str) -> String {
    if output_path_policy::RelativeOutputPath::new(Path::new(path)).is_ok() {
        return path.to_string();
    }
    format!("blake3:{}", blake3::hash(path.as_bytes()).to_hex())
}

fn support_decision(boundary: &seaglass_data_io::file_formats::TabularFileBoundary) -> String {
    match boundary.unsupported_reason() {
        Some(reason) => format!("unsupported: {reason}"),
        None => "supported".to_string(),
    }
}

fn digest_file_artifact(
    path: &str,
    phase: ArtifactDigestPhase,
    policy: &ArtifactDigestPolicy,
) -> ArtifactDigestCapture {
    artifact_digest::capture_artifact_digest(ArtifactDigestRequest {
        path: Path::new(path),
        phase,
        policy,
    })
}

fn source_artifact_digest_policy(
    pipeline: &Pipeline,
    options: &ExecutionOptions,
) -> ArtifactDigestPolicy {
    let policy = options
        .input_load_policy
        .clone()
        .unwrap_or_else(|| data_loading::FileLoadPolicy::for_input_files(&pipeline.io.input_files));
    ArtifactDigestPolicy::new(policy)
}

fn sink_artifact_digest_policy(path: &str) -> ArtifactDigestPolicy {
    ArtifactDigestPolicy::new(data_loading::FileLoadPolicy::for_input_files(&[
        path.to_string()
    ]))
}

fn streaming_chunk_estimate(
    _file_size_bytes: u64,
    options: &ExecutionOptions,
) -> planner::StreamingChunkEstimate {
    if options.streaming_config.is_none() {
        return planner::StreamingChunkEstimate::Unknown {
            reason: "streaming config not supplied".to_string(),
        };
    }
    planner::StreamingChunkEstimate::Unknown {
        reason: "input row count not supplied".to_string(),
    }
}

fn published_sink_artifact_facts(
    pipeline: &Pipeline,
    facts: &planner::ExecutionFacts,
) -> planner::ExecutionFacts {
    update_sink_artifact_facts(pipeline, facts, published_sink_file_artifact_fact)
}

fn sink_publication_failed_facts(
    pipeline: &Pipeline,
    facts: &planner::ExecutionFacts,
) -> planner::ExecutionFacts {
    update_sink_artifact_facts(pipeline, facts, failed_sink_file_artifact_fact)
}

fn update_sink_artifact_facts(
    pipeline: &Pipeline,
    facts: &planner::ExecutionFacts,
    build_sink_fact: fn(
        &str,
        &seaglass_types::parsed::ParsedFileFormat,
    ) -> Option<planner::FileArtifactFact>,
) -> planner::ExecutionFacts {
    let mut updated = facts.clone();
    let Some(output_file) = pipeline.io.output_file.as_ref() else {
        return updated;
    };
    let Some(sink_fact) = build_sink_fact(output_file, &pipeline.io.output_format) else {
        return updated;
    };
    replace_sink_artifact_fact(&mut updated.file_artifacts, sink_fact);
    updated
}

fn replace_sink_artifact_fact(
    artifacts: &mut Vec<planner::FileArtifactFact>,
    sink_fact: planner::FileArtifactFact,
) {
    let Some(existing) = artifacts
        .iter_mut()
        .find(|artifact| artifact.direction == planner::FileArtifactDirection::Sink)
    else {
        artifacts.push(sink_fact);
        return;
    };
    *existing = sink_fact;
}

fn validate_polars_engine_policy() -> Result<(), ExecutorError> {
    seaglass_dataframe_model::polars_engine::ensure_supported_process_engine()
        .map(|_| ())
        .map_err(|error| ExecutorError::Configuration(error.to_string()))
}

fn execute_validated_pipeline_with_options(
    validated: ValidatedExecutionPipeline<'_>,
    input_data: Option<DataFrame>,
    options: ExecutionOptions,
    facts: planner::ExecutionFacts,
) -> Result<ExecutionResult, ExecutorError> {
    execute_validated_pipeline_with_options_phased(validated, input_data, options, facts)
        .map_err(ExecutionPhaseError::into_error)
}

// r[impl pipeline-execution.bounded-phase-route-values]
#[derive(Debug)]
struct ExecutionPhaseError(Box<ExecutionPhaseErrorDetails>);

#[derive(Debug)]
struct ExecutionPhaseErrorDetails {
    phase: &'static str,
    error: ExecutorError,
    pipeline_snapshot: Option<Pipeline>,
    facts: Option<planner::ExecutionFacts>,
}

impl ExecutionPhaseError {
    fn new(phase: &'static str, error: ExecutorError) -> Self {
        Self(Box::new(ExecutionPhaseErrorDetails {
            phase,
            error,
            pipeline_snapshot: None,
            facts: None,
        }))
    }

    fn with_snapshot(
        phase: &'static str,
        error: ExecutorError,
        pipeline_snapshot: &Pipeline,
        facts: planner::ExecutionFacts,
    ) -> Self {
        Self(Box::new(ExecutionPhaseErrorDetails {
            phase,
            error,
            pipeline_snapshot: Some(pipeline_snapshot.clone()),
            facts: Some(facts),
        }))
    }

    fn into_error(self) -> ExecutorError {
        self.0.error
    }

    fn into_details(self) -> ExecutionPhaseErrorDetails {
        *self.0
    }
}

fn execute_validated_pipeline_with_options_phased(
    mut validated: ValidatedExecutionPipeline<'_>,
    input_data: Option<DataFrame>,
    options: ExecutionOptions,
    facts: planner::ExecutionFacts,
) -> Result<ExecutionResult, ExecutionPhaseError> {
    tracing::debug!("Pipeline execution started");
    validate_polars_engine_policy()
        .map_err(|error| ExecutionPhaseError::new("engine_policy", error))?;

    let plan = planner::build_execution_plan(validated.as_ref(), &options, &facts)
        .map_err(|error| ExecutionPhaseError::new("planning", error))?;
    debug_assert!(
        !options.allow_output_overwrite || plan.sink_plan.allow_overwrite,
        "execution plan must retain explicit overwrite authority"
    );
    log_policy_selection(&plan);
    validate_execution_sink_policy(ExecutionSinkPolicyRequest {
        pipeline: validated.as_ref(),
        plan: &plan.sink_plan,
        limits: execution_sink_limits(&options),
    })
    .map_err(|error| ExecutionPhaseError::new("sink_policy", error))?;

    if plan.streaming_mode.mode == planner::StreamingExecutionMode::SourceBounded {
        return execute_source_bounded_streaming(validated, input_data, options, facts, plan);
    }

    let prepared_input = prepare_execution_input(
        validated.as_mut(),
        input_data,
        plan.sink_plan.policy,
        &options,
    )
    .map_err(|error| ExecutionPhaseError::new("input", error))?;
    let mut result = crate::backend::run_with_selected_backend(
        validated.as_mut(),
        prepared_input,
        &options,
        &plan,
    )
    .map_err(|error| ExecutionPhaseError::new("execution", error))?;
    if let Err(error) = validation::ensure_validation_outcome(validated.as_ref()) {
        return Err(ExecutionPhaseError::with_snapshot(
            "validation",
            error,
            validated.as_ref(),
            facts,
        ));
    }
    validate_execution_sink_result(ExecutionSinkResultRequest {
        sink: plan.sink_plan.policy,
        output: &result.output,
        limits: execution_sink_limits(&options),
    })
    .map_err(|error| ExecutionPhaseError::new("sink_result", error))?;

    if let Err(error) = publish_execution_sink_output(
        validated.as_ref(),
        &result,
        plan.sink_plan.policy,
        plan.sink_plan.allow_overwrite,
    ) {
        let failure_facts = sink_publication_failed_facts(validated.as_ref(), &facts);
        return Err(ExecutionPhaseError::with_snapshot(
            "sink",
            error,
            validated.as_ref(),
            failure_facts,
        ));
    }

    let finalized_facts = published_sink_artifact_facts(validated.as_ref(), &facts);
    result.receipt = audit_receipt::build_execution_receipt(audit_receipt::ExecutionReceiptInput {
        pipeline: validated.as_ref(),
        final_output: &result.output,
        options: &options,
        facts: &finalized_facts,
        plan: &plan,
        cache: audit_receipt::CacheAuditSummary {
            hits: result.cache_hits as u64,
            misses: result.cache_misses as u64,
        },
        diagnostics: &result.errors,
    })
    .map_err(ExecutorError::from)
    .map_err(|error| ExecutionPhaseError::new("receipt", error))?;
    result.decision_report =
        decision_report::build_execution_decision_report(decision_report::DecisionReportInput {
            pipeline: validated.as_ref(),
            plan: &plan,
            options: &options,
            facts: &finalized_facts,
            mode: decision_report::DecisionReportMode::Executed,
            diagnostics: &result.errors,
        });

    debug_assert!(
        result.nodes_executed <= validated.as_ref().pipeline.len(),
        "nodes executed should not exceed pipeline node count"
    );
    Ok(result)
}

fn execute_source_bounded_streaming(
    mut validated: ValidatedExecutionPipeline<'_>,
    input_data: Option<DataFrame>,
    options: ExecutionOptions,
    facts: planner::ExecutionFacts,
    plan: planner::ExecutionPlan,
) -> Result<ExecutionResult, ExecutionPhaseError> {
    if input_data.is_some() {
        return Err(ExecutionPhaseError::new(
            "streaming_source",
            ExecutorError::UnsupportedFeature(
                "source-bounded streaming requires file input; in-memory input uses chunked-output compatibility"
                    .to_string(),
            ),
        ));
    }

    let start = source_bounded_execution_start_time();
    let mut source = SourceBoundedCsvSource::new(validated.as_ref(), &options)
        .map_err(|error| ExecutionPhaseError::new("streaming_source", error))?;
    let mut writer = streaming_writer_for_pipeline(validated.as_ref()).map_err(|error| {
        ExecutionPhaseError::with_snapshot(
            "sink",
            error,
            validated.as_ref(),
            sink_publication_failed_facts(validated.as_ref(), &facts),
        )
    })?;
    let chunk_options = source_bounded_chunk_options(&options);
    let chunk_plan = planner::build_execution_plan(validated.as_ref(), &chunk_options, &facts)
        .map_err(|error| ExecutionPhaseError::new("planning", error))?;
    let mut accumulator =
        SourceBoundedResultAccumulator::new(SourceBoundedPreviewPolicy::default())
            .map_err(|error| ExecutionPhaseError::new("streaming_output", error))?;
    let mut nodes_executed = 0usize;
    let mut cache_hits = 0usize;
    let mut cache_misses = 0usize;
    let mut final_pipeline_state = validated.as_ref().clone();

    while let Some(chunk) = source
        .next_chunk()
        .map_err(|error| ExecutionPhaseError::new("streaming_source", error))?
    {
        let mut chunk_pipeline = validated.as_ref().clone();
        let chunk_result = crate::backend::run_with_selected_backend(
            &mut chunk_pipeline,
            Some(chunk),
            &chunk_options,
            &chunk_plan,
        )
        .map_err(|error| ExecutionPhaseError::new("execution", error))?;
        writer
            .write_chunk(chunk_result.output.as_ref())
            .map_err(|error| {
                ExecutionPhaseError::with_snapshot(
                    "sink",
                    error,
                    &chunk_pipeline,
                    sink_publication_failed_facts(&chunk_pipeline, &facts),
                )
            })?;
        accumulator
            .observe_chunk(chunk_result.output.as_ref())
            .map_err(|error| ExecutionPhaseError::new("streaming_output", error))?;
        nodes_executed = nodes_executed.saturating_add(chunk_result.nodes_executed);
        cache_hits = cache_hits.saturating_add(chunk_result.cache_hits);
        cache_misses = cache_misses.saturating_add(chunk_result.cache_misses);
        final_pipeline_state = chunk_pipeline;
    }

    writer.finalize().map_err(|error| {
        ExecutionPhaseError::with_snapshot(
            "sink",
            error,
            &final_pipeline_state,
            sink_publication_failed_facts(&final_pipeline_state, &facts),
        )
    })?;

    *validated.as_mut() = final_pipeline_state;
    let output_contract = accumulator.finish(validated.as_ref());
    let shared_output = SharedDataFrame::from(DataFrame::empty());
    let finalized_facts = source_bounded_result_facts(
        &published_sink_artifact_facts(validated.as_ref(), &facts),
        &output_contract,
    )
    .map_err(|error| ExecutionPhaseError::new("streaming_output", error))?;
    let diagnostics = vec![
        SOURCE_BOUNDED_CHUNK_EXECUTION_REASON.to_string(),
        SOURCE_BOUNDED_OMITTED_FULL_OUTPUT_REASON.to_string(),
    ];
    let receipt = audit_receipt::build_execution_receipt(audit_receipt::ExecutionReceiptInput {
        pipeline: validated.as_ref(),
        final_output: &shared_output,
        options: &options,
        facts: &finalized_facts,
        plan: &plan,
        cache: audit_receipt::CacheAuditSummary {
            hits: cache_hits as u64,
            misses: cache_misses as u64,
        },
        diagnostics: &diagnostics,
    })
    .map_err(ExecutorError::from)
    .map_err(|error| ExecutionPhaseError::new("receipt", error))?;
    let decision_report =
        decision_report::build_execution_decision_report(decision_report::DecisionReportInput {
            pipeline: validated.as_ref(),
            plan: &plan,
            options: &options,
            facts: &finalized_facts,
            mode: decision_report::DecisionReportMode::Executed,
            diagnostics: &diagnostics,
        });

    Ok(ExecutionResult {
        output: shared_output.clone(),
        output_contract,
        output_df: shared_output,
        memory_stats: None,
        cache_stats: None,
        execution_time: start.elapsed().as_millis(),
        memory_usage: None,
        nodes_executed,
        errors: diagnostics,
        cache_hits,
        cache_misses,
        plan_outcome: plan.outcome,
        receipt,
        decision_report,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SourceBoundedPreviewPolicy {
    row_limit: usize,
}

impl Default for SourceBoundedPreviewPolicy {
    fn default() -> Self {
        Self {
            row_limit: DEFAULT_SOURCE_BOUNDED_PREVIEW_ROW_LIMIT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SourceBoundedResultAccumulator {
    policy: SourceBoundedPreviewPolicy,
    chunk_count: u64,
    row_count: u64,
    schema_columns: Vec<String>,
    preview_row_count: u64,
}

impl SourceBoundedResultAccumulator {
    fn new(policy: SourceBoundedPreviewPolicy) -> Result<Self, ExecutorError> {
        validate_source_bounded_preview_policy(policy)?;
        Ok(Self {
            policy,
            chunk_count: 0,
            row_count: 0,
            schema_columns: Vec::new(),
            preview_row_count: 0,
        })
    }

    fn observe_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        if self.schema_columns.is_empty() {
            self.schema_columns = chunk
                .get_column_names()
                .into_iter()
                .map(ToString::to_string)
                .collect();
        }

        let chunk_rows = usize_to_u64(chunk.height(), "source-bounded chunk row count")?;
        self.row_count = self
            .row_count
            .checked_add(chunk_rows)
            .ok_or_else(|| source_bounded_counter_overflow("row count"))?;
        self.chunk_count = self
            .chunk_count
            .checked_add(1)
            .ok_or_else(|| source_bounded_counter_overflow("chunk count"))?;
        let preview_limit =
            usize_to_u64(self.policy.row_limit, "source-bounded preview row limit")?;
        let remaining_preview_rows = preview_limit.saturating_sub(self.preview_row_count);
        let preview_rows = chunk_rows.min(remaining_preview_rows);
        self.preview_row_count = self
            .preview_row_count
            .checked_add(preview_rows)
            .ok_or_else(|| source_bounded_counter_overflow("preview row count"))?;
        Ok(())
    }

    fn finish(&self, pipeline: &Pipeline) -> ExecutionOutputContract {
        ExecutionOutputContract::SourceBoundedFileSink(SourceBoundedOutputSummary {
            artifact_identity: pipeline
                .io
                .output_file
                .as_deref()
                .map(receipt_safe_file_artifact_identity),
            row_count: self.row_count,
            chunk_count: self.chunk_count,
            schema_columns: self.schema_columns.clone(),
            preview_row_count: self.preview_row_count,
            omitted_full_output_reason: SOURCE_BOUNDED_OMITTED_FULL_OUTPUT_REASON.to_string(),
        })
    }
}

fn validate_source_bounded_preview_policy(
    policy: SourceBoundedPreviewPolicy,
) -> Result<(), ExecutorError> {
    if policy.row_limit == 0 {
        return Err(ExecutorError::Configuration(
            "source-bounded preview row limit must be greater than zero".to_string(),
        ));
    }
    Ok(())
}

fn usize_to_u64(value: usize, label: &str) -> Result<u64, ExecutorError> {
    u64::try_from(value).map_err(|_| {
        ExecutorError::Configuration(format!(
            "{label} exceeds u64 range for source-bounded result facts"
        ))
    })
}

fn source_bounded_counter_overflow(label: &str) -> ExecutorError {
    ExecutorError::Configuration(format!(
        "source-bounded {label} exceeded u64 range while summarizing output"
    ))
}

fn source_bounded_result_facts(
    facts: &planner::ExecutionFacts,
    output_contract: &ExecutionOutputContract,
) -> Result<planner::ExecutionFacts, ExecutorError> {
    let ExecutionOutputContract::SourceBoundedFileSink(summary) = output_contract else {
        return Ok(facts.clone());
    };
    let chunk_count = usize::try_from(summary.chunk_count).map_err(|_| {
        ExecutorError::Configuration(
            "source-bounded chunk count exceeds platform capacity for planner facts".to_string(),
        )
    })?;

    let mut result = facts.clone();
    result.streaming_chunk_estimate = planner::StreamingChunkEstimate::Known {
        chunks: chunk_count,
    };
    result.streaming_progress =
        planner::StreamingProgressFacts::from_row_count(summary.row_count, None)
            .map_err(|error| ExecutorError::Configuration(error.diagnostic().to_string()))?;
    Ok(result)
}

struct SourceBoundedCsvSource {
    path: PathBuf,
    has_header: bool,
    chunk_size: usize,
    offset: usize,
    finished: bool,
}

impl SourceBoundedCsvSource {
    fn new(pipeline: &Pipeline, options: &ExecutionOptions) -> Result<Self, ExecutorError> {
        let input_path = pipeline.io.input_files.first().ok_or_else(|| {
            ExecutorError::Configuration(
                "source-bounded streaming requires exactly one file input".to_string(),
            )
        })?;
        let policy = options.input_load_policy.clone().unwrap_or_else(|| {
            data_loading::FileLoadPolicy::for_input_files(&pipeline.io.input_files)
        });
        let path = data_loading::validate_input_path(input_path, &policy)?;
        let chunk_size = source_bounded_chunk_size(options)?;
        Ok(Self {
            path,
            has_header: pipeline.io.has_header,
            chunk_size,
            offset: 0,
            finished: false,
        })
    }

    fn next_chunk(&mut self) -> Result<Option<DataFrame>, ExecutorError> {
        if self.finished {
            return Ok(None);
        }

        let chunk = read_source_bounded_csv_chunk(
            &self.path,
            self.has_header,
            self.offset,
            self.chunk_size,
        )?;
        if chunk.height() == 0 {
            self.finished = true;
            if self.offset == 0 && chunk.width() > 0 {
                return Ok(Some(chunk));
            }
            return Ok(None);
        }
        self.offset = self.offset.saturating_add(chunk.height());
        Ok(Some(chunk))
    }
}

fn source_bounded_chunk_size(options: &ExecutionOptions) -> Result<usize, ExecutorError> {
    let Some(config) = options.streaming_config.as_ref() else {
        return Err(ExecutorError::Configuration(
            "source-bounded streaming requires streaming_config".to_string(),
        ));
    };
    let chunk_size = usize::try_from(config.chunk_size).map_err(|_| {
        ExecutorError::Configuration("streaming chunk size exceeds platform capacity".to_string())
    })?;
    if chunk_size == 0 {
        return Err(ExecutorError::Configuration(
            "streaming chunk size must be greater than zero".to_string(),
        ));
    }
    Ok(chunk_size)
}

fn read_source_bounded_csv_chunk(
    path: &Path,
    has_header: bool,
    offset: usize,
    chunk_size: usize,
) -> Result<DataFrame, ExecutorError> {
    let file = std::fs::File::open(path)
        .map_err(|error| ExecutorError::IoError(format!("Failed to open CSV chunk: {error}")))?;
    let mut read_options = data_loading::csv_read_options(has_header);
    read_options.raise_if_empty = false;
    read_options.n_rows = Some(chunk_size);
    if has_header {
        read_options.skip_rows_after_header = offset;
    } else {
        read_options.skip_rows = offset;
    }
    read_options
        .into_reader_with_file_handle(file)
        .finish()
        .map_err(|error| ExecutorError::DataLoading(format!("Failed to read CSV chunk: {error}")))
}

fn source_bounded_chunk_options(options: &ExecutionOptions) -> ExecutionOptions {
    let mut chunk_options = options.clone();
    chunk_options.enable_streaming = false;
    chunk_options.streaming_config = None;
    chunk_options.enable_cache = false;
    chunk_options.cache = crate::cache::port::CacheCapability::disabled();
    chunk_options.track_memory = false;
    chunk_options.execution_facts = None;
    chunk_options
}

/// Result of side-effect-free preflight planning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelinePreflightResult {
    /// Planner-visible policy outcome for this preflight.
    pub plan_outcome: planner::PolicyOutcome,
    /// Redaction-safe preflight decision report.
    pub decision_report: decision_report::ExecutionDecisionReport,
}

/// Imperative shell: preflight a pipeline with shell fact capture when needed.
pub fn preflight_pipeline_with_options(
    pipeline: &mut Pipeline,
    input_data_provided: bool,
    options: ExecutionOptions,
) -> Result<PipelinePreflightResult, ExecutorError> {
    let facts = options
        .execution_facts
        .clone()
        .map(Ok)
        .unwrap_or_else(|| capture_execution_facts(pipeline, input_data_provided, &options))?;
    preflight_pipeline_with_options_and_facts(pipeline, options, facts)
}

/// Functional core: preflight with caller-supplied options and facts.
pub fn preflight_pipeline_with_options_and_facts(
    pipeline: &mut Pipeline,
    options: ExecutionOptions,
    facts: planner::ExecutionFacts,
) -> Result<PipelinePreflightResult, ExecutorError> {
    let validated = validate_execution_pipeline(pipeline)?;
    let plan = planner::build_execution_plan(validated.as_ref(), &options, &facts)?;
    validate_execution_sink_policy(ExecutionSinkPolicyRequest {
        pipeline: validated.as_ref(),
        plan: &plan.sink_plan,
        limits: ExecutionSinkLimits::default(),
    })?;
    let decision_report =
        decision_report::build_execution_decision_report(decision_report::DecisionReportInput {
            pipeline: validated.as_ref(),
            plan: &plan,
            options: &options,
            facts: &facts,
            mode: decision_report::DecisionReportMode::Preflight,
            diagnostics: &[],
        });
    Ok(PipelinePreflightResult {
        plan_outcome: plan.outcome,
        decision_report,
    })
}

/// Imperative shell: execute a pipeline on input data with optimization options.
///
/// Policy selection now happens in the planner. Every execution path calls the
/// unified orchestrator exactly once, then optional sink post-processing writes
/// the requested output format.
pub fn execute_pipeline_with_options(
    pipeline: &mut Pipeline,
    input_data: Option<DataFrame>,
    options: ExecutionOptions,
) -> Result<ExecutionResult, ExecutorError> {
    require_execution_timestamp_for_replay(&options)?;
    let execution_timestamp = options
        .execution_timestamp
        .unwrap_or_else(execution_timestamp_boundary);
    let options = options_with_execution_timestamp(options, execution_timestamp);
    let facts = options
        .execution_facts
        .clone()
        .map(Ok)
        .unwrap_or_else(|| capture_execution_facts(pipeline, input_data.is_some(), &options))?;
    execute_pipeline_with_options_and_facts_at(
        pipeline,
        input_data,
        options,
        facts,
        execution_timestamp,
    )
}

/// Imperative shell: execute with options and return a replayable failure receipt
/// when validation, fact capture, planning, or execution fails before successful
/// completion.
pub fn execute_pipeline_with_failure_receipt(
    pipeline: &mut Pipeline,
    input_data: Option<DataFrame>,
    options: ExecutionOptions,
) -> Result<ExecutionResult, ExecutionFailureReceiptError> {
    if options.execution_timestamp.is_none() {
        return Err(ExecutionFailureReceiptError::ReceiptConstruction(
            missing_replay_timestamp_error(),
        ));
    }

    let execution_timestamp = options
        .execution_timestamp
        .unwrap_or_else(execution_timestamp_boundary);
    let options = options_with_execution_timestamp(options, execution_timestamp);
    debug_assert!(options.execution_timestamp.is_some());
    debug_assert!(pipeline
        .pipeline
        .iter()
        .all(|node| !node.id.trim().is_empty()));
    let receipt_pipeline = pipeline.clone();
    let facts = options
        .execution_facts
        .clone()
        .map(Ok)
        .unwrap_or_else(|| capture_execution_facts(pipeline, input_data.is_some(), &options))
        .map_err(|error| {
            let error = error.to_string();
            failure_receipt_error(audit_receipt::build_execution_failure(
                audit_receipt::ExecutionFailureInput {
                    pipeline: &receipt_pipeline,
                    options: &options,
                    facts: &planner::ExecutionFacts::default(),
                    failed_phase: "facts",
                    error: &error,
                    diagnostics: std::slice::from_ref(&error),
                },
            ))
        })?;

    execute_pipeline_with_failure_receipt_at(
        pipeline,
        input_data,
        options,
        facts,
        execution_timestamp,
    )
}

/// Functional-core entry point: execute with caller-supplied timestamp and facts.
pub fn execute_pipeline_with_options_and_facts_at(
    pipeline: &mut Pipeline,
    input_data: Option<DataFrame>,
    options: ExecutionOptions,
    facts: planner::ExecutionFacts,
    execution_timestamp: DateTime<Utc>,
) -> Result<ExecutionResult, ExecutorError> {
    let validated = validate_execution_pipeline(pipeline)?;
    execute_validated_pipeline_with_options(
        validated,
        input_data,
        options_with_execution_timestamp(options, execution_timestamp),
        facts,
    )
}

/// Functional-core entry point: execute with a caller-supplied timestamp and return a receipt on pre-mutation failure.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "failure receipt entrypoint is covered by no-mutation replay tests"
    )
)]
pub fn execute_pipeline_with_failure_receipt_at(
    pipeline: &mut Pipeline,
    input_data: Option<DataFrame>,
    options: ExecutionOptions,
    facts: planner::ExecutionFacts,
    execution_timestamp: DateTime<Utc>,
) -> Result<ExecutionResult, ExecutionFailureReceiptError> {
    let options = options_with_execution_timestamp(options, execution_timestamp);
    let receipt_pipeline = pipeline.clone();
    let validated = validate_execution_pipeline(pipeline).map_err(|error| {
        let error = error.to_string();
        failure_receipt_error(audit_receipt::build_execution_failure(
            audit_receipt::ExecutionFailureInput {
                pipeline: &receipt_pipeline,
                options: &options,
                facts: &facts,
                failed_phase: "validation",
                error: &error,
                diagnostics: std::slice::from_ref(&error),
            },
        ))
    })?;

    execute_validated_pipeline_with_options_phased(
        validated,
        input_data,
        options.clone(),
        facts.clone(),
    )
    .map_err(|phase_error| {
        let details = phase_error.into_details();
        let error = details.error.to_string();
        let failure_pipeline = details
            .pipeline_snapshot
            .as_ref()
            .unwrap_or(&receipt_pipeline);
        let failure_facts = details.facts.as_ref().unwrap_or(&facts);
        failure_receipt_error(audit_receipt::build_execution_failure(
            audit_receipt::ExecutionFailureInput {
                pipeline: failure_pipeline,
                options: &options,
                facts: failure_facts,
                failed_phase: details.phase,
                error: &error,
                diagnostics: std::slice::from_ref(&error),
            },
        ))
    })
}

/// Functional-core entry point: execute with a caller-supplied semantic timestamp.
pub fn execute_pipeline_with_options_at(
    pipeline: &mut Pipeline,
    input_data: Option<DataFrame>,
    options: ExecutionOptions,
    execution_timestamp: DateTime<Utc>,
) -> Result<ExecutionResult, ExecutorError> {
    let facts = options.execution_facts.clone().unwrap_or_default();
    execute_pipeline_with_options_and_facts_at(
        pipeline,
        input_data,
        options,
        facts,
        execution_timestamp,
    )
}

fn log_policy_selection(plan: &planner::ExecutionPlan) {
    match &plan.outcome {
        planner::PolicyOutcome::Supported => {
            info!(
                "Execution plan: scheduler={:?}, sink={:?}, materialization={:?}",
                plan.scheduler, plan.sink, plan.materialization
            );
        }
        planner::PolicyOutcome::SupportedWithBarriers => {
            info!(
                "Execution plan uses explicit barriers: scheduler={:?}, sink={:?}, barriers={:?}",
                plan.scheduler, plan.sink, plan.barrier_node_ids
            );
        }
        planner::PolicyOutcome::Downgraded { reason } => {
            info!(
                "Execution plan downgraded to scheduler={:?}, sink={:?}: {}",
                plan.scheduler, plan.sink, reason
            );
        }
    }
}

fn prepare_execution_input(
    pipeline: &mut Pipeline,
    input_data: Option<DataFrame>,
    sink: planner::SinkPolicy,
    options: &ExecutionOptions,
) -> Result<Option<DataFrame>, ExecutorError> {
    debug_assert!(
        pipeline.pipeline.iter().all(|node| !node.id.is_empty()),
        "pipeline node ids must be non-empty before input preparation"
    );
    debug_assert!(
        pipeline
            .io
            .input_files
            .iter()
            .all(|path| !path.trim().is_empty()),
        "input file paths must be non-empty"
    );

    if input_data.is_some() {
        return Ok(input_data);
    }

    let has_in_memory_input = pipeline.original_df.width() > 0 || pipeline.original_df.height() > 0;
    if has_in_memory_input {
        return Ok(None);
    }

    if !pipeline.io.input_files.is_empty() {
        if let Some(policy) = options.input_load_policy.as_ref() {
            return data_loading::load_input_data_with_policy(pipeline, policy).map(Some);
        }
        return load_input_data(pipeline).map(Some);
    }

    if sink == planner::SinkPolicy::StreamingFile {
        return Err(ExecutorError::Configuration(
            "Streaming execution requires input_data or pipeline.io.input_files".to_string(),
        ));
    }

    Ok(None)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DataFrameRowChunk {
    offset: i64,
    len: usize,
}

fn streaming_output_row_chunks(
    row_count: usize,
    max_chunk_rows: usize,
) -> Result<Vec<DataFrameRowChunk>, ExecutorError> {
    if max_chunk_rows == 0 {
        return Err(ExecutorError::Configuration(
            "streaming output chunk row limit must be positive".to_string(),
        ));
    }

    if row_count == 0 {
        return Ok(vec![DataFrameRowChunk { offset: 0, len: 0 }]);
    }

    let chunk_count = row_count.saturating_add(max_chunk_rows.saturating_sub(1)) / max_chunk_rows;
    let mut chunks = Vec::with_capacity(chunk_count);
    let mut start = 0usize;
    while start < row_count {
        let remaining = row_count.saturating_sub(start);
        let len = remaining.min(max_chunk_rows);
        chunks.push(DataFrameRowChunk {
            offset: row_offset_to_i64(start)?,
            len,
        });
        start = start.saturating_add(len);
    }
    Ok(chunks)
}

fn row_offset_to_i64(offset: usize) -> Result<i64, ExecutorError> {
    i64::try_from(offset).map_err(|_| {
        ExecutorError::Configuration(format!(
            "streaming output row offset {offset} exceeds platform slice capacity"
        ))
    })
}

fn publish_execution_sink_output(
    pipeline: &Pipeline,
    result: &ExecutionResult,
    sink: planner::SinkPolicy,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    match sink {
        planner::SinkPolicy::Memory => Ok(()),
        planner::SinkPolicy::NativeFile => write_native_output(pipeline, result, allow_overwrite),
        planner::SinkPolicy::StreamingFile => write_streaming_output(pipeline, result),
        planner::SinkPolicy::ProviderEndpoint => Err(ExecutorError::UnsupportedFeature(
            "provider endpoint sink dispatch is not configured on the pipeline executor path"
                .to_string(),
        )),
    }
}

fn write_native_output(
    pipeline: &Pipeline,
    result: &ExecutionResult,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    debug_assert!(pipeline.io.output_file.is_some());
    let mut output = result.output.as_ref().clone();
    data_format::save_output_with_overwrite(&mut output, pipeline, allow_overwrite)
}

fn write_streaming_output(
    pipeline: &Pipeline,
    result: &ExecutionResult,
) -> Result<(), ExecutorError> {
    let limits = crate::streaming::writer::StreamingSinkLimits::default();
    let mut writer = streaming_writer_for_pipeline(pipeline)?;
    let output_df = result.output.as_ref();
    for chunk in streaming_output_row_chunks(output_df.height(), limits.max_chunk_rows)? {
        let output_chunk = output_df.slice(chunk.offset, chunk.len);
        writer.write_chunk(&output_chunk)?;
    }
    writer.finalize()?;
    Ok(())
}

fn streaming_writer_for_pipeline(
    pipeline: &Pipeline,
) -> Result<crate::streaming::writer::StreamingWriter, ExecutorError> {
    let output_file = pipeline.io.output_file.as_ref().ok_or_else(|| {
        ExecutorError::Configuration("No output file specified for streaming mode".to_string())
    })?;
    let output_path = RelativeOutputPath::try_from(output_file.as_str())?;
    ensure_output_directory(&output_path)?;
    crate::streaming::writer::StreamingWriter::new_native_with_limits(
        output_path,
        pipeline.io.output_format.as_str(),
        crate::streaming::writer::StreamingSinkLimits::default(),
    )
}

// AIDEV-NOTE: prepare_pipeline_for_execution, print_execution_reports removed —
// replaced by PipelineOrchestrator.

/// Imperative shell: apply transformations to a node and return the result (legacy API compatibility).
///
/// Deprecated: use [`reapply_node_transformations_at`] when deterministic SQL
/// timestamp behavior matters.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "pipeline node indexes are Vec indexes"
    )
)]
#[deprecated(
    since = "0.1.0",
    note = "use reapply_node_transformations_at with an explicit timestamp"
)]
pub fn reapply_node_transformations(
    pipeline: &mut Pipeline,
    node_n: usize,
) -> Result<Option<DataFrame>, ExecutorError> {
    reapply_node_transformations_at(pipeline, node_n, execution_timestamp_boundary())
}

/// Imperative shell: apply transformations to a node with an explicit execution timestamp.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "pipeline node indexes are Vec indexes"
    )
)]
pub fn reapply_node_transformations_at(
    pipeline: &mut Pipeline,
    node_n: usize,
    now_utc: DateTime<Utc>,
) -> Result<Option<DataFrame>, ExecutorError> {
    debug_assert!(
        node_n < pipeline.pipeline.len(),
        "node index should be within pipeline bounds"
    );

    let input_df = get_node_input_dataframe(pipeline, node_n)?;

    debug!(
        "reapply_node_transformations: node={} input={}x{}",
        node_n,
        input_df.height(),
        input_df.width()
    );

    let node = pipeline
        .pipeline
        .get_mut(node_n)
        .ok_or_else(|| ExecutorError::NodeDependency("Node not found".to_string()))?;

    debug_assert!(!node.id.is_empty(), "node id should not be empty");

    let output_df_shared = apply_node_processing(
        node,
        input_df,
        None, // reapply does not support Join nodes
        &crate::lazy_execution::ExecutionContext::new_at(now_utc),
    )?;

    debug!(
        "reapply_node_transformations: node={} output={}x{}",
        node_n,
        output_df_shared.height(),
        output_df_shared.width()
    );

    node.output_df = Some(output_df_shared.clone());
    let output_df = (*output_df_shared).clone();

    debug_assert!(
        output_df.width() == output_df_shared.width(),
        "cloned output should match shared output dimensions"
    );
    if let Some(ref cached) = node.output_df {
        debug_assert_eq!(
            cached.width(),
            output_df.width(),
            "node cached output should match returned output"
        );
    }

    Ok(Some(output_df))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use polars::prelude::*;
    use seaglass_types::parsed::TransformationType;
    use std::collections::HashMap;

    const BLAKE3_HEX_LEN: usize = 64;
    const MAX_INLINE_EXECUTION_PHASE_ERROR_BYTES: usize = std::mem::size_of::<usize>();
    const EXPECTED_FAILURE_PHASE: &str = "execution";
    const EXPECTED_FAILURE_MESSAGE: &str = "fixture failure";

    // r[verify pipeline-execution.bounded-phase-route-values.scenario.strict-gate]
    #[test]
    fn execution_phase_error_inline_size_stays_bounded() {
        let actual_bytes = std::mem::size_of::<ExecutionPhaseError>();

        assert!(
            actual_bytes <= MAX_INLINE_EXECUTION_PHASE_ERROR_BYTES,
            "ExecutionPhaseError uses {actual_bytes} inline bytes; maximum is {MAX_INLINE_EXECUTION_PHASE_ERROR_BYTES}"
        );
    }

    #[test]
    fn execution_phase_error_preserves_snapshot_context() {
        let pipeline = Pipeline::new();
        let facts = planner::ExecutionFacts::default();
        let details = ExecutionPhaseError::with_snapshot(
            EXPECTED_FAILURE_PHASE,
            ExecutorError::InvalidState(EXPECTED_FAILURE_MESSAGE.to_string()),
            &pipeline,
            facts,
        )
        .into_details();

        assert_eq!(details.phase, EXPECTED_FAILURE_PHASE);
        assert_eq!(
            details.error,
            ExecutorError::InvalidState(EXPECTED_FAILURE_MESSAGE.to_string())
        );
        assert!(details.pipeline_snapshot.is_some());
        assert!(details.facts.is_some());
    }

    #[test]
    fn execution_phase_error_without_snapshot_stays_context_free() {
        let details = ExecutionPhaseError::new(
            EXPECTED_FAILURE_PHASE,
            ExecutorError::InvalidState(EXPECTED_FAILURE_MESSAGE.to_string()),
        )
        .into_details();

        assert_eq!(details.phase, EXPECTED_FAILURE_PHASE);
        assert_eq!(
            details.error,
            ExecutorError::InvalidState(EXPECTED_FAILURE_MESSAGE.to_string())
        );
        assert!(details.pipeline_snapshot.is_none());
        assert!(details.facts.is_none());
    }

    fn sql_now_pipeline() -> Pipeline {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new("sql_now", "SQL now");
        node.transformations.push(Transformation {
            type_name: TransformationType::SqlQuery,
            enabled: true,
            params: Some(HashMap::from([
                (
                    "query".to_string(),
                    "SELECT value, NOW() AS execution_time FROM input".to_string(),
                ),
                ("table_name".to_string(), "input".to_string()),
            ])),
            ..Default::default()
        });
        pipeline.pipeline = vec![node];
        pipeline
    }

    fn run_sql_now(execution_timestamp: DateTime<Utc>) -> String {
        let input = df!("value" => [1i64]).expect("input DataFrame should build");
        let result = execute_pipeline_with_options_at(
            &mut sql_now_pipeline(),
            Some(input),
            ExecutionOptions::default(),
            execution_timestamp,
        )
        .expect("pipeline should execute with explicit timestamp");
        result
            .output
            .column("execution_time")
            .expect("SQL output should contain execution_time")
            .get(0)
            .expect("timestamp cell should exist")
            .to_string()
    }

    fn run_sql_now_receipt(execution_timestamp: DateTime<Utc>) -> ExecutionReceipt {
        run_sql_now_receipt_with_options(execution_timestamp, ExecutionOptions::default())
    }

    fn run_sql_now_receipt_with_options(
        execution_timestamp: DateTime<Utc>,
        options: ExecutionOptions,
    ) -> ExecutionReceipt {
        let input = df!("value" => [1i64]).expect("input DataFrame should build");
        execute_pipeline_with_options_at(
            &mut sql_now_pipeline(),
            Some(input),
            options,
            execution_timestamp,
        )
        .expect("pipeline should execute with caller-supplied options")
        .receipt
    }

    fn cached_sql_now_options(cache_dir: &std::path::Path) -> ExecutionOptions {
        let mut options = ExecutionOptions::default();
        let config = crate::cache::CacheConfig {
            cache_dir: cache_dir.to_path_buf(),
            max_size_mb: 32,
            expiration_seconds: 3_600,
            compress: true,
        };
        let adapter = crate::cache::NativeCacheAdapter::new(config)
            .expect("native SQL cache should initialize");
        options.enable_cache = true;
        options.cache = crate::cache::provider::CacheCapability::enabled(adapter);
        options
    }

    fn run_cached_sql_now(
        cache_dir: &std::path::Path,
        execution_timestamp: DateTime<Utc>,
    ) -> ExecutionResult {
        let input = df!("value" => [1i64]).expect("input DataFrame should build");
        execute_pipeline_with_options_at(
            &mut sql_now_pipeline(),
            Some(input),
            cached_sql_now_options(cache_dir),
            execution_timestamp,
        )
        .expect("cached pipeline should execute with explicit timestamp")
    }

    #[test]
    fn streaming_output_row_chunks_split_large_result() -> Result<(), ExecutorError> {
        const TOTAL_ROWS: usize = 250_001;
        const MAX_CHUNK_ROWS: usize = 100_000;
        const SECOND_OFFSET: i64 = 100_000;
        const THIRD_OFFSET: i64 = 200_000;
        const FINAL_CHUNK_ROWS: usize = 50_001;

        let chunks = streaming_output_row_chunks(TOTAL_ROWS, MAX_CHUNK_ROWS)?;

        assert_eq!(
            chunks,
            vec![
                DataFrameRowChunk {
                    offset: 0,
                    len: MAX_CHUNK_ROWS,
                },
                DataFrameRowChunk {
                    offset: SECOND_OFFSET,
                    len: MAX_CHUNK_ROWS,
                },
                DataFrameRowChunk {
                    offset: THIRD_OFFSET,
                    len: FINAL_CHUNK_ROWS,
                },
            ]
        );
        Ok(())
    }

    #[test]
    fn streaming_output_row_chunks_preserve_empty_result() -> Result<(), ExecutorError> {
        const MAX_CHUNK_ROWS: usize = 100_000;

        let chunks = streaming_output_row_chunks(0, MAX_CHUNK_ROWS)?;

        assert_eq!(chunks, vec![DataFrameRowChunk { offset: 0, len: 0 }]);
        Ok(())
    }

    #[test]
    fn streaming_output_row_chunks_reject_zero_limit() {
        let error = streaming_output_row_chunks(1, 0).expect_err("zero limit must fail closed");

        assert!(
            matches!(error, ExecutorError::Configuration(message) if message.contains("positive"))
        );
    }

    #[test]
    fn replay_request_without_execution_timestamp_fails_closed_before_mutation() {
        let input = df!("value" => [1i64]).expect("input DataFrame should build");
        let mut pipeline = sql_now_pipeline();
        let mut options = ExecutionOptions::default();
        options.require_explicit_execution_timestamp = true;

        let error = execute_pipeline_with_options(&mut pipeline, Some(input), options)
            .expect_err("replay/audit request should reject missing timestamp");

        match error {
            ExecutorError::Configuration(message) => {
                assert!(message.contains("execution_timestamp"));
            }
            other => panic!("unexpected error for missing timestamp: {other:?}"),
        }
        assert!(
            pipeline.pipeline[0].output_df.is_none(),
            "missing timestamp must be rejected before node execution mutates runtime state"
        );
    }

    #[test]
    fn failure_receipt_request_without_execution_timestamp_fails_closed() {
        let input = df!("value" => [1i64]).expect("input DataFrame should build");
        let mut pipeline = sql_now_pipeline();

        let error = execute_pipeline_with_failure_receipt(
            &mut pipeline,
            Some(input),
            ExecutionOptions::default(),
        )
        .expect_err("receipt-producing path should reject missing timestamp");

        match error {
            ExecutionFailureReceiptError::ReceiptConstruction(ExecutorError::Configuration(
                message,
            )) => assert!(message.contains("execution_timestamp")),
            other => panic!("unexpected error for missing timestamp: {other:?}"),
        }
        assert!(pipeline.pipeline[0].output_df.is_none());
    }

    fn execution_time_cell(result: &ExecutionResult) -> String {
        result
            .output
            .column("execution_time")
            .expect("SQL output should contain execution_time")
            .get(0)
            .expect("timestamp cell should exist")
            .to_string()
    }

    #[test]
    fn fixed_execution_timestamp_controls_sql_now() {
        let first_timestamp = Utc
            .with_ymd_and_hms(2024, 1, 2, 3, 4, 5)
            .single()
            .expect("fixed timestamp should be valid");
        let second_timestamp = Utc
            .with_ymd_and_hms(2025, 6, 7, 8, 9, 10)
            .single()
            .expect("fixed timestamp should be valid");

        let first = run_sql_now(first_timestamp);
        let replay = run_sql_now(first_timestamp);
        let second = run_sql_now(second_timestamp);

        assert_eq!(first, replay);
        assert_ne!(first, second);
    }

    #[test]
    fn execution_receipt_is_stable_for_fixed_replay() {
        let execution_timestamp = Utc
            .with_ymd_and_hms(2024, 1, 2, 3, 4, 5)
            .single()
            .expect("fixed timestamp should be valid");

        let first = run_sql_now_receipt(execution_timestamp);
        let replay = run_sql_now_receipt(execution_timestamp);
        let serialized = serde_json::to_string(&first).expect("receipt should serialize");

        assert_eq!(first, replay);
        assert_eq!(first.schema_version, 1);
        assert_eq!(
            first.output_digest.algorithm,
            audit_receipt::AUDIT_DIGEST_ALGORITHM
        );
        assert_eq!(first.output_digest.hex.len(), BLAKE3_HEX_LEN);
        assert_eq!(first.nodes.len(), 1);
        assert!(serialized.contains("output_cache_key_u64"));
    }

    #[test]
    fn execution_receipt_records_explicit_timestamp_requirement() {
        let execution_timestamp = Utc
            .with_ymd_and_hms(2024, 1, 2, 3, 4, 5)
            .single()
            .expect("fixed timestamp should be valid");
        let mut options = ExecutionOptions::default();
        options.require_explicit_execution_timestamp = true;

        let first = run_sql_now_receipt_with_options(execution_timestamp, options.clone());
        let replay = run_sql_now_receipt_with_options(execution_timestamp, options);
        let compatibility = run_sql_now_receipt(execution_timestamp);
        let serialized = serde_json::to_string(&first).expect("receipt should serialize");

        assert_eq!(first.execution_timestamp, replay.execution_timestamp);
        assert_eq!(
            first.options.require_explicit_execution_timestamp,
            replay.options.require_explicit_execution_timestamp
        );
        assert!(first.options.require_explicit_execution_timestamp);
        assert!(!compatibility.options.require_explicit_execution_timestamp);
        assert!(serialized.contains("require_explicit_execution_timestamp"));
    }

    #[test]
    fn fixed_replay_with_sql_time_and_warm_cache_has_stable_receipt() {
        let cache_dir = tempfile::tempdir().expect("cache tempdir should be created");
        let execution_timestamp = Utc
            .with_ymd_and_hms(2024, 1, 2, 3, 4, 5)
            .single()
            .expect("fixed timestamp should be valid");

        let warmup = run_cached_sql_now(cache_dir.path(), execution_timestamp);
        let first_replay = run_cached_sql_now(cache_dir.path(), execution_timestamp);
        let second_replay = run_cached_sql_now(cache_dir.path(), execution_timestamp);

        assert_eq!(warmup.cache_hits, 0);
        assert_eq!(warmup.cache_misses, 1);
        assert_eq!(first_replay.cache_hits, 1);
        assert_eq!(second_replay.cache_hits, 1);
        assert_eq!(
            execution_time_cell(&first_replay),
            execution_time_cell(&second_replay)
        );
        assert_eq!(
            first_replay.receipt.output_digest,
            second_replay.receipt.output_digest
        );
        assert_eq!(first_replay.receipt, second_replay.receipt);
        assert_eq!(first_replay.receipt.cache_hits, 1);
        assert_eq!(first_replay.receipt.cache_misses, 0);
    }

    #[test]
    fn execution_receipt_records_caller_supplied_facts() {
        let execution_timestamp = Utc
            .with_ymd_and_hms(2024, 1, 2, 3, 4, 5)
            .single()
            .expect("fixed timestamp should be valid");
        let input = df!("value" => [1i64]).expect("input DataFrame should build");
        let facts = ExecutionFacts {
            first_input_file_size_bytes: Some(4096),
            first_input_file_size_source: FactSource::CallerSupplied,
            first_input_file_size_unavailable_reason: None,
            streaming_chunk_estimate: StreamingChunkEstimate::Known { chunks: 4 },
            streaming_progress: planner::StreamingProgressFacts::from_byte_metadata(4096, None),
            file_artifacts: Vec::new(),
        };
        let mut options = ExecutionOptions::default();
        options.execution_facts = Some(facts.clone());

        let result = execute_pipeline_with_options_and_facts_at(
            &mut sql_now_pipeline(),
            Some(input),
            options,
            facts,
            execution_timestamp,
        )
        .expect("pipeline should execute with caller-supplied facts");

        assert!(result.receipt.options.has_execution_facts);
        assert_eq!(
            result.receipt.facts.first_input_file_size_source,
            "caller_supplied"
        );
        assert_eq!(result.receipt.facts.first_input_file_size_bytes, Some(4096));
        assert_eq!(
            result
                .receipt
                .facts
                .first_input_file_size_unavailable_reason,
            None
        );
        assert_eq!(
            result.receipt.facts.streaming_chunk_estimate,
            audit_receipt::StreamingChunkEstimateReceipt::Known { chunks: 4 }
        );
        assert_eq!(
            result.receipt.facts.streaming_progress.source_byte_count,
            Some(4096)
        );
        assert_eq!(
            result.receipt.facts.streaming_progress.estimate_method,
            "byte_metadata"
        );
        assert!(result.receipt.facts.streaming_progress.approximate);
    }

    #[test]
    fn captured_file_metadata_facts_record_size_and_chunk_estimate() {
        let dir = tempfile::tempdir().expect("tempdir should be created");
        let input_path = dir.path().join("input.csv");
        std::fs::write(&input_path, b"abcdefghijklmnopqrstuvwxy")
            .expect("input file should be written");
        let mut pipeline = Pipeline::new();
        pipeline.io.input_files = vec![input_path.to_string_lossy().to_string()];
        let options = ExecutionOptions {
            streaming_config: Some(crate::streaming::StreamingConfig {
                chunk_size: 10,
                ..Default::default()
            }),
            ..Default::default()
        };

        let facts = capture_execution_facts(&pipeline, false, &options)
            .expect("metadata capture should produce explicit facts");

        assert_eq!(facts.first_input_file_size_bytes, Some(25));
        assert_eq!(
            facts.first_input_file_size_source,
            planner::FactSource::CapturedAtShell
        );
        assert_eq!(facts.first_input_file_size_unavailable_reason, None);
        assert_eq!(
            facts.streaming_chunk_estimate,
            planner::StreamingChunkEstimate::Unknown {
                reason: "input row count not supplied".to_string()
            }
        );
        assert_eq!(facts.streaming_progress.source_byte_count, Some(25));
        assert_eq!(facts.streaming_progress.chunk_row_count, Some(10));
        assert_eq!(
            facts.streaming_progress.estimate_method,
            planner::StreamingProgressEstimateMethod::ByteMetadata
        );
        assert!(facts.streaming_progress.approximate);
        assert_eq!(facts.file_artifacts.len(), 1);
        let artifact = &facts.file_artifacts[0];
        assert_eq!(artifact.direction, planner::FileArtifactDirection::Source);
        assert_eq!(artifact.format, "csv");
        assert_eq!(artifact.platform, "native");
        assert_eq!(
            artifact.artifact_identity,
            expected_file_artifact_identity(&input_path)
        );
        assert!(!artifact
            .artifact_identity
            .contains(dir.path().to_string_lossy().as_ref()));
        assert_eq!(artifact.support_decision, "supported");
        assert_eq!(
            artifact.digest_algorithm.as_deref(),
            Some(audit_receipt::AUDIT_DIGEST_ALGORITHM)
        );
        assert_eq!(
            artifact.digest_hex.as_ref().map(String::len),
            Some(BLAKE3_HEX_LEN)
        );
        assert_eq!(artifact.unavailable_reason, None);
    }

    #[test]
    fn execution_receipt_records_tabular_source_and_sink_artifacts() {
        let dir = execution_sink_temp_dir();
        let input_path = dir.path().join("input.csv");
        let (output_path, relative_output_path) = relative_execution_output(&dir, "output.csv");
        std::fs::write(&input_path, b"value\n1\n2\n").expect("input file should be written");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.input_files = vec![input_path.to_string_lossy().to_string()];
        pipeline.io.input_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        pipeline.io.output_file = Some(relative_output_path.clone());
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;

        let result =
            execute_pipeline_with_options(&mut pipeline, None, ExecutionOptions::default())
                .expect("file-backed pipeline should execute");

        assert!(output_path.exists(), "native sink should publish output");
        assert_eq!(result.receipt.facts.file_artifacts.len(), 2);
        let source = result
            .receipt
            .facts
            .file_artifacts
            .iter()
            .find(|artifact| artifact.direction == "source")
            .expect("source artifact receipt should be recorded");
        let sink = result
            .receipt
            .facts
            .file_artifacts
            .iter()
            .find(|artifact| artifact.direction == "sink")
            .expect("sink artifact receipt should be recorded");
        assert_eq!(source.format, "csv");
        assert_eq!(source.platform, "native");
        assert_eq!(source.support_decision, "supported");
        assert_eq!(
            source.artifact_identity,
            expected_file_artifact_identity(&input_path)
        );
        assert!(!source
            .artifact_identity
            .contains(dir.path().to_string_lossy().as_ref()));
        assert_eq!(
            source.digest.as_ref().map(|digest| digest.hex.len()),
            Some(BLAKE3_HEX_LEN)
        );
        assert_eq!(source.unavailable_reason, None);
        assert_eq!(sink.format, "csv");
        assert_eq!(sink.platform, "native");
        assert_eq!(sink.support_decision, "supported");
        assert_eq!(sink.artifact_identity, relative_output_path);
        assert!(!sink
            .artifact_identity
            .contains(dir.path().to_string_lossy().as_ref()));
        assert_eq!(
            sink.digest.as_ref().map(|digest| digest.hex.len()),
            Some(BLAKE3_HEX_LEN)
        );
        assert_eq!(sink.unavailable_reason, None);
    }

    #[test]
    fn source_bounded_accumulator_summarizes_preview_without_retaining_chunks() {
        const PREVIEW_ROW_LIMIT: usize = 1;
        const EXPECTED_ROW_COUNT: u64 = 3;
        const EXPECTED_CHUNK_COUNT: u64 = 2;
        let first = df!("value" => [1_i64, 2]).expect("first chunk should build");
        let second = df!("value" => [3_i64]).expect("second chunk should build");
        let mut accumulator = SourceBoundedResultAccumulator::new(SourceBoundedPreviewPolicy {
            row_limit: PREVIEW_ROW_LIMIT,
        })
        .expect("valid preview policy should initialize accumulator");

        accumulator
            .observe_chunk(&first)
            .expect("first chunk should be summarized");
        accumulator
            .observe_chunk(&second)
            .expect("second chunk should be summarized");

        assert_eq!(accumulator.row_count, EXPECTED_ROW_COUNT);
        assert_eq!(accumulator.chunk_count, EXPECTED_CHUNK_COUNT);
        assert_eq!(
            accumulator.preview_row_count,
            usize_to_u64(PREVIEW_ROW_LIMIT, "test preview row limit")
                .expect("test preview row limit should fit u64")
        );
        assert_eq!(accumulator.schema_columns, vec!["value".to_string()]);
    }

    #[test]
    fn source_bounded_preview_policy_rejects_zero_limit() {
        let error =
            SourceBoundedResultAccumulator::new(SourceBoundedPreviewPolicy { row_limit: 0 })
                .expect_err("zero preview limit should fail closed");

        assert!(matches!(error, ExecutorError::Configuration(_)));
        assert!(error.to_string().contains("preview row limit"));
    }

    #[test]
    fn source_bounded_streaming_csv_avoids_eager_whole_file_loader() {
        const SOURCE_BOUNDED_CHUNK_SIZE: u32 = 2;
        const EAGER_READ_LIMIT_BYTES: u64 = 1;
        const EXPECTED_ROW_COUNT: u64 = 4;
        const EXPECTED_CHUNK_COUNT: u64 = 2;
        let dir = execution_sink_temp_dir();
        let input_path = dir.path().join("input.csv");
        std::fs::write(&input_path, "value\na\nb\nc\nd\n").expect("seed source csv");
        let (output_path, relative_output_path) = relative_execution_output(&dir, "bounded.csv");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.input_files = vec![input_path.to_string_lossy().to_string()];
        pipeline.io.output_file = Some(relative_output_path);
        pipeline.io.input_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        pipeline.io.has_header = true;
        let options = ExecutionOptions {
            enable_streaming: true,
            streaming_config: Some(crate::streaming::StreamingConfig {
                chunk_size: SOURCE_BOUNDED_CHUNK_SIZE,
                ..crate::streaming::StreamingConfig::default()
            }),
            input_load_policy: Some(data_loading::FileLoadPolicy::new(
                vec![dir.path().to_path_buf()],
                EAGER_READ_LIMIT_BYTES,
            )),
            ..ExecutionOptions::default()
        };

        let result = execute_pipeline_with_options(&mut pipeline, None, options)
            .expect("source-bounded CSV streaming should avoid eager whole-file loading");

        assert!(
            output_path.exists(),
            "source-bounded sink should publish output"
        );
        assert_eq!(result.output.height(), 0);
        let ExecutionOutputContract::SourceBoundedFileSink(summary) = &result.output_contract
        else {
            panic!("source-bounded execution should report artifact summary");
        };
        assert_eq!(summary.row_count, EXPECTED_ROW_COUNT);
        assert_eq!(summary.chunk_count, EXPECTED_CHUNK_COUNT);
        assert_eq!(summary.preview_row_count, 1);
        assert_eq!(
            summary.omitted_full_output_reason,
            SOURCE_BOUNDED_OMITTED_FULL_OUTPUT_REASON
        );
        assert_eq!(
            result.receipt.facts.streaming_progress.row_count,
            Some(EXPECTED_ROW_COUNT)
        );
        assert_eq!(result.receipt.plan.streaming_mode, "source_bounded");
        assert_eq!(
            result.decision_report.plan.streaming_mode.mode,
            StreamingModeCode::SourceBounded
        );
        assert!(result
            .errors
            .iter()
            .any(|message| message.contains("source-bounded streaming chunks")));
    }

    #[test]
    fn source_bounded_streaming_csv_preserves_quoted_multiline_records() {
        const SOURCE_BOUNDED_SINGLE_ROW_CHUNK: u32 = 1;
        const EXPECTED_ROW_COUNT: u64 = 2;
        const EXPECTED_CHUNK_COUNT: u64 = 2;
        const MULTILINE_NOTE: &str = "line one\nline two";
        let dir = execution_sink_temp_dir();
        let input_path = dir.path().join("quoted.csv");
        std::fs::write(
            &input_path,
            format!("name,note\nalpha,\"{MULTILINE_NOTE}\"\nbeta,single\n"),
        )
        .expect("seed quoted source csv");
        let (output_path, relative_output_path) = relative_execution_output(&dir, "quoted-out.csv");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.input_files = vec![input_path.to_string_lossy().to_string()];
        pipeline.io.output_file = Some(relative_output_path);
        pipeline.io.input_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        pipeline.io.has_header = true;
        let options = ExecutionOptions {
            enable_streaming: true,
            streaming_config: Some(crate::streaming::StreamingConfig {
                chunk_size: SOURCE_BOUNDED_SINGLE_ROW_CHUNK,
                ..crate::streaming::StreamingConfig::default()
            }),
            ..ExecutionOptions::default()
        };

        let result = execute_pipeline_with_options(&mut pipeline, None, options)
            .expect("source-bounded CSV streaming should preserve quoted multiline records");

        assert!(
            output_path.exists(),
            "source-bounded sink should publish output"
        );
        assert_eq!(result.output.height(), 0);
        let ExecutionOutputContract::SourceBoundedFileSink(summary) = &result.output_contract
        else {
            panic!("source-bounded execution should report artifact summary");
        };
        assert_eq!(summary.row_count, EXPECTED_ROW_COUNT);
        assert_eq!(summary.chunk_count, EXPECTED_CHUNK_COUNT);
        assert!(summary.schema_columns.contains(&"note".to_string()));
        assert_eq!(result.receipt.plan.streaming_mode, "source_bounded");
        let output_text =
            std::fs::read_to_string(&output_path).expect("sink output should be readable");
        assert!(output_text.contains(MULTILINE_NOTE));
    }

    #[test]
    fn streaming_execution_receipt_records_published_sink_digest() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output_path) = relative_execution_output(&dir, "streaming.csv");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output_file = Some(relative_output_path.clone());
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        let options = ExecutionOptions {
            enable_streaming: true,
            streaming_config: Some(crate::streaming::StreamingConfig::default()),
            ..ExecutionOptions::default()
        };
        let input = df!("value" => [1_i64, 2, 3]).expect("input DataFrame should build");

        let result = execute_pipeline_with_options(&mut pipeline, Some(input), options)
            .expect("streaming sink should publish output");

        assert!(output_path.exists(), "streaming sink should publish output");
        assert_eq!(
            result.receipt.plan.streaming_mode,
            "chunked_output_compatibility"
        );
        assert_eq!(
            result.decision_report.plan.streaming_mode.mode,
            StreamingModeCode::ChunkedOutputCompatibility
        );
        let sink = result
            .receipt
            .facts
            .file_artifacts
            .iter()
            .find(|artifact| artifact.direction == "sink")
            .expect("published streaming sink artifact should be recorded");
        assert_eq!(sink.artifact_identity, relative_output_path);
        assert_eq!(sink.format, "csv");
        assert_eq!(
            sink.digest.as_ref().map(|digest| digest.hex.len()),
            Some(BLAKE3_HEX_LEN)
        );
        assert_eq!(sink.unavailable_reason, None);
    }

    // r[verify pipeline-execution.bounded-phase-route-values.scenario.compatibility]
    #[test]
    fn sink_failure_receipt_does_not_claim_published_artifact() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output_path) = relative_execution_output(&dir, "existing.csv");
        std::fs::write(&output_path, "previous\n").expect("seed existing output");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output_file = Some(relative_output_path);
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        let options = ExecutionOptions {
            execution_timestamp: Some(fixed_replay_timestamp()),
            ..ExecutionOptions::default()
        };
        let input = df!("value" => [1_i64]).expect("input DataFrame should build");

        let error = execute_pipeline_with_failure_receipt(&mut pipeline, Some(input), options)
            .expect_err("existing native sink output should return a failure receipt");

        let failure = match error {
            ExecutionFailureReceiptError::Failure(failure) => failure,
            other => panic!("expected failure receipt, got {other:?}"),
        };
        assert_eq!(failure.receipt.failed_phase, "sink_policy");
        let sink = failure
            .receipt
            .facts
            .file_artifacts
            .iter()
            .find(|artifact| artifact.direction == "sink")
            .expect("failed sink artifact should be recorded");
        assert_eq!(sink.digest, None);
        assert_eq!(
            sink.unavailable_reason.as_deref(),
            Some(PRE_WRITE_SINK_ARTIFACT_REASON)
        );
        let preserved = std::fs::read_to_string(&output_path).expect("existing output remains");
        assert_eq!(preserved, "previous\n");
    }

    #[test]
    fn streaming_sink_policy_failure_returns_receipt_without_publishing_artifact() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output_path) = relative_execution_output(&dir, "existing.csv");
        std::fs::write(&output_path, "previous\n").expect("seed existing streaming output");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output_file = Some(relative_output_path);
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        let options = ExecutionOptions {
            enable_streaming: true,
            streaming_config: Some(crate::streaming::StreamingConfig::default()),
            execution_timestamp: Some(fixed_replay_timestamp()),
            ..ExecutionOptions::default()
        };
        let input = df!("value" => [1_i64]).expect("input DataFrame should build");

        let error = execute_pipeline_with_failure_receipt(&mut pipeline, Some(input), options)
            .expect_err("existing streaming sink output should return a failure receipt");

        let failure = match error {
            ExecutionFailureReceiptError::Failure(failure) => failure,
            other => panic!("expected streaming failure receipt, got {other:?}"),
        };
        assert_eq!(failure.receipt.failed_phase, "sink_policy");
        let sink = failure
            .receipt
            .facts
            .file_artifacts
            .iter()
            .find(|artifact| artifact.direction == "sink")
            .expect("failed streaming sink artifact should be recorded");
        assert_eq!(sink.digest, None);
        assert!(sink
            .unavailable_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("before sink write")));
        let preserved = std::fs::read_to_string(&output_path).expect("existing output remains");
        assert_eq!(preserved, "previous\n");
    }

    #[test]
    fn unavailable_file_metadata_is_recorded_as_unknown_fact() {
        let mut pipeline = Pipeline::new();
        pipeline.io.input_files = vec!["/does/not/exist.csv".to_string()];
        let options = ExecutionOptions {
            streaming_config: Some(crate::streaming::StreamingConfig::default()),
            ..Default::default()
        };

        let facts = capture_execution_facts(&pipeline, false, &options)
            .expect("metadata failures should be explicit facts");

        assert_eq!(facts.first_input_file_size_bytes, None);
        assert_eq!(
            facts.first_input_file_size_source,
            planner::FactSource::CapturedAtShell
        );
        assert!(facts
            .first_input_file_size_unavailable_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("failed to read metadata")));
        assert!(matches!(
            facts.streaming_chunk_estimate,
            planner::StreamingChunkEstimate::Unknown { .. }
        ));
        assert_eq!(
            facts.streaming_progress.estimate_method,
            planner::StreamingProgressEstimateMethod::Unknown
        );
        assert!(facts
            .streaming_progress
            .unknown_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("failed to read metadata")));
    }

    #[test]
    fn execution_receipt_records_unavailable_metadata_reason() {
        let execution_timestamp = fixed_replay_timestamp();
        let input = df!("value" => [1i64]).expect("input DataFrame should build");
        let facts = ExecutionFacts {
            first_input_file_size_bytes: None,
            first_input_file_size_source: FactSource::CallerSupplied,
            first_input_file_size_unavailable_reason: Some("stat unavailable".to_string()),
            streaming_chunk_estimate: StreamingChunkEstimate::Unknown {
                reason: "stat unavailable".to_string(),
            },
            streaming_progress: planner::StreamingProgressFacts::unknown("stat unavailable"),
            file_artifacts: Vec::new(),
        };
        let mut options = ExecutionOptions::default();
        options.execution_facts = Some(facts.clone());

        let result = execute_pipeline_with_options_and_facts_at(
            &mut sql_now_pipeline(),
            Some(input),
            options,
            facts,
            execution_timestamp,
        )
        .expect("pipeline should execute with unavailable facts");

        assert_eq!(result.receipt.facts.first_input_file_size_bytes, None);
        assert_eq!(
            result
                .receipt
                .facts
                .first_input_file_size_unavailable_reason,
            Some("stat unavailable".to_string())
        );
        assert_eq!(
            result.receipt.facts.streaming_progress.estimate_method,
            "unknown"
        );
        assert_eq!(
            result.receipt.facts.streaming_progress.unknown_reason,
            Some("stat unavailable".to_string())
        );
    }

    #[test]
    fn preflight_builds_plan_report_without_mutating_node_state_or_cache() {
        const PREFLIGHT_FACT_SIZE_BYTES: u64 = 4096;
        const PREFLIGHT_CHUNK_COUNT: usize = 1;

        struct RejectCacheUse;

        impl crate::cache::port::CachePort for RejectCacheUse {
            fn lookup(
                &mut self,
                _request: &crate::cache::port::CacheLookupRequest,
            ) -> Result<crate::cache::port::CacheLookupOutcome, crate::cache::port::CachePortError>
            {
                panic!("preflight must not perform cache lookup")
            }

            fn write(
                &mut self,
                _request: crate::cache::port::CacheWriteRequest,
            ) -> Result<crate::cache::port::CacheWriteOutcome, crate::cache::port::CachePortError>
            {
                panic!("preflight must not perform cache writes")
            }

            fn stats(
                &self,
                _now_secs: u64,
            ) -> Result<
                Option<crate::cache::port::CachePortStats>,
                crate::cache::port::CachePortError,
            > {
                panic!("preflight must not read cache statistics")
            }

            fn clear(&mut self) -> Result<(), crate::cache::port::CachePortError> {
                panic!("preflight must not clear cache storage")
            }
        }

        let mut pipeline = sql_now_pipeline();
        let facts = ExecutionFacts {
            first_input_file_size_bytes: Some(PREFLIGHT_FACT_SIZE_BYTES),
            first_input_file_size_source: FactSource::CallerSupplied,
            first_input_file_size_unavailable_reason: None,
            streaming_chunk_estimate: StreamingChunkEstimate::Known {
                chunks: PREFLIGHT_CHUNK_COUNT,
            },
            streaming_progress: planner::StreamingProgressFacts::from_byte_metadata(
                PREFLIGHT_FACT_SIZE_BYTES,
                None,
            ),
            file_artifacts: Vec::new(),
        };
        let options = ExecutionOptions {
            enable_cache: true,
            cache: crate::cache::provider::CacheCapability::enabled(RejectCacheUse),
            fully_lazy_execution: false,
            execution_facts: Some(facts.clone()),
            ..ExecutionOptions::default()
        };

        let result = preflight_pipeline_with_options_and_facts(&mut pipeline, options, facts)
            .expect("preflight should plan without execution");

        assert_eq!(result.decision_report.mode, DecisionReportMode::Preflight);
        assert_eq!(result.decision_report.nodes.len(), 1);
        assert_eq!(
            result.decision_report.nodes[0].action,
            NodeActionCode::WouldRun
        );
        assert!(pipeline.pipeline[0].output_df.is_none());
        assert_eq!(
            pipeline.pipeline[0].execution_state,
            NodeExecutionState::Idle
        );
    }

    #[test]
    fn preflight_denied_output_policy_fails_before_runtime_mutation() {
        const DENIED_OUTPUT_PATH: &str = "/private/output.csv";

        let mut pipeline = sql_now_pipeline();
        pipeline.io.input_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        pipeline.io.output_file = Some(DENIED_OUTPUT_PATH.to_string());
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        let options = ExecutionOptions {
            enable_streaming: true,
            streaming_config: Some(crate::streaming::StreamingConfig::default()),
            ..ExecutionOptions::default()
        };

        let error = preflight_pipeline_with_options(&mut pipeline, true, options)
            .expect_err("absolute streaming output path should fail closed");

        assert!(matches!(error, ExecutorError::OutputPathRejected { .. }));
        assert!(pipeline.pipeline[0].output_df.is_none());
        assert_eq!(
            pipeline.pipeline[0].execution_state,
            NodeExecutionState::Idle
        );
    }

    fn expected_file_artifact_identity(path: &Path) -> String {
        format!(
            "blake3:{}",
            blake3::hash(path.to_string_lossy().as_bytes()).to_hex()
        )
    }

    #[test]
    fn relative_file_artifact_identity_remains_policy_relative() {
        assert_eq!(
            receipt_safe_file_artifact_identity("out/result.csv"),
            "out/result.csv"
        );
    }

    #[test]
    fn absolute_file_artifact_identity_is_hash_only() {
        let identity = receipt_safe_file_artifact_identity("/tmp/secret/result.csv");

        assert!(identity.starts_with("blake3:"));
        assert!(!identity.contains("/tmp/secret"));
        assert_eq!(identity.len(), "blake3:".len() + BLAKE3_HEX_LEN);
    }

    fn passthrough_pipeline() -> Pipeline {
        let mut pipeline = Pipeline::new();
        pipeline.pipeline = vec![Node::new("passthrough", "Passthrough")];
        pipeline
    }

    fn one_row_execution_sink_limits() -> ExecutionSinkLimits {
        const ONE_ROW_LIMIT: usize = 1;
        ExecutionSinkLimits {
            max_rows: ONE_ROW_LIMIT,
            ..ExecutionSinkLimits::default()
        }
    }

    #[test]
    fn execution_sink_limits_honor_requested_overrides() {
        let options = ExecutionOptions {
            max_output_rows: Some(7),
            max_output_estimated_bytes: Some(9),
            ..ExecutionOptions::default()
        };
        let limits = execution_sink_limits(&options);
        assert_eq!(limits.max_rows, 7);
        assert_eq!(limits.max_estimated_bytes, 9);
    }

    #[test]
    fn execution_sink_limits_keep_strict_default_without_override() {
        let options = ExecutionOptions::default();
        let limits = execution_sink_limits(&options);
        assert_eq!(limits.max_rows, DEFAULT_EXECUTION_SINK_MAX_ROWS);
        assert_eq!(
            limits.max_estimated_bytes,
            DEFAULT_EXECUTION_SINK_MAX_ESTIMATED_BYTES
        );
    }

    fn execution_sink_temp_dir() -> tempfile::TempDir {
        let scratch_root = Path::new("target/tmp");
        std::fs::create_dir_all(scratch_root).expect("create execution sink scratch directory");
        tempfile::Builder::new()
            .tempdir_in(scratch_root)
            .expect("create execution sink tempdir")
    }

    fn relative_execution_output(dir: &tempfile::TempDir, file_name: &str) -> (PathBuf, String) {
        let absolute_path = dir.path().join(file_name);
        let current_dir = std::env::current_dir().expect("current directory should resolve");
        let relative_path = absolute_path
            .strip_prefix(&current_dir)
            .expect("execution sink temp path should be under repo root")
            .to_string_lossy()
            .to_string();
        (absolute_path, relative_path)
    }

    #[test]
    fn execution_sink_policy_accepts_memory_sink() {
        let pipeline = passthrough_pipeline();

        let plan = planner::memory_sink_plan();
        validate_execution_sink_policy(ExecutionSinkPolicyRequest {
            pipeline: &pipeline,
            plan: &plan,
            limits: ExecutionSinkLimits::default(),
        })
        .expect("memory sink policy should accept bounded in-memory output request");
    }

    #[test]
    fn memory_sink_publication_has_no_external_file_effect() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output_path) = relative_execution_output(&dir, "memory.csv");
        let execution_timestamp = fixed_replay_timestamp();
        let result = execute_pipeline_with_options_and_facts_at(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            ExecutionOptions::default(),
            ExecutionFacts::default(),
            execution_timestamp,
        )
        .expect("memory execution should produce a publishable result");
        let mut configured_pipeline = passthrough_pipeline();
        configured_pipeline.io.output_file = Some(relative_output_path);
        configured_pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;

        publish_execution_sink_output(
            &configured_pipeline,
            &result,
            planner::SinkPolicy::Memory,
            false,
        )
        .expect("memory publication should be a no-op");

        assert!(
            !output_path.exists(),
            "memory sink must not create a configured file target"
        );
    }

    #[test]
    fn bounded_memory_sink_execution_passes_policy() {
        let execution_timestamp = fixed_replay_timestamp();
        let result = execute_pipeline_with_options_and_facts_at(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            ExecutionOptions::default(),
            ExecutionFacts::default(),
            execution_timestamp,
        )
        .expect("bounded memory sink execution should pass");

        assert_eq!(result.output.height(), replay_input().height());
        assert_eq!(result.output.width(), replay_input().width());
    }

    #[test]
    fn default_memory_sink_limit_accepts_stress_rail_output_shape() {
        const STRESS_RAIL_ROW_COUNT: usize = 500_000;
        const STRESS_RAIL_COLUMN_COUNT: usize = 7;
        const STRESS_RAIL_ESTIMATED_BYTES: usize = STRESS_RAIL_ROW_COUNT
            .saturating_mul(STRESS_RAIL_COLUMN_COUNT)
            .saturating_mul(DEFAULT_EXECUTION_SINK_BYTES_PER_CELL);

        let estimated_bytes =
            estimate_execution_sink_byte_count(STRESS_RAIL_ROW_COUNT, STRESS_RAIL_COLUMN_COUNT);

        assert_eq!(estimated_bytes, STRESS_RAIL_ESTIMATED_BYTES);
        assert!(estimated_bytes <= DEFAULT_EXECUTION_SINK_MAX_ESTIMATED_BYTES);
    }

    #[test]
    fn memory_sink_result_rejects_oversize_output() {
        let shared_output: SharedDataFrame = replay_input().into();
        let error = validate_execution_sink_result(ExecutionSinkResultRequest {
            sink: planner::SinkPolicy::Memory,
            output: &shared_output,
            limits: one_row_execution_sink_limits(),
        })
        .expect_err("oversize memory sink output should fail closed");
        let message = error.to_string();

        assert!(
            message
                .to_ascii_lowercase()
                .contains("memory budget exceeded"),
            "expected memory budget error, got: {message}"
        );
    }

    #[test]
    fn default_memory_sink_limit_rejects_output_above_default_byte_limit() {
        const ONE_BYTE_OVER_LIMIT: usize = 1;
        let shape = ExecutionSinkShape {
            row_count: 1,
            column_count: 1,
            schema_field_count: 1,
            estimated_byte_count: DEFAULT_EXECUTION_SINK_MAX_ESTIMATED_BYTES
                .saturating_add(ONE_BYTE_OVER_LIMIT),
            has_empty_column_name: false,
        };

        let error = validate_execution_sink_shape(shape, ExecutionSinkLimits::default())
            .expect_err("output over default byte limit should fail closed");

        assert_eq!(
            error,
            ExecutorError::MemoryBudgetExceeded {
                requested_bytes: saturating_usize_to_u64(shape.estimated_byte_count),
                limit_bytes: saturating_usize_to_u64(DEFAULT_EXECUTION_SINK_MAX_ESTIMATED_BYTES),
            }
        );
    }

    #[test]
    fn native_file_sink_policy_requires_explicit_overwrite_for_existing_output() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output_path) =
            relative_execution_output(&dir, "native-existing.csv");
        std::fs::write(&output_path, "existing\n").expect("seed existing output");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output_file = Some(relative_output_path);
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;

        let denied = validate_native_file_sink_policy(&pipeline, false)
            .expect_err("existing native output must deny by default");
        assert!(denied.to_string().contains("explicit overwrite policy"));
        validate_native_file_sink_policy(&pipeline, true)
            .expect("explicit native overwrite authority must pass preflight");
        assert_eq!(
            std::fs::read_to_string(output_path).expect("existing output remains readable"),
            "existing\n"
        );
    }

    #[test]
    fn streaming_file_sink_policy_rejects_unsupported_format_before_output() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output_path) =
            relative_execution_output(&dir, "unsupported.xlsx");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output_file = Some(relative_output_path);
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Excel;

        let plan =
            planner::build_execution_sink_plan(&pipeline, planner::SinkPolicy::StreamingFile)
                .expect("streaming sink plan should build");
        let error = validate_execution_sink_policy(ExecutionSinkPolicyRequest {
            pipeline: &pipeline,
            plan: &plan,
            limits: ExecutionSinkLimits::default(),
        })
        .expect_err("unsupported streaming sink format should fail before output effects");
        let message = error.to_string();

        assert!(
            message.contains("UnsupportedFormat"),
            "expected shared streaming Excel rejection, got: {message}"
        );
        assert!(
            !output_path.exists(),
            "unsupported streaming sink format must not create output artifact"
        );
    }

    #[test]
    fn streaming_file_sink_policy_preserves_existing_output_without_overwrite() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output_path) = relative_execution_output(&dir, "existing.csv");
        std::fs::write(&output_path, "existing\n").expect("seed existing output");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output_file = Some(relative_output_path);
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;

        let plan =
            planner::build_execution_sink_plan(&pipeline, planner::SinkPolicy::StreamingFile)
                .expect("streaming sink plan should build");
        let error = validate_execution_sink_policy(ExecutionSinkPolicyRequest {
            pipeline: &pipeline,
            plan: &plan,
            limits: ExecutionSinkLimits::default(),
        })
        .expect_err("existing streaming sink output should require overwrite policy");
        let message = error.to_string();

        assert!(
            message.contains("existing output requires explicit overwrite policy"),
            "expected overwrite policy error, got: {message}"
        );
        let contents = std::fs::read_to_string(&output_path).expect("existing output remains");
        assert_eq!(contents, "existing\n");
    }

    fn fixed_replay_timestamp() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5)
            .single()
            .expect("fixed timestamp should be valid")
    }

    fn replay_input() -> DataFrame {
        df!("value" => [1i64, 2, 3]).expect("input DataFrame should build")
    }

    #[test]
    fn fixed_input_replay_matches_plan_receipt_output_and_node_decisions() {
        let execution_timestamp = fixed_replay_timestamp();
        let facts = ExecutionFacts::default();
        let options = ExecutionOptions::default();
        let first = execute_pipeline_with_options_and_facts_at(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            options.clone(),
            facts.clone(),
            execution_timestamp,
        )
        .expect("first replay run should execute");
        let replay = execute_pipeline_with_options_and_facts_at(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            options,
            facts,
            execution_timestamp,
        )
        .expect("second replay run should execute");

        assert_eq!(first.receipt.plan, replay.receipt.plan);
        assert_eq!(first.receipt.output_digest, replay.receipt.output_digest);
        assert_eq!(first.receipt.nodes, replay.receipt.nodes);
        assert_eq!(first.receipt.cache_hits, replay.receipt.cache_hits);
        assert_eq!(first.receipt.cache_misses, replay.receipt.cache_misses);
        assert_eq!(first.receipt, replay.receipt);
        assert_eq!(first.output.height(), replay.output.height());
        assert_eq!(first.output.width(), replay.output.width());
    }

    fn cache_options_with_ttl(
        cache_dir: &std::path::Path,
        expiration_seconds: u64,
    ) -> ExecutionOptions {
        let cache_config = CacheConfig {
            cache_dir: cache_dir.to_path_buf(),
            max_size_mb: 16,
            expiration_seconds,
            compress: false,
        };
        let adapter = crate::cache::NativeCacheAdapter::new(cache_config)
            .expect("native TTL cache should initialize");
        let mut options = ExecutionOptions::default();
        options.enable_cache = true;
        options.cache = crate::cache::provider::CacheCapability::enabled(adapter);
        options
    }

    fn poison_first_cache_entry_input_digest(cache_dir: &std::path::Path, digest_hex: &str) {
        let metadata_path = cache_dir.join("cache_metadata.json");
        let metadata_text = std::fs::read_to_string(&metadata_path)
            .expect("cache metadata should exist after warmup run");
        let mut metadata: serde_json::Value =
            serde_json::from_str(&metadata_text).expect("cache metadata should be valid json");
        let entry = metadata
            .as_object_mut()
            .and_then(|entries| entries.values_mut().next())
            .expect("cache metadata should contain an entry");
        entry["provenance"]["input_fingerprint"]["digest_hex"] =
            serde_json::Value::String(digest_hex.to_string());
        let metadata_bytes =
            serde_json::to_vec_pretty(&metadata).expect("mutated cache metadata should serialize");
        std::fs::write(metadata_path, metadata_bytes).expect("cache metadata should be rewritten");
    }

    #[test]
    fn cache_replay_records_first_miss_and_second_hit() {
        let cache_dir = tempfile::tempdir().expect("cache tempdir should be created");
        let options = cache_options_with_ttl(cache_dir.path(), 86_400);
        let facts = ExecutionFacts::default();
        let execution_timestamp = fixed_replay_timestamp();

        let first = execute_pipeline_with_options_and_facts_at(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            options.clone(),
            facts.clone(),
            execution_timestamp,
        )
        .expect("first cache run should execute");
        let second = execute_pipeline_with_options_and_facts_at(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            options,
            facts,
            execution_timestamp,
        )
        .expect("second cache run should execute");

        assert_eq!(first.receipt.cache_hits, 0);
        assert!(first.receipt.cache_misses >= 1);
        assert!(first.decision_report.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "cache_replay_rejected" && diagnostic.message == "miss_or_expired"
        }));
        assert!(second.receipt.cache_hits >= 1);
        assert_eq!(second.receipt.cache_misses, 0);
        assert_eq!(first.receipt.output_digest, second.receipt.output_digest);
        assert_eq!(second.receipt.nodes[0].execution_state, "cached");
        assert_eq!(
            first.receipt.nodes[0].output_digest,
            second.receipt.nodes[0].output_digest
        );
    }

    #[test]
    fn proof_mode_cache_replay_records_explicit_facts_for_miss_and_hit() {
        let cache_dir = tempfile::tempdir().expect("cache tempdir should be created");
        let options = cache_options_with_ttl(cache_dir.path(), 86_400);
        let facts = ExecutionFacts::default();
        let execution_timestamp = fixed_replay_timestamp();
        let first_request =
            DeterministicExecutionRequest::new(execution_timestamp, facts.clone(), options.clone())
                .expect("first proof cache request should validate");
        let second_request =
            DeterministicExecutionRequest::new(execution_timestamp, facts, options)
                .expect("second proof cache request should validate");

        let first = execute_pipeline_with_deterministic_request(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            first_request,
        )
        .expect("first proof cache run should execute");
        let second = execute_pipeline_with_deterministic_request(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            second_request,
        )
        .expect("second proof cache run should execute");

        assert!(first.receipt.options.proof_mode);
        assert!(second.receipt.options.proof_mode);
        assert_eq!(
            first.receipt.options.proof_mode_identity,
            "deterministic_execution_request_v1"
        );
        assert_eq!(
            first.receipt.execution_timestamp,
            execution_timestamp.to_rfc3339()
        );
        assert_eq!(
            second.receipt.execution_timestamp,
            execution_timestamp.to_rfc3339()
        );
        assert_eq!(first.receipt.cache_hits, 0);
        assert!(first.receipt.cache_misses >= 1);
        assert!(second.receipt.cache_hits >= 1);
        assert_eq!(second.receipt.cache_misses, 0);
        assert_eq!(second.receipt.nodes[0].execution_state, "cached");
        assert_eq!(first.receipt.output_digest, second.receipt.output_digest);
    }

    #[test]
    fn proof_mode_streaming_progress_facts_replay_in_receipts() {
        const PROGRESS_CHUNKS: usize = 1;
        const PROGRESS_ROW_COUNT: u64 = 3;
        const PROGRESS_CHUNK_ROWS: u32 = 3;
        let mut facts = ExecutionFacts::default();
        facts.streaming_chunk_estimate = StreamingChunkEstimate::Known {
            chunks: PROGRESS_CHUNKS,
        };
        facts.streaming_progress = planner::StreamingProgressFacts::from_row_count(
            PROGRESS_ROW_COUNT,
            Some(PROGRESS_CHUNK_ROWS),
        )
        .expect("valid row-count progress facts should build");
        let execution_timestamp = fixed_replay_timestamp();
        let first_request = DeterministicExecutionRequest::new(
            execution_timestamp,
            facts.clone(),
            ExecutionOptions::default(),
        )
        .expect("first streaming progress proof request should validate");
        let second_request = DeterministicExecutionRequest::new(
            execution_timestamp,
            facts,
            ExecutionOptions::default(),
        )
        .expect("second streaming progress proof request should validate");

        let first = execute_pipeline_with_deterministic_request(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            first_request,
        )
        .expect("first streaming progress proof run should execute");
        let second = execute_pipeline_with_deterministic_request(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            second_request,
        )
        .expect("second streaming progress proof run should execute");

        assert_eq!(
            first.receipt.facts.streaming_progress,
            second.receipt.facts.streaming_progress
        );
        assert_eq!(
            first.receipt.facts.streaming_progress.row_count,
            Some(PROGRESS_ROW_COUNT)
        );
        assert_eq!(
            first.receipt.facts.streaming_progress.estimate_method,
            "row_count"
        );
        assert!(!first.receipt.facts.streaming_progress.approximate);
    }

    #[test]
    fn stale_cache_provenance_digest_rejects_replay_and_names_field() {
        const STALE_DIGEST_HEX: &str =
            "0000000000000000000000000000000000000000000000000000000000000000";
        const PROVENANCE_CACHE_TTL_SECONDS: u64 = 86_400;
        let cache_dir = tempfile::tempdir().expect("cache tempdir should be created");
        let warmup_options = cache_options_with_ttl(cache_dir.path(), PROVENANCE_CACHE_TTL_SECONDS);
        let facts = ExecutionFacts::default();
        let execution_timestamp = fixed_replay_timestamp();
        let warmup_request =
            DeterministicExecutionRequest::new(execution_timestamp, facts.clone(), warmup_options)
                .expect("warmup proof cache request should validate");
        execute_pipeline_with_deterministic_request(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            warmup_request,
        )
        .expect("warmup proof cache run should execute");
        poison_first_cache_entry_input_digest(cache_dir.path(), STALE_DIGEST_HEX);
        let replay_options = cache_options_with_ttl(cache_dir.path(), PROVENANCE_CACHE_TTL_SECONDS);
        let replay_request =
            DeterministicExecutionRequest::new(execution_timestamp, facts, replay_options)
                .expect("replay proof cache request should validate");

        let replay = execute_pipeline_with_deterministic_request(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            replay_request,
        )
        .expect("stale provenance should recompute instead of failing execution");

        assert_ne!(replay.receipt.nodes[0].execution_state, "cached");
        assert!(replay.decision_report.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "cache_replay_rejected"
                && diagnostic.field == "cache.passthrough.input_fingerprint.digest_hex"
                && diagnostic.message == "provenance_mismatch"
        }));
    }

    #[test]
    fn cache_ttl_boundary_uses_execution_timestamp_for_hit_and_expiry() {
        const CACHE_TTL_SECONDS: u64 = 5;
        let cache_dir = tempfile::tempdir().expect("cache tempdir should be created");
        let options = cache_options_with_ttl(cache_dir.path(), CACHE_TTL_SECONDS);
        let facts = ExecutionFacts::default();
        let initial_timestamp = fixed_replay_timestamp();
        let boundary_timestamp =
            initial_timestamp + chrono::Duration::seconds(CACHE_TTL_SECONDS as i64);
        let expired_timestamp = boundary_timestamp + chrono::Duration::seconds(1);

        let warmup = execute_pipeline_with_options_and_facts_at(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            options.clone(),
            facts.clone(),
            initial_timestamp,
        )
        .expect("warmup cache run should execute");
        let boundary_replay = execute_pipeline_with_options_and_facts_at(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            options.clone(),
            facts.clone(),
            boundary_timestamp,
        )
        .expect("ttl-boundary cache replay should execute");
        let expired_replay = execute_pipeline_with_options_and_facts_at(
            &mut passthrough_pipeline(),
            Some(replay_input()),
            options,
            facts,
            expired_timestamp,
        )
        .expect("expired cache replay should recompute");

        assert_eq!(warmup.receipt.cache_hits, 0);
        assert!(warmup.receipt.cache_misses >= 1);
        assert!(boundary_replay.receipt.cache_hits >= 1);
        assert_eq!(boundary_replay.receipt.cache_misses, 0);
        assert_eq!(boundary_replay.receipt.nodes[0].execution_state, "cached");
        assert_eq!(expired_replay.receipt.cache_hits, 0);
        assert!(expired_replay.receipt.cache_misses >= 1);
        assert!(expired_replay
            .decision_report
            .diagnostics
            .iter()
            .any(|diagnostic| {
                diagnostic.code == "cache_replay_rejected"
                    && diagnostic.message == "miss_or_expired"
            }));
        assert_ne!(expired_replay.receipt.nodes[0].execution_state, "cached");
        assert_eq!(
            warmup.receipt.output_digest,
            boundary_replay.receipt.output_digest
        );
        assert_eq!(
            warmup.receipt.output_digest,
            expired_replay.receipt.output_digest
        );
    }

    #[test]
    fn validation_failure_receipt_preserves_no_mutation_state() {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new("bad", "Invalid dependency");
        node.input_source = crate::InputSource::Node("missing".to_string());
        node.apply_runtime_cache_state(NodeRuntimeCacheState::dirty(None, None))
            .expect("test node should accept dirty runtime cache state");
        pipeline.pipeline = vec![node];
        let before_runtime_cache_state = pipeline.pipeline[0].runtime_cache_state();

        let failure = execute_pipeline_with_failure_receipt_at(
            &mut pipeline,
            Some(replay_input()),
            ExecutionOptions::default(),
            ExecutionFacts::default(),
            fixed_replay_timestamp(),
        )
        .expect_err("invalid dependency should fail with receipt");

        let ExecutionFailureReceiptError::Failure(failure) = failure else {
            panic!("validation failure should return a replayable receipt");
        };
        assert_eq!(failure.receipt.failed_phase, "validation");
        assert!(failure.error.contains("Validation failed"));
        assert_eq!(failure.receipt.cache_hits, 0);
        assert_eq!(failure.receipt.cache_misses, 0);
        assert_eq!(failure.receipt.nodes.len(), 1);
        assert_eq!(failure.receipt.nodes[0].node_id, "bad");
        assert!(failure.receipt.nodes[0].output_digest.is_none());
        assert_eq!(
            pipeline.pipeline[0].runtime_cache_state(),
            before_runtime_cache_state
        );
        assert!(pipeline.pipeline[0].output_df.is_none());
    }
}
