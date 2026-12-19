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
use polars::prelude::{DataFrame, SchemaRef};
use polars_io::SerReader;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
#[cfg(test)]
use seaglass_pipeline_runtime_state::NodeRuntimeCacheState;
use seaglass_types::pipeline::{Node, Pipeline};
#[cfg(test)]
use seaglass_types::pipeline::{NodeExecutionState, Transformation};
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;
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
pub mod frame_digest;
#[path = "input/resolver.rs"]
pub mod input_resolver;
pub mod lazy_utils;
pub mod materialization;
pub mod memory_budget;
mod ndjson_source;
pub mod node_execution;
pub mod node_processor;
pub mod options;
pub mod orchestrator;
pub mod output_path_policy;
mod parquet_source;
pub mod pipeline_format;
pub mod planner;
pub mod provider_receipts {
    pub use crate::host::eighth::{
        collect_provider_provenance_edges, project_provider_sink_receipt,
        project_provider_sink_receipts, project_provider_source_receipt,
        project_provider_source_receipts, project_provider_transform_receipt,
        project_provider_transform_receipts,
    };
    pub use crate::host::ninth::{
        ProviderDiagnosticReceipt, ProviderProvenanceEdgeReceipt, ProviderSinkReceipt,
        ProviderSourceReceipt, ProviderTransformReceipt,
    };
}
#[cfg(test)]
pub(crate) mod replay_properties;
pub mod runtime_state;
pub mod scheduler;
pub mod transformation_executor;
pub mod transformations;
pub mod validation;

// Re-export commonly used types and functions
pub use audit_receipt::{
    AuditDigest, ExecutionFailure, ExecutionFailureReceipt, ExecutionReceipt,
    ProviderDiagnosticReceipt, ProviderProvenanceEdgeReceipt, ProviderSinkReceipt,
    ProviderSourceReceipt, ProviderTransformReceipt,
};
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
        Node::new(
            (TEST_NODE_ID).try_into().expect("valid fixture ID"),
            TEST_NODE_NAME,
        )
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
const PRE_WRITE_SINK_ARTIFACT_REASON: &str =
    "sink artifact digest is unavailable before sink write";
const FAILED_SINK_ARTIFACT_REASON: &str =
    "sink artifact digest is unavailable because output publication failed";
const SOURCE_BOUNDED_CHUNK_EXECUTION_REASON: &str =
    "source-bounded streaming chunks execute through memory sink semantics";
const SOURCE_BOUNDED_OMITTED_FULL_OUTPUT_REASON: &str = "source-bounded file-sink execution writes the durable artifact and omits full in-memory output";
const SOURCE_BOUNDED_STREAMED_OUTPUT_DIGEST_REASON: &str = "output_digest covers the ordered per-chunk dataframe digests (seaglass.streamed-output.v1), not a whole-table digest";
const FULL_TABLE_OUTPUT_REASON: &str = "execution result contains complete in-memory output table";
const DEFAULT_SOURCE_BOUNDED_PREVIEW_ROW_LIMIT: usize = 1;
/// Per-chunk issue details a source-bounded run keeps per node and kind. It bounds
/// retention independent of chunk count, so it stays below `max_errors_count`'s default
/// 100 on purpose; cumulative totals and omitted counts stay exact.
const SOURCE_BOUNDED_VALIDATION_SAMPLE_LIMIT: usize = 64;

/// Imperative shell: helper to create output directory if needed
/// Public preflight for a declared JSON input (first content is an array/object).
pub fn validate_json_input_file(path: &std::path::Path) -> Result<(), String> {
    data_loading::validate_json_input_file(path)
}

/// Public preflight for a declared XML input (first content is a tag).
pub fn validate_xml_input_file(path: &std::path::Path) -> Result<(), String> {
    data_loading::validate_xml_input_file(path)
}

/// Public preflight for a declared Excel input (extension and container marker).
pub fn validate_excel_input_file(path: &std::path::Path) -> Result<(), String> {
    data_loading::validate_excel_input_file(path)
}

/// Parse the configured CSV delimiter with the reader's shared rules.
pub fn pipeline_csv_delimiter(configured: &str) -> Result<u8, String> {
    data_loading::pipeline_csv_delimiter(configured).map_err(|error| error.to_string())
}

/// Public preflight for a declared CSV header (rejects empty column names).
pub fn validate_csv_input_header(path: &std::path::Path, delimiter: u8) -> Result<(), String> {
    data_loading::validate_csv_input_header(path, delimiter)
}

/// Public preflight for a declared Parquet input (header/footer markers only).
pub fn parquet_input_column_names(path: &std::path::Path) -> Option<Vec<String>> {
    parquet_source::parquet_input_column_names(path)
}

/// The column types of a Parquet input, from its footer.
pub fn parquet_input_schema(path: &std::path::Path) -> Option<polars::prelude::Schema> {
    parquet_source::parquet_input_schema(path)
}

pub fn validate_parquet_input_file(path: &std::path::Path) -> Result<(), String> {
    parquet_source::validate_parquet_input_file(path)
}

pub fn ensure_output_directory(file_path: &RelativeOutputPath) -> Result<(), ExecutorError> {
    let path = file_path.as_path();
    debug_assert!(!path.as_os_str().is_empty(), "file path must not be empty");

    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| ExecutorError::IoError(format!("Failed to create directory: {e}")))?;
        debug_assert!(
            parent.exists(),
            "output directory should exist after creation"
        );
    }
    Ok(())
}

/// Functional core: check if a node has valid input source.
pub fn validate_node_input_source(
    node: &Node,
    available_nodes: &[String],
) -> Result<(), ExecutorError> {
    debug_assert!(
        available_nodes.iter().all(|id| !id.is_empty()),
        "available node ids must not be empty"
    );

    let result = match &node.input_source {
        crate::InputSource::File | crate::InputSource::Original => Ok(()),
        crate::InputSource::Node(node_id) | crate::InputSource::NodeUnmatched(node_id) => {
            if !available_nodes.iter().any(|id| id == node_id.as_str()) {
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

    // A declared right source is an execution dependency only with an enabled Join.
    if let Some(crate::InputSource::Node(join_id) | crate::InputSource::NodeUnmatched(join_id)) =
        node.join_source
            .as_ref()
            .filter(|_| node.has_enabled_join())
    {
        if !available_nodes.iter().any(|id| id == join_id.as_str()) {
            return Err(ExecutorError::NodeDependency(format!(
                "Node '{}' has invalid join source: '{}'",
                node.id, join_id
            )));
        }
    }

    validate_join_transformation_mix(node)
}

/// Join replaces the entire DataFrame rather than running the remaining steps.
/// Share this check between pipeline entrypoints and direct node processing.
pub(crate) fn validate_join_transformation_mix(node: &Node) -> Result<(), ExecutorError> {
    let has_join = node.has_enabled_join();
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
    /// Rows that failed validation rules, per node, when a rejected-rows output is configured.
    pub rejected_rows: Vec<(String, DataFrame)>,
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
    /// Provider source/sink receipts returned by the authorized host.
    pub provider_receipts: Vec<seaglass_registry_model::ExecutionReceipt>,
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
            rejected_rows: Vec::new(),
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
            provider_receipts: Vec::new(),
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
    execute_pipeline_with_options(pipeline, input_data, ExecutionOptions::default())
        .map(|result| (*result.output).clone()) // Only clone when compatibility is required
}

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

/// Keep the validation findings computed before a failure so hosts can publish
/// the reports a fail/strict abort would otherwise skip.
fn failure_receipt_error_with_report(
    failure: Result<audit_receipt::ExecutionFailure, audit_receipt::AuditReceiptError>,
    report: crate::validation::ValidationReport,
) -> ExecutionFailureReceiptError {
    match failure {
        Ok(failure) => ExecutionFailureReceiptError::FailureWithValidationReport(
            Box::new(failure),
            Box::new(report),
        ),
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
        let estimated_byte_count = dataframe.estimated_size();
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
    // Name the streaming format rejection first: the shared admission's generic
    // `sink target does not support requested format` hid the `.xls` guidance
    // ("use .xlsx") that the streaming writer has.
    if matches!(request.plan.policy, planner::SinkPolicy::StreamingFile) {
        validate_streaming_file_sink_policy(request.pipeline, request.plan.allow_overwrite)?;
    }
    validate_shared_execution_sink_plan(request.plan)?;
    match request.plan.policy {
        planner::SinkPolicy::Memory => Ok(()),
        planner::SinkPolicy::NativeFile => {
            validate_native_file_sink_policy(request.pipeline, request.plan.allow_overwrite)
        }
        planner::SinkPolicy::StreamingFile | planner::SinkPolicy::ProviderEndpoint => Ok(()),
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
    let output_file = pipeline.io.output_file().ok_or_else(|| {
        ExecutorError::Configuration("No output file specified for native file sink".to_string())
    })?;
    let output_path = RelativeOutputPath::try_from(output_file)?;
    output_path_policy::validate_default_output_path(&output_path, allow_overwrite)?;
    Ok(())
}

fn validate_streaming_file_sink_policy(
    pipeline: &Pipeline,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    let output_file = pipeline.io.output_file().ok_or_else(|| {
        ExecutorError::Configuration("No output file specified for streaming mode".to_string())
    })?;
    let output_path = RelativeOutputPath::try_from(output_file)?;
    // A real streaming run carries `false` here (the planner refuses `--overwrite` for it);
    // a dry run carries `true` because it publishes nothing.
    output_path_policy::validate_default_output_path(&output_path, allow_overwrite)
        .map_err(output_path_policy::streaming_overwrite_rejection)?;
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
        return Err(ExecutorError::Configuration(format!(
            "execution sink schema contains an empty column name ({})",
            errors::EMPTY_COLUMN_NAME_HINT
        )));
    }
    if shape.row_count > limits.max_rows {
        // Rows are not bytes: `--max-output-rows` deserves a row-count message.
        return Err(ExecutorError::OutputRowLimitExceeded {
            rows: saturating_usize_to_u64(shape.row_count),
            limit: saturating_usize_to_u64(limits.max_rows),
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

    let Some(input_file) = pipeline.io.input_files().first() else {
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
        if let Some(input_file) = pipeline.io.input_files().first() {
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
    if let Some(output_file) = pipeline.io.output_file() {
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

/// Bind the verified provider payload hash to the normal deterministic audit
/// receipt. No host path, endpoint reference, or credential enters this fact.
fn provider_artifact_fact(
    receipt: &seaglass_registry_model::ExecutionReceipt,
    direction: planner::FileArtifactDirection,
) -> planner::FileArtifactFact {
    let mut identity = blake3::Hasher::new();
    identity.update(b"seaglass.provider.endpoint.v1\0");
    identity.update(receipt.provider.as_bytes());
    identity.update(&[0]);
    identity.update(receipt.operation.as_bytes());
    identity.update(&[0]);
    identity.update(receipt.params_hash.as_bytes());
    let digest = match direction {
        planner::FileArtifactDirection::Source => receipt.output_data_hash.as_ref(),
        planner::FileArtifactDirection::Sink => receipt.output_data_hash.as_ref(),
    };
    planner::FileArtifactFact {
        direction,
        format: "parquet".to_string(),
        platform: "host-provider".to_string(),
        artifact_identity: format!("provider:blake3:{}", identity.finalize().to_hex()),
        support_decision: "supported: host-authorized provider payload".to_string(),
        digest_algorithm: digest.map(|_| "blake3-256".to_string()),
        digest_hex: digest.cloned(),
        unavailable_reason: None,
    }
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
    format: &seaglass_kernel::pipeline::ParsedFileFormat,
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
    format: &seaglass_kernel::pipeline::ParsedFileFormat,
) -> Option<planner::FileArtifactFact> {
    sink_file_artifact_fact_with_digest(
        path,
        format,
        ArtifactDigestCapture::Unavailable(PRE_WRITE_SINK_ARTIFACT_REASON.to_string()),
    )
}

fn published_sink_file_artifact_fact(
    path: &str,
    format: &seaglass_kernel::pipeline::ParsedFileFormat,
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
    format: &seaglass_kernel::pipeline::ParsedFileFormat,
) -> Option<planner::FileArtifactFact> {
    sink_file_artifact_fact_with_digest(
        path,
        format,
        ArtifactDigestCapture::Unavailable(FAILED_SINK_ARTIFACT_REASON.to_string()),
    )
}

fn sink_file_artifact_fact_with_digest(
    path: &str,
    format: &seaglass_kernel::pipeline::ParsedFileFormat,
    digest: ArtifactDigestCapture,
) -> Option<planner::FileArtifactFact> {
    tabular_file_artifact_fact(planner::FileArtifactDirection::Sink, path, format, digest)
}

fn tabular_file_artifact_fact(
    direction: planner::FileArtifactDirection,
    path: &str,
    format: &seaglass_kernel::pipeline::ParsedFileFormat,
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
    // A relative path is published as authored. Some names that parse as relative paths are
    // still refused by the receipt's redaction guard — a URL such as `https://host/data.csv`,
    // or a Linux file literally named `C:/x.csv` — and publishing one verbatim failed the
    // whole run with `audit receipt contains non-redacted material`: hash those instead.
    if output_path_policy::RelativeOutputPath::new(Path::new(path)).is_ok()
        && audit_receipt::is_receipt_safe_text(path)
    {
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
    let policy = options.input_load_policy.clone().unwrap_or_else(|| {
        data_loading::FileLoadPolicy::for_input_files(pipeline.io.input_files())
    });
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

fn staged_source_bounded_sink_artifact_facts(
    pipeline: &Pipeline,
    facts: &planner::ExecutionFacts,
    staged_path: &Path,
) -> planner::ExecutionFacts {
    let mut updated = facts.clone();
    let Some(output_file) = pipeline.io.output_file() else {
        return updated;
    };
    let policy = sink_artifact_digest_policy(output_file);
    let digest = artifact_digest::capture_artifact_digest(ArtifactDigestRequest {
        path: staged_path,
        phase: ArtifactDigestPhase::SinkPostPublication,
        policy: &policy,
    });
    if let Some(sink_fact) =
        sink_file_artifact_fact_with_digest(output_file, &pipeline.io.output_format, digest)
    {
        replace_sink_artifact_fact(&mut updated.file_artifacts, sink_fact);
    }
    updated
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
        &seaglass_kernel::pipeline::ParsedFileFormat,
    ) -> Option<planner::FileArtifactFact>,
) -> planner::ExecutionFacts {
    let mut updated = facts.clone();
    let Some(output_file) = pipeline.io.output_file() else {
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
    let effects = crate::export_effects::ExportEffectLog::for_pipeline(validated.as_ref());
    execute_validated_pipeline_with_options_phased(validated, input_data, options, facts, effects)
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
    provider_receipts: Vec<seaglass_registry_model::ExecutionReceipt>,
}

impl ExecutionPhaseError {
    fn new(phase: &'static str, error: ExecutorError) -> Self {
        Self(Box::new(ExecutionPhaseErrorDetails {
            phase,
            error,
            pipeline_snapshot: None,
            facts: None,
            provider_receipts: Vec::new(),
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
            provider_receipts: Vec::new(),
        }))
    }

    fn push_provider_receipt(&mut self, receipt: seaglass_registry_model::ExecutionReceipt) {
        self.0.provider_receipts.push(receipt);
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
    effects: Option<std::sync::Arc<crate::export_effects::ExportEffectLog>>,
) -> Result<ExecutionResult, ExecutionPhaseError> {
    tracing::debug!("Pipeline execution started");
    let mut facts = facts;
    validate_polars_engine_policy()
        .map_err(|error| ExecutionPhaseError::new("engine_policy", error))?;

    let plan = planner::build_execution_plan_for_input(
        validated.as_ref(),
        &options,
        &facts,
        input_data.is_some(),
    )
    .map_err(|error| ExecutionPhaseError::new("planning", error))?;
    debug_assert!(
        !options.allow_output_overwrite
            || plan.sink_plan.allow_overwrite
            || plan.sink == planner::SinkPolicy::ProviderEndpoint,
        "file execution plan must retain explicit overwrite authority"
    );
    log_policy_selection(&plan);
    validate_execution_sink_policy(ExecutionSinkPolicyRequest {
        pipeline: validated.as_ref(),
        plan: &plan.sink_plan,
        limits: execution_sink_limits(&options),
    })
    .map_err(|error| ExecutionPhaseError::new("sink_policy", error))?;
    for extra_plan in plan.extra_sink_plans.values() {
        validate_execution_sink_policy(ExecutionSinkPolicyRequest {
            pipeline: validated.as_ref(),
            plan: extra_plan,
            limits: execution_sink_limits(&options),
        })
        .map_err(|error| ExecutionPhaseError::new("sink_policy", error))?;
    }

    if plan.streaming_mode.mode == planner::StreamingExecutionMode::SourceBounded {
        return execute_source_bounded_streaming(
            validated, input_data, options, facts, plan, effects,
        );
    }
    let mut source_receipts: Vec<seaglass_registry_model::ExecutionReceipt> = Vec::new();
    let input_data = if let Some(endpoint) = validated.as_ref().io.source_endpoint() {
        if input_data.is_some() {
            return Err(ExecutionPhaseError::new(
                "input",
                ExecutorError::Configuration(
                    "provider source cannot replace a supplied in-memory input".into(),
                ),
            ));
        }
        let host = options.provider_host.as_ref().ok_or_else(|| {
            ExecutionPhaseError::new(
                "input",
                ExecutorError::Configuration("provider source requires an authorized host".into()),
            )
        })?;
        let (frame, receipt) = match crate::provider_execution::read_pipeline_source_detailed(
            validated.as_ref(),
            endpoint,
            host,
            &options,
        ) {
            Ok(outcome) => outcome,
            Err(failure) => {
                let mut phase_error = ExecutionPhaseError::new("input", failure.error);
                if let Some(source_receipt) = failure.receipt {
                    phase_error.push_provider_receipt(*source_receipt);
                }
                return Err(phase_error);
            }
        };
        facts.file_artifacts.push(provider_artifact_fact(
            &receipt,
            planner::FileArtifactDirection::Source,
        ));
        source_receipts.push(receipt);
        Some(frame)
    } else {
        input_data
    };

    let mut named_sources: std::collections::BTreeMap<String, SharedDataFrame> =
        std::collections::BTreeMap::new();
    if !validated.as_ref().io.source_endpoints().is_empty() {
        let host = options.provider_host.as_ref().ok_or_else(|| {
            let mut phase_error = ExecutionPhaseError::new(
                "input",
                ExecutorError::Configuration("provider source requires an authorized host".into()),
            );
            for receipt in &source_receipts {
                phase_error.push_provider_receipt(receipt.clone());
            }
            phase_error
        })?;
        let fetched = match crate::provider_execution::read_source_endpoints_parallel(
            validated.as_ref().io.source_endpoints(),
            host,
        ) {
            Ok(items) => items,
            Err(failure) => {
                let mut phase_error = ExecutionPhaseError::new("input", failure.error);
                for prev in &source_receipts {
                    phase_error.push_provider_receipt(prev.clone());
                }
                for prior in failure.prior_receipts {
                    phase_error.push_provider_receipt(prior);
                }
                if let Some(source_receipt) = failure.failing_receipt {
                    phase_error.push_provider_receipt(*source_receipt);
                }
                return Err(phase_error);
            }
        };
        for (alias, frame, receipt) in fetched {
            facts.file_artifacts.push(provider_artifact_fact(
                &receipt,
                planner::FileArtifactDirection::Source,
            ));
            source_receipts.push(receipt);
            named_sources.insert(alias, SharedDataFrame::from(frame));
        }
    }

    let provider_receipt_log =
        crate::host::first::ProviderReceiptLog::for_pipeline(validated.as_ref());

    let attach_provider_receipts = |mut phase_error: ExecutionPhaseError| {
        for receipt in &source_receipts {
            phase_error.push_provider_receipt(receipt.clone());
        }
        for receipt in crate::host::first::ProviderReceiptLog::observed(&provider_receipt_log) {
            phase_error.push_provider_receipt(receipt);
        }
        phase_error
    };

    let prepared_input = prepare_execution_input(
        validated.as_mut(),
        input_data,
        plan.sink_plan.policy,
        &options,
        plan.streaming_mode.materializes_requested_stream(),
    )
    .map_err(|error| attach_provider_receipts(ExecutionPhaseError::new("input", error)))?;
    let digest_memo = frame_digest::FrameDigestMemo::new();
    let mut result = crate::backend::run_with_selected_backend(
        validated.as_mut(),
        prepared_input,
        &options,
        &plan,
        &digest_memo,
        &effects,
        &provider_receipt_log,
        &named_sources,
        0,
    )
    .map_err(|error| attach_provider_receipts(ExecutionPhaseError::new("execution", error)))?;
    result
        .provider_receipts
        .extend(source_receipts.iter().cloned());
    result
        .provider_receipts
        .extend(crate::host::first::ProviderReceiptLog::observed(
            &provider_receipt_log,
        ));
    if let Some(path) = validated.as_ref().validation.rejected_output.clone() {
        publish_rejected_rows(&path, &result.rejected_rows, options.allow_output_overwrite)
            .map_err(|error| {
                attach_provider_receipts(ExecutionPhaseError::new("validation", error))
            })?;
    }
    if let Err(error) = validation::ensure_validation_outcome(validated.as_ref()) {
        return Err(attach_provider_receipts(
            ExecutionPhaseError::with_snapshot("validation", error, validated.as_ref(), facts),
        ));
    }
    validate_execution_sink_result(ExecutionSinkResultRequest {
        sink: plan.sink_plan.policy,
        output: &result.output,
        limits: execution_sink_limits(&options),
    })
    .map_err(|error| attach_provider_receipts(ExecutionPhaseError::new("sink_result", error)))?;

    let publication =
        match publish_execution_sink_output(validated.as_ref(), &result, &plan.sink_plan, &options)
        {
            Ok(receipt) => receipt,
            Err(failure) => {
                let failure_facts = sink_publication_failed_facts(validated.as_ref(), &facts);
                let mut phase_error = attach_provider_receipts(ExecutionPhaseError::with_snapshot(
                    "sink",
                    failure.error,
                    validated.as_ref(),
                    failure_facts,
                ));
                if let Some(sink_receipt) = failure.receipt {
                    phase_error.push_provider_receipt(*sink_receipt);
                }
                return Err(phase_error);
            }
        };
    let mut published_sink_receipts: Vec<seaglass_registry_model::ExecutionReceipt> = Vec::new();
    if let Some(receipt) = publication {
        facts.file_artifacts.push(provider_artifact_fact(
            &receipt,
            planner::FileArtifactDirection::Sink,
        ));
        published_sink_receipts.push(receipt.clone());
        result.provider_receipts.push(receipt);
    }

    if !plan.extra_sink_plans.is_empty() {
        let host = options.provider_host.as_ref().ok_or_else(|| {
            attach_provider_receipts(ExecutionPhaseError::new(
                "sink",
                ExecutorError::Configuration("provider sink requires an authorized host".into()),
            ))
        })?;
        for (alias, extra_plan) in &plan.extra_sink_plans {
            let endpoint = validated
                .as_ref()
                .io
                .sink_endpoints()
                .get(alias)
                .ok_or_else(|| {
                    attach_provider_receipts(ExecutionPhaseError::new(
                        "sink",
                        ExecutorError::Configuration(format!(
                            "provider sink endpoint '{alias}' is missing"
                        )),
                    ))
                })?;
            let sink_frame = validated
                .as_ref()
                .get_node_by_id(alias)
                .and_then(|node| node.output_df.as_ref())
                .unwrap_or(&result.output);
            validate_execution_sink_result(ExecutionSinkResultRequest {
                sink: extra_plan.policy,
                output: sink_frame,
                limits: execution_sink_limits(&options),
            })
            .map_err(|error| {
                let mut phase_error =
                    attach_provider_receipts(ExecutionPhaseError::new("sink_result", error));
                for prev in &published_sink_receipts {
                    phase_error.push_provider_receipt(prev.clone());
                }
                phase_error
            })?;
            let receipt = match crate::provider_execution::write_sink_with_plan_detailed_with_batch(
                endpoint,
                host,
                sink_frame.as_ref(),
                extra_plan,
                provider_stream_batch_rows(&options),
            ) {
                Ok(receipt) => receipt,
                Err(failure) => {
                    let failure_facts = sink_publication_failed_facts(validated.as_ref(), &facts);
                    let mut phase_error =
                        attach_provider_receipts(ExecutionPhaseError::with_snapshot(
                            "sink",
                            failure.error,
                            validated.as_ref(),
                            failure_facts,
                        ));
                    for prev in &published_sink_receipts {
                        phase_error.push_provider_receipt(prev.clone());
                    }
                    if let Some(sink_receipt) = failure.receipt {
                        phase_error.push_provider_receipt(*sink_receipt);
                    }
                    return Err(phase_error);
                }
            };
            facts.file_artifacts.push(provider_artifact_fact(
                &receipt,
                planner::FileArtifactDirection::Sink,
            ));
            published_sink_receipts.push(receipt.clone());
            result.provider_receipts.push(receipt);
        }
    }

    let finalized_facts = published_sink_artifact_facts(validated.as_ref(), &facts);
    let published_effects = crate::export_effects::ExportEffectLog::observed(&effects);
    let provider_sources =
        provider_receipts::project_provider_source_receipts(&result.provider_receipts);
    let provider_transforms =
        provider_receipts::project_provider_transform_receipts(&result.provider_receipts);
    let provider_sinks =
        provider_receipts::project_provider_sink_receipts(&result.provider_receipts);
    result.receipt = audit_receipt::build_execution_receipt_with_all_provider_receipts(
        audit_receipt::ExecutionReceiptInput {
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
            digest_memo: &digest_memo,
            streamed_output_digest: None,
            rejected_rows: &result.rejected_rows,
            export_effects: &published_effects,
        },
        &provider_sources,
        &provider_transforms,
        &provider_sinks,
    )
    .map_err(ExecutorError::from)
    .map_err(|error| attach_provider_receipts(ExecutionPhaseError::new("receipt", error)))?;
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
    effects: Option<std::sync::Arc<crate::export_effects::ExportEffectLog>>,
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
    let mut source = SourceBoundedFileSource::new(validated.as_ref(), &options)
        .map_err(|error| ExecutionPhaseError::new("streaming_source", error))?;
    let mut writer = streaming_writer_for_source_bounded_pipeline(
        validated.as_ref(),
        streaming_file_sink_limits(&options),
    )
    .map_err(|error| {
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
    // One memo per chunk: a run-wide memo would retain every chunk's frames.
    let mut final_digest_memo = frame_digest::FrameDigestMemo::new();
    let mut validation_reports =
        vec![crate::validation::ValidationReport::new(); validated.as_ref().pipeline.len()];
    let mut chunk_index = 0;
    let mut rows_written = 0usize;
    let mut streamed_rejected: Vec<(String, DataFrame)> = Vec::new();
    // Per-chunk dataframe digests stand in for the whole-table digest the sink never materializes.
    let mut streamed_chunks: Vec<(u64, seaglass_content_identity::DomainSeparatedFingerprint)> =
        Vec::new();

    loop {
        let chunk = match source.next_chunk() {
            Ok(Some(chunk)) => chunk,
            Ok(None) => break,
            Err(error) => {
                attach_chunk_validation_reports(validation_reports, &mut final_pipeline_state);
                return Err(ExecutionPhaseError::with_snapshot(
                    "streaming_source",
                    error,
                    &final_pipeline_state,
                    facts,
                ));
            }
        };
        let mut chunk_pipeline = validated.as_ref().clone();
        let chunk_digest_memo = frame_digest::FrameDigestMemo::new();
        let empty_named_sources = std::collections::BTreeMap::new();
        let chunk_result = match crate::backend::run_with_selected_backend(
            &mut chunk_pipeline,
            Some(chunk),
            &chunk_options,
            &chunk_plan,
            &chunk_digest_memo,
            &effects,
            &None,
            &empty_named_sources,
            chunk_index,
        ) {
            Ok(result) => result,
            Err(error) => {
                attach_chunk_validation_reports(validation_reports, &mut final_pipeline_state);
                return Err(ExecutionPhaseError::with_snapshot(
                    "execution",
                    error,
                    &final_pipeline_state,
                    facts,
                ));
            }
        };
        // Count each node's rows from the start of its input, as an in-memory run does,
        // before fail-mode diagnostics or the merged report quote them.
        offset_chunk_validation_rows(&validation_reports, &mut chunk_pipeline);
        let mut chunk_rejected = chunk_result.rejected_rows.clone();
        offset_chunk_rejected_rows(&validation_reports, &chunk_pipeline, &mut chunk_rejected)
            .map_err(|error| ExecutionPhaseError::new("validation", error))?;
        let validation_failure = validation::ensure_validation_outcome(&chunk_pipeline).err();
        merge_chunk_validation_reports(&mut validation_reports, &mut chunk_pipeline);
        streamed_rejected.extend(chunk_rejected);
        if let Some(error) = validation_failure {
            if let Some(path) = validated.as_ref().validation.rejected_output.clone() {
                publish_rejected_rows(&path, &streamed_rejected, options.allow_output_overwrite)
                    .map_err(|publish| ExecutionPhaseError::new("validation", publish))?;
            }
            attach_chunk_validation_reports(validation_reports, &mut chunk_pipeline);
            return Err(ExecutionPhaseError::with_snapshot(
                "validation",
                error,
                &chunk_pipeline,
                facts,
            ));
        }
        if let Err(error) = writer.write_chunk(chunk_result.output.as_ref()) {
            attach_chunk_validation_reports(validation_reports, &mut chunk_pipeline);
            return Err(ExecutionPhaseError::with_snapshot(
                "sink",
                error,
                &chunk_pipeline,
                sink_publication_failed_facts(&chunk_pipeline, &facts),
            ));
        }
        let chunk_frame: &DataFrame = chunk_result.output.as_ref();
        let chunk_digest = crate::node_comparison::dataframe_content_digest(chunk_frame)
            .map_err(|error| {
                ExecutorError::DataAccess(format!("chunk output digest failed: {error}"))
            })
            .map_err(|error| ExecutionPhaseError::new("receipt", error))?;
        streamed_chunks.push((
            u64::try_from(chunk_frame.height()).unwrap_or(u64::MAX),
            chunk_digest,
        ));
        if let Err(error) = accumulator.observe_chunk(chunk_result.output.as_ref()) {
            attach_chunk_validation_reports(validation_reports, &mut chunk_pipeline);
            return Err(ExecutionPhaseError::with_snapshot(
                "streaming_output",
                error,
                &chunk_pipeline,
                facts,
            ));
        }
        nodes_executed = nodes_executed.saturating_add(chunk_result.nodes_executed);
        cache_hits = cache_hits.saturating_add(chunk_result.cache_hits);
        cache_misses = cache_misses.saturating_add(chunk_result.cache_misses);
        final_pipeline_state = chunk_pipeline;
        final_digest_memo = chunk_digest_memo;
        chunk_index += 1;
        rows_written = rows_written.saturating_add(chunk_result.output.as_ref().height());
        report_streaming_progress(&options, chunk_index, rows_written);
    }

    if let Some(path) = validated.as_ref().validation.rejected_output.clone() {
        publish_rejected_rows(&path, &streamed_rejected, options.allow_output_overwrite)
            .map_err(|error| ExecutionPhaseError::new("validation", error))?;
    }
    truncate_merged_validation_details(&mut validation_reports, &validated.as_ref().validation)
        .map_err(|error| ExecutionPhaseError::new("validation", error))?;
    attach_chunk_validation_reports(validation_reports, &mut final_pipeline_state);
    let prepared = writer.prepare_source_bounded().map_err(|error| {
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
    let staged_path = prepared.staged_path().map_err(|error| {
        ExecutionPhaseError::with_snapshot(
            "sink",
            error,
            validated.as_ref(),
            sink_publication_failed_facts(validated.as_ref(), &facts),
        )
    })?;
    let finalized_facts = source_bounded_result_facts(
        &staged_source_bounded_sink_artifact_facts(validated.as_ref(), &facts, staged_path),
        &output_contract,
    )
    .map_err(|error| {
        ExecutionPhaseError::with_snapshot(
            "streaming_output",
            error,
            validated.as_ref(),
            sink_publication_failed_facts(validated.as_ref(), &facts),
        )
    })?;
    let diagnostics = vec![
        SOURCE_BOUNDED_CHUNK_EXECUTION_REASON.to_string(),
        SOURCE_BOUNDED_OMITTED_FULL_OUTPUT_REASON.to_string(),
        SOURCE_BOUNDED_STREAMED_OUTPUT_DIGEST_REASON.to_string(),
    ];
    let streamed_output_digest = audit_receipt::streamed_output_digest(&streamed_chunks)
        .map_err(ExecutorError::from)
        .map_err(|error| ExecutionPhaseError::new("receipt", error))?;
    let published_effects = crate::export_effects::ExportEffectLog::observed(&effects);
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
        digest_memo: &final_digest_memo,
        streamed_output_digest: Some(streamed_output_digest),
        rejected_rows: &streamed_rejected,
        export_effects: &published_effects,
    })
    .map_err(ExecutorError::from)
    .map_err(|error| {
        ExecutionPhaseError::with_snapshot(
            "receipt",
            error,
            validated.as_ref(),
            sink_publication_failed_facts(validated.as_ref(), &facts),
        )
    })?;
    let decision_report =
        decision_report::build_execution_decision_report(decision_report::DecisionReportInput {
            pipeline: validated.as_ref(),
            plan: &plan,
            options: &options,
            facts: &finalized_facts,
            mode: decision_report::DecisionReportMode::Executed,
            diagnostics: &diagnostics,
        });

    prepared.commit().map_err(|error| {
        ExecutionPhaseError::with_snapshot(
            "sink",
            error,
            validated.as_ref(),
            sink_publication_failed_facts(validated.as_ref(), &facts),
        )
    })?;

    Ok(ExecutionResult {
        rejected_rows: Vec::new(),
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
        provider_receipts: Vec::new(),
        decision_report,
    })
}

/// Shift each node's chunk report by the rows that node validated in earlier chunks.
/// Publish every collected rejected-row frame to the configured path.
fn publish_rejected_rows(
    path: &str,
    parts: &[(String, DataFrame)],
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    debug_assert!(!path.is_empty(), "rejected-rows path must not be empty");
    if parts.is_empty() {
        return Ok(());
    }
    let frames: Vec<DataFrame> = parts.iter().map(|(_, frame)| frame.clone()).collect();
    let mut combined = polars::functions::concat_df_diagonal(&frames).map_err(|error| {
        ExecutorError::ValidationFailed(format!(
            "failed to combine rejected rows from {} node(s): {error}",
            frames.len()
        ))
    })?;
    data_format::write_rejected_rows(&mut combined, path, allow_overwrite).map(|_exported| ())
}

/// Shift a chunk's rejected-row numbers by the rows the node validated before it.
fn offset_chunk_rejected_rows(
    accumulated: &[crate::validation::ValidationReport],
    pipeline: &Pipeline,
    rejected: &mut [(String, DataFrame)],
) -> Result<(), ExecutorError> {
    for (node_id, frame) in rejected.iter_mut() {
        let Some(index) = pipeline
            .pipeline
            .iter()
            .position(|node| &node.id == node_id)
        else {
            continue;
        };
        let offset = accumulated
            .get(index)
            .map(|report| u64::try_from(report.rows_checked()).unwrap_or(u64::MAX))
            .unwrap_or_default();
        if offset == 0 {
            continue;
        }
        let rows = frame.column("_seaglass_row").map_err(|error| {
            ExecutorError::ValidationFailed(format!(
                "rejected rows for node '{node_id}' lost their row column: {error}"
            ))
        })?;
        let shifted: Vec<u64> = rows
            .u64()
            .map_err(|error| {
                ExecutorError::ValidationFailed(format!(
                    "rejected rows for node '{node_id}' have non-integer row numbers: {error}"
                ))
            })?
            .iter()
            .map(|row| row.unwrap_or_default().saturating_add(offset))
            .collect();
        let shifted = polars::prelude::Column::new("_seaglass_row".into(), shifted);
        frame.with_column(shifted).map_err(|error| {
            ExecutorError::ValidationFailed(format!(
                "failed to shift rejected row numbers for node '{node_id}': {error}"
            ))
        })?;
    }
    Ok(())
}

fn offset_chunk_validation_rows(
    accumulated: &[crate::validation::ValidationReport],
    chunk_pipeline: &mut Pipeline,
) {
    debug_assert_eq!(accumulated.len(), chunk_pipeline.pipeline.len());
    for (total, node) in accumulated.iter().zip(&mut chunk_pipeline.pipeline) {
        if let Some(report) = node.validation_report.as_mut() {
            validation::offset_report_rows(report, total.rows_checked());
        }
    }
}

fn merge_chunk_validation_reports(
    accumulated: &mut [crate::validation::ValidationReport],
    chunk_pipeline: &mut Pipeline,
) {
    debug_assert_eq!(accumulated.len(), chunk_pipeline.pipeline.len());
    for (total, node) in accumulated.iter_mut().zip(&mut chunk_pipeline.pipeline) {
        if let Some(mut report) = node.validation_report.take() {
            // A rule that cannot run reports the same execution error in every chunk; keep the
            // first and drop the repeats, so a streamed run reports it once like an in-memory
            // run instead of once per chunk.
            report.warnings.retain(|warning| {
                !warning.contains(EXECUTION_ERROR_WARNING_MARKER)
                    || !total.warnings.iter().any(|existing| existing == warning)
            });
            total.absorb_bounded(report, SOURCE_BOUNDED_VALIDATION_SAMPLE_LIMIT);
        }
    }
}

/// Text every warn-mode "this rule could not run" finding starts with.
const EXECUTION_ERROR_WARNING_MARKER: &str = "Validation execution error:";

/// Apply the run-wide detail limits to the merged per-node validation reports.
///
/// Each chunk applies the configured limit to its own findings, so a merged report held
/// one detail per violating chunk (four with `max_errors_count = 1` over four violating
/// chunks) instead of the single detail an in-memory run records. The cumulative totals
/// are untouched, so `omitted_issue_counts` grows to match.
fn truncate_merged_validation_details(
    reports: &mut [crate::validation::ValidationReport],
    config: &crate::schema::ValidationConfig,
) -> Result<(), ExecutorError> {
    let policy = validation::validation_execution_policy(config)?;
    for report in reports.iter_mut() {
        report.errors.truncate(policy.max_errors_count);
        report.warnings.truncate(policy.max_warnings_count);
    }
    Ok(())
}

fn attach_chunk_validation_reports(
    accumulated: Vec<crate::validation::ValidationReport>,
    pipeline: &mut Pipeline,
) {
    debug_assert_eq!(accumulated.len(), pipeline.pipeline.len());
    for (total, node) in accumulated.into_iter().zip(&mut pipeline.pipeline) {
        node.validation_report = Some(total);
    }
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
                .output_file()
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

// One source exists per execution, so variant size does not multiply; boxing would only
// add an indirection on every chunk read.
#[allow(clippy::large_enum_variant)]
enum SourceBoundedFileSource {
    Csv(SourceBoundedCsvSource<std::fs::File>),
    Ndjson(ndjson_source::SourceBoundedNdjsonSource<std::io::BufReader<std::fs::File>>),
    Parquet(parquet_source::SourceBoundedParquetSource),
}

impl SourceBoundedFileSource {
    fn new(pipeline: &Pipeline, options: &ExecutionOptions) -> Result<Self, ExecutorError> {
        match pipeline.io.input_format.as_str() {
            "parquet" => parquet_source::SourceBoundedParquetSource::new(pipeline, options)
                .map(Self::Parquet),
            "json"
                if pipeline
                    .io
                    .input_files()
                    .first()
                    .is_some_and(|path| planner::is_explicit_ndjson_path(path)) =>
            {
                ndjson_source::SourceBoundedNdjsonSource::new(pipeline, options).map(Self::Ndjson)
            }
            _ => SourceBoundedCsvSource::new(pipeline, options).map(Self::Csv),
        }
    }

    fn next_chunk(&mut self) -> Result<Option<DataFrame>, ExecutorError> {
        match self {
            Self::Csv(source) => source.next_chunk(),
            Self::Ndjson(source) => source.next_chunk(),
            Self::Parquet(source) => source.next_chunk(),
        }
    }
}

/// Bytes read from a CSV source per refill.
const CSV_SOURCE_READ_BLOCK_BYTES: usize = 4 * 1024 * 1024;
/// Records that pin Polars' inferred schema (the eager inference window).
const CSV_SOURCE_SCHEMA_SAMPLE_RECORDS: usize = 100;
/// csv-core scratch for field bytes; boundary scanning discards field contents.
const CSV_SOURCE_FIELD_SCRATCH_BYTES: usize = 64 * 1024;
/// csv-core scratch for field end offsets.
const CSV_SOURCE_FIELD_END_SLOTS: usize = 1024;

/// Functional core: describe a failed chunk read.
///
/// A value that contradicts the column types pinned by the sample cannot widen
/// its column mid-stream, so name the remedy instead of Polars' advice for the
/// eager reader. A record with more fields than the header gets the shared
/// ragged-record text; the chunk holds no line numbers of the file.
fn csv_chunk_error(error: &polars::prelude::PolarsError, delimiter: u8) -> ExecutorError {
    if data_loading::is_overlong_csv_record(error) {
        return ExecutorError::DataLoading(format!(
            "Failed to read CSV chunk: {}",
            data_loading::overlong_csv_record_text(None, delimiter, true)
        ));
    }
    if !data_loading::is_csv_type_conflict(error) {
        return ExecutorError::DataLoading(format!("Failed to read CSV chunk: {error}"));
    }
    let message = error.to_string();
    let conflict = message.lines().next().unwrap_or_default();
    ExecutorError::DataLoading(format!(
        "Failed to read CSV chunk: {conflict}. Source-bounded streaming fixes column types from the first {CSV_SOURCE_SCHEMA_SAMPLE_RECORDS} records; rerun without --enable-streaming to infer them from the whole file"
    ))
}

/// One CSV source handle for the whole run. csv-core finds quote-aware record
/// boundaries without allocating per record, and each chunk's raw bytes go
/// straight to Polars. The first 100 records pin Polars' inferred schema, even
/// when the output chunk size is smaller, so later chunks cannot reinterpret a
/// column.
struct SourceBoundedCsvSource<R: std::io::Read> {
    input: R,
    boundaries: csv_core::Reader,
    /// Raw source bytes starting at the next unemitted record boundary.
    buffer: Vec<u8>,
    field_scratch: Vec<u8>,
    end_scratch: Vec<usize>,
    delimiter: u8,
    chunk_size: usize,
    schema: SchemaRef,
    has_header: bool,
    input_finished: bool,
    finished: bool,
    emitted_empty: bool,
    header_only: bool,
}

impl SourceBoundedCsvSource<std::fs::File> {
    fn new(pipeline: &Pipeline, options: &ExecutionOptions) -> Result<Self, ExecutorError> {
        let input_path = pipeline.io.input_files().first().ok_or_else(|| {
            ExecutorError::Configuration(
                "source-bounded streaming requires exactly one file input".to_string(),
            )
        })?;
        let default_policy;
        let policy = if let Some(policy) = options.input_load_policy.as_ref() {
            policy
        } else {
            default_policy =
                data_loading::FileLoadPolicy::for_input_files(pipeline.io.input_files());
            &default_policy
        };
        let path = data_loading::validate_input_path(input_path, policy)?;
        let label = data_loading::input_file_label(&path);
        let file = std::fs::File::open(&path).map_err(|error| {
            ExecutorError::IoError(format!("Failed to open CSV source: {error}"))
        })?;
        // The source keeps raw bytes, so its prefix guard runs here; name the input like the
        // whole-file loader does instead of reporting an anonymous `CSV input is not CSV text`.
        let delimiter = data_loading::pipeline_csv_delimiter(&pipeline.io.delimiter)?;
        let source = Self::from_reader(
            file,
            pipeline.io.has_header,
            delimiter,
            source_bounded_chunk_size(options)?,
        )
        .map_err(|error| data_loading::name_csv_input(error, &label))?;
        if source.header_only {
            data_loading::warn_header_only_csv(&label);
        }
        data_loading::warn_duplicated_raw_csv_headers(
            &label,
            &path,
            &data_loading::DataLoadConfig {
                format: data_loading::DataFormat::Csv,
                has_header: pipeline.io.has_header,
                csv_delimiter: delimiter,
                excel_sheet_name: None,
                json_row_pointer: None,
                json_column_paths: None,
                xml_row_path: None,
                xml_column_paths: None,
            },
        );
        data_loading::warn_blank_csv_records(&path);
        Ok(source)
    }
}

impl<R: std::io::Read> SourceBoundedCsvSource<R> {
    fn from_reader(
        input: R,
        has_header: bool,
        delimiter: u8,
        chunk_size: usize,
    ) -> Result<Self, ExecutorError> {
        if chunk_size == 0 {
            return Err(ExecutorError::Configuration(
                "CSV chunk size must be positive".to_string(),
            ));
        }
        let mut source = Self {
            input,
            boundaries: csv_core::ReaderBuilder::new().delimiter(delimiter).build(),
            buffer: Vec::new(),
            field_scratch: vec![0; CSV_SOURCE_FIELD_SCRATCH_BYTES],
            end_scratch: vec![0; CSV_SOURCE_FIELD_END_SLOTS],
            delimiter,
            chunk_size,
            schema: SchemaRef::default(),
            has_header,
            input_finished: false,
            finished: false,
            emitted_empty: false,
            header_only: false,
        };
        let (header_end, header_records) = source.scan_records(0, usize::from(has_header))?;
        let (sample_end, sample_records) =
            source.scan_records(header_end, CSV_SOURCE_SCHEMA_SAMPLE_RECORDS)?;
        // A header with no data records samples no values, so every column reads as text.
        source.header_only = header_records > 0 && sample_records == 0;
        data_loading::reject_unsupported_csv_prefix(&source.buffer)?;
        if header_records == 0 && sample_records == 0 {
            return Err(ExecutorError::DataLoading(
                "CSV source has no header or data".to_string(),
            ));
        }
        let mut options = data_loading::csv_read_options_with_delimiter(has_header, delimiter);
        options.raise_if_empty = false;
        let mut sample = std::io::Cursor::new(&source.buffer[..sample_end]);
        let options = data_loading::keep_zero_padded_columns_as_text(options, &mut sample);
        let mut sample_df = options
            .into_reader_with_file_handle(sample)
            .finish()
            .map_err(|error| {
                if !data_loading::is_overlong_csv_record(&error) {
                    // A quote still open at the end of the sample swallowed the rest of
                    // the records; name the line it opens on instead of Polars' offset.
                    let opened =
                        data_loading::unclosed_csv_quote_line(&source.buffer[..sample_end], b'"')
                            .ok()
                            .flatten();
                    return ExecutorError::DataLoading(match opened {
                        Some(line) => format!(
                            "Failed to infer CSV source schema: {}",
                            data_loading::unclosed_csv_quote_text(line, b'"')
                        ),
                        None => format!("Failed to infer CSV source schema: {error}"),
                    });
                }
                // The sample starts at the top of the file, so its lines are the file's.
                let record = data_loading::first_overlong_csv_record(
                    &source.buffer[..sample_end],
                    delimiter,
                    Some(b'"'),
                )
                .ok()
                .flatten();
                ExecutorError::DataLoading(format!(
                    "Failed to infer CSV source schema: {}",
                    data_loading::overlong_csv_record_text(record.as_ref(), delimiter, has_header)
                ))
            })?;
        if has_header {
            if let Some(names) =
                data_loading::csv_header_names(&source.buffer[..header_end], delimiter, b'"')
            {
                data_loading::rename_csv_headers(&mut sample_df, &names).map_err(|error| {
                    ExecutorError::DataLoading(format!("Failed to repair CSV header: {error}"))
                })?;
            }
        }
        source.schema = sample_df.schema().clone();
        source.buffer.drain(..header_end);
        Ok(source)
    }

    fn next_chunk(&mut self) -> Result<Option<DataFrame>, ExecutorError> {
        if self.finished {
            return Ok(None);
        }
        let (chunk_end, records) = self.scan_records(0, self.chunk_size)?;
        if records == 0 {
            self.finished = true;
            if self.has_header && !self.emitted_empty {
                self.emitted_empty = true;
                return Ok(Some(DataFrame::empty_with_schema(&self.schema)));
            }
            return Ok(None);
        }
        self.emitted_empty = true;
        let mut options = data_loading::csv_read_options_with_delimiter(false, self.delimiter);
        options.raise_if_empty = false;
        options.schema = Some(self.schema.clone());
        let chunk = options
            .into_reader_with_file_handle(std::io::Cursor::new(&self.buffer[..chunk_end]))
            .finish()
            .map_err(|error| csv_chunk_error(&error, self.delimiter))?;
        self.buffer.drain(..chunk_end);
        Ok(Some(chunk))
    }

    /// Scan from `start` (a record boundary) until `max_records` complete
    /// records or end of input. Returns the byte offset after the last complete
    /// record and the number of records found, refilling the buffer as needed.
    fn scan_records(
        &mut self,
        start: usize,
        max_records: usize,
    ) -> Result<(usize, usize), ExecutorError> {
        debug_assert!(start <= self.buffer.len());
        self.boundaries.reset();
        let mut position = start;
        let mut record_end = start;
        let mut records = 0;
        while records < max_records {
            if position == self.buffer.len() && !self.input_finished {
                self.fill_block()?;
                continue;
            }
            let (result, consumed, _, _) = self.boundaries.read_record(
                &self.buffer[position..],
                &mut self.field_scratch,
                &mut self.end_scratch,
            );
            position += consumed;
            match result {
                csv_core::ReadRecordResult::Record => {
                    records += 1;
                    position = self.consume_crlf_tail(position)?;
                    record_end = position;
                }
                csv_core::ReadRecordResult::End => break,
                csv_core::ReadRecordResult::InputEmpty
                | csv_core::ReadRecordResult::OutputFull
                | csv_core::ReadRecordResult::OutputEndsFull => {}
            }
        }
        debug_assert!(record_end <= self.buffer.len());
        Ok((record_end, records))
    }

    /// csv-core ends a CRLF record at the `\r` and discards the `\n` on its
    /// next read. Keep the pair in one chunk: a chunk starting with a stray
    /// `\n` makes Polars emit an extra empty row.
    fn consume_crlf_tail(&mut self, position: usize) -> Result<usize, ExecutorError> {
        debug_assert!(position <= self.buffer.len());
        if position == 0 || self.buffer[position - 1] != b'\r' {
            return Ok(position);
        }
        if position == self.buffer.len() && !self.input_finished {
            self.fill_block()?;
        }
        if self.buffer.get(position) == Some(&b'\n') {
            return Ok(position + 1);
        }
        Ok(position)
    }

    /// Append up to one block of source bytes; marks end of input on EOF.
    fn fill_block(&mut self) -> Result<(), ExecutorError> {
        let filled_before = self.buffer.len();
        self.buffer
            .resize(filled_before + CSV_SOURCE_READ_BLOCK_BYTES, 0);
        let mut filled = filled_before;
        while filled < self.buffer.len() {
            match self.input.read(&mut self.buffer[filled..]) {
                Ok(0) => {
                    self.input_finished = true;
                    break;
                }
                Ok(count) => filled += count,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => {
                    self.buffer.truncate(filled);
                    return Err(ExecutorError::DataLoading(format!(
                        "Failed to read CSV source: {error}"
                    )));
                }
            }
        }
        self.buffer.truncate(filled);
        Ok(())
    }
}

fn source_bounded_chunk_size(options: &ExecutionOptions) -> Result<usize, ExecutorError> {
    let config = options.effective_streaming_config();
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

/// Pure: whether this run asked for per-chunk streaming progress (`-v` sets it).
fn streaming_progress_enabled(options: &ExecutionOptions) -> bool {
    options
        .streaming_config
        .as_ref()
        .is_some_and(|config| config.show_progress)
}

/// Say how many rows a verbose source-bounded run has written so far.
///
/// `StreamingConfig::show_progress` is set from `-v`, and the per-chunk sources keep no
/// reporter, so a long streamed run printed nothing until it finished.
fn report_streaming_progress(options: &ExecutionOptions, chunk_number: usize, rows: usize) {
    if !streaming_progress_enabled(options) {
        return;
    }
    crate::streaming::StreamingProgress::on_chunk_processed(
        &crate::streaming::ConsoleProgressReporter,
        chunk_number,
        rows,
    );
}

fn source_bounded_chunk_options(options: &ExecutionOptions) -> ExecutionOptions {
    let mut chunk_options = options.clone();
    chunk_options.enable_streaming = false;
    chunk_options.streaming_config = None;
    // A streaming request runs sequentially: the outer plan was already downgraded for that
    // reason, and leaving `enable_parallel` set here made each chunk run with the parallel
    // scheduler, so the run log said Sequential and the orchestrator said Parallel. Clearing
    // `parallel_config` too matters: `requested_scheduler` also selects parallel when the config
    // is enabled and a group is large enough, so `enable_parallel = false` alone left the chunk
    // plans parallel.
    chunk_options.enable_parallel = false;
    chunk_options.parallel_config = None;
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
    preflight_pipeline_with_options_and_facts(pipeline, input_data_provided, options, facts)
}

/// Functional core: preflight with caller-supplied options, facts, and input authority.
///
/// `input_data_provided` must match whether execution will receive a supplied DataFrame.
pub fn preflight_pipeline_with_options_and_facts(
    pipeline: &mut Pipeline,
    input_data_provided: bool,
    options: ExecutionOptions,
    facts: planner::ExecutionFacts,
) -> Result<PipelinePreflightResult, ExecutorError> {
    let validated = validate_execution_pipeline(pipeline)?;
    let plan = planner::build_execution_plan_for_input(
        validated.as_ref(),
        &options,
        &facts,
        input_data_provided,
    )?;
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
                    export_effects: &[],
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

/// Functional-core entry point: execute with a caller-supplied timestamp and return a receipt on failure, including already-published effects.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "failure receipt entrypoint is covered by replay and published-effect tests"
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
                export_effects: &[],
            },
        ))
    })?;
    let effects = crate::export_effects::ExportEffectLog::for_pipeline(validated.as_ref());

    execute_validated_pipeline_with_options_phased(
        validated,
        input_data,
        options.clone(),
        facts.clone(),
        effects.clone(),
    )
    .map_err(|phase_error| {
        let details = phase_error.into_details();
        let error = details.error.to_string();
        let failure_pipeline = details
            .pipeline_snapshot
            .as_ref()
            .unwrap_or(&receipt_pipeline);
        let failure_facts = details.facts.as_ref().unwrap_or(&facts);
        let provider_sources =
            provider_receipts::project_provider_source_receipts(&details.provider_receipts);
        let provider_transforms =
            provider_receipts::project_provider_transform_receipts(&details.provider_receipts);
        let provider_sinks =
            provider_receipts::project_provider_sink_receipts(&details.provider_receipts);
        let failure = audit_receipt::build_execution_failure_with_all_provider_receipts(
            audit_receipt::ExecutionFailureInput {
                pipeline: failure_pipeline,
                options: &options,
                facts: failure_facts,
                failed_phase: details.phase,
                error: &error,
                diagnostics: std::slice::from_ref(&error),
                export_effects: &crate::export_effects::ExportEffectLog::observed(&effects),
            },
            &provider_sources,
            &provider_transforms,
            &provider_sinks,
        );
        // Only validation aborts need their findings carried out; other
        // failures keep the receipt-only variant their callers already match.
        if details.phase == "validation" {
            failure_receipt_error_with_report(
                failure,
                failure_pipeline.get_merged_validation_report(),
            )
        } else {
            failure_receipt_error(failure)
        }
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
    materializes_requested_stream: bool,
) -> Result<Option<DataFrame>, ExecutorError> {
    debug_assert!(
        pipeline
            .io
            .input_files()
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

    if !pipeline.io.input_files().is_empty() {
        let default_policy;
        let policy = if let Some(policy) = options.input_load_policy.as_ref() {
            policy
        } else {
            default_policy =
                data_loading::FileLoadPolicy::for_input_files(pipeline.io.input_files());
            &default_policy
        };
        if materializes_requested_stream {
            data_loading::admit_multi_input_file_set(pipeline.io.input_files(), policy)?;
        }
        let columns = data_loading::execution_source_columns(pipeline, options);
        return data_loading::load_input_data_with_columns(pipeline, policy, columns).map(Some);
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

/// Native file sink bounds: the writer defaults, with caller-requested overrides.
///
/// The execution sink admits an output against the requested bounds first; the
/// writer applies its own bounds afterwards, so both must honor the same request.
fn native_file_sink_limits(options: &ExecutionOptions) -> data_format::NativeFileSinkLimits {
    let defaults = data_format::NativeFileSinkLimits::default();
    data_format::NativeFileSinkLimits {
        max_rows: options.max_output_rows.unwrap_or(defaults.max_rows),
        max_estimated_bytes: options
            .max_output_estimated_bytes
            .unwrap_or(defaults.max_estimated_bytes),
        ..defaults
    }
}

/// Streaming file sink bounds: the writer defaults, with caller-requested overrides.
fn streaming_file_sink_limits(
    options: &ExecutionOptions,
) -> crate::streaming::writer::StreamingSinkLimits {
    let defaults = crate::streaming::writer::StreamingSinkLimits::default();
    crate::streaming::writer::StreamingSinkLimits {
        max_rows: options.max_output_rows.unwrap_or(defaults.max_rows),
        max_estimated_bytes: options
            .max_output_estimated_bytes
            .unwrap_or(defaults.max_estimated_bytes),
        ..defaults
    }
}

fn publish_execution_sink_output(
    pipeline: &Pipeline,
    result: &ExecutionResult,
    plan: &planner::ExecutionSinkPlan,
    options: &ExecutionOptions,
) -> Result<
    Option<seaglass_registry_model::ExecutionReceipt>,
    crate::provider_execution::ProviderSinkError,
> {
    match plan.policy {
        planner::SinkPolicy::Memory => Ok(None),
        planner::SinkPolicy::NativeFile => {
            let exported = write_native_output(
                pipeline,
                result,
                plan.allow_overwrite,
                native_file_sink_limits(options),
            )?;
            // The execution receipt is built from this sink plan after publication.
            debug_assert_eq!(
                exported.csv_formula_policy.is_some(),
                plan.format == seaglass_registry_model::SharedSinkFormat::Csv
            );
            Ok(None)
        }
        planner::SinkPolicy::StreamingFile => {
            write_streaming_output(pipeline, result, streaming_file_sink_limits(options))
                .map(|()| None)
                .map_err(Into::into)
        }
        planner::SinkPolicy::ProviderEndpoint => {
            let endpoint = pipeline.io.sink_endpoint().ok_or_else(|| {
                ExecutorError::Configuration("provider sink endpoint is missing".into())
            })?;
            let host = options.provider_host.as_ref().ok_or_else(|| {
                ExecutorError::Configuration("provider sink requires an authorized host".into())
            })?;
            crate::provider_execution::write_sink_with_plan_detailed_with_batch(
                endpoint,
                host,
                &result.output,
                plan,
                provider_stream_batch_rows(options),
            )
            .map(Some)
        }
    }
}

pub(crate) fn provider_stream_batch_rows(options: &ExecutionOptions) -> Option<usize> {
    let config = options.streaming_config.as_ref()?;
    let default_chunk = crate::streaming::StreamingConfig::default().chunk_size;
    if config.enabled || config.chunk_size != default_chunk {
        usize::try_from(config.chunk_size)
            .ok()
            .filter(|&rows| rows > 0)
    } else {
        None
    }
}

fn write_native_output(
    pipeline: &Pipeline,
    result: &ExecutionResult,
    allow_overwrite: bool,
    limits: data_format::NativeFileSinkLimits,
) -> Result<seaglass_platform_core::download::payload::Exported<()>, ExecutorError> {
    debug_assert!(pipeline.io.output_file().is_some());
    let mut output = result.output.as_ref().clone();
    data_format::save_output_with_overwrite(&mut output, pipeline, allow_overwrite, limits)
}

fn write_streaming_output(
    pipeline: &Pipeline,
    result: &ExecutionResult,
    limits: crate::streaming::writer::StreamingSinkLimits,
) -> Result<(), ExecutorError> {
    let mut writer = streaming_writer_for_pipeline(pipeline, limits)?;
    let output_df = result.output.as_ref();
    for chunk in streaming_output_row_chunks(output_df.height(), limits.max_chunk_rows)? {
        let output_chunk = output_df.slice(chunk.offset, chunk.len);
        writer.write_chunk(&output_chunk)?;
    }
    writer.finalize()?;
    Ok(())
}

fn streaming_writer_for_source_bounded_pipeline(
    pipeline: &Pipeline,
    limits: crate::streaming::writer::StreamingSinkLimits,
) -> Result<crate::streaming::writer::StreamingWriter, ExecutorError> {
    if pipeline.io.output_format.as_str() != "parquet" {
        return streaming_writer_for_pipeline(pipeline, limits);
    }
    let output_file = pipeline.io.output_file().ok_or_else(|| {
        ExecutorError::Configuration("No output file specified for streaming mode".to_string())
    })?;
    let output_path = RelativeOutputPath::try_from(output_file)?;
    ensure_output_directory(&output_path)?;
    crate::streaming::writer::StreamingWriter::new_source_bounded_parquet(
        output_path,
        limits,
        pipeline.io.parquet_options.map_or(
            seaglass_kernel::pipeline::config::ParquetCompression::Snappy,
            |options| options.compression,
        ),
    )
}

fn streaming_writer_for_pipeline(
    pipeline: &Pipeline,
    limits: crate::streaming::writer::StreamingSinkLimits,
) -> Result<crate::streaming::writer::StreamingWriter, ExecutorError> {
    let output_file = pipeline.io.output_file().ok_or_else(|| {
        ExecutorError::Configuration("No output file specified for streaming mode".to_string())
    })?;
    let output_path = RelativeOutputPath::try_from(output_file)?;
    let delimiter = if pipeline.io.output_format.as_str() == "csv" {
        data_loading::pipeline_csv_delimiter(&pipeline.io.delimiter)?
    } else {
        b','
    };
    ensure_output_directory(&output_path)?;
    crate::streaming::writer::StreamingWriter::new_native_with_io_options(
        output_path,
        pipeline.io.output_format.as_str(),
        limits,
        delimiter,
        pipeline.io.parquet_options.map_or(
            seaglass_kernel::pipeline::config::ParquetCompression::Snappy,
            |options| options.compression,
        ),
        pipeline.io.excel_sheet_name.as_deref(),
    )
}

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

    // A one-node reapply has no fresh per-run output map: retained branch frames
    // must not be consumed after their source's most recent execution failed.
    if let Some(
        crate::InputSource::Node(source_id) | crate::InputSource::NodeUnmatched(source_id),
    ) = pipeline.pipeline.get(node_n).map(|node| &node.input_source)
    {
        if pipeline.get_node_by_id(source_id).is_some_and(|source| {
            matches!(
                source.execution_state,
                seaglass_types::pipeline::NodeExecutionState::Error(_)
            )
        }) {
            return Err(ExecutorError::NodeDependency(format!(
                "Source node '{source_id}' failed its most recent execution"
            )));
        }
    }

    let input_df = get_node_input_dataframe(pipeline, node_n)?;
    let join_df = {
        let node = pipeline
            .pipeline
            .get(node_n)
            .ok_or_else(|| ExecutorError::NodeDependency("Node not found".to_string()))?;
        if node.has_enabled_join() {
            if let Some(crate::InputSource::NodeUnmatched(join_id)) = &node.join_source {
                if pipeline.get_node_by_id(join_id).is_some_and(|source| {
                    matches!(
                        source.execution_state,
                        seaglass_types::pipeline::NodeExecutionState::Error(_)
                    )
                }) {
                    return Err(ExecutorError::PipelineExecution(format!(
                        "Node '{join_id}' has no split unmatched output for node '{}'",
                        node.name
                    )));
                }
            }
            node_execution::resolve_join_input(pipeline, node, |id| {
                pipeline.get_node_by_id(id).and_then(|source| {
                    if matches!(
                        source.execution_state,
                        seaglass_types::pipeline::NodeExecutionState::Error(_)
                    ) {
                        None
                    } else {
                        source.output_df.clone()
                    }
                })
            })?
        } else {
            None
        }
    };
    // Reapply runs one node at a time. Supply the materialized outputs of
    // SqlQuery's declared table sources just as full pipeline execution does.
    let mut context = crate::lazy_execution::ExecutionContext::new_at(now_utc);
    if let Some(node) = pipeline.pipeline.get(node_n) {
        let mut outputs = std::collections::HashMap::new();
        for transformation in &node.transformations {
            if !transformation.enabled
                || transformation.type_name != seaglass_types::parsed::TransformationType::SqlQuery
            {
                continue;
            }
            if let Some(ids) = seaglass_types::pipeline::transformation::additional_table_node_ids(
                transformation,
                "additional_tables",
            ) {
                for id in ids {
                    if let Some(frame) = pipeline.get_node_by_id(&id).and_then(|source| {
                        // A direct reapply must not register a previous output
                        // from a source whose most recent execution failed.
                        if matches!(
                            source.execution_state,
                            seaglass_types::pipeline::NodeExecutionState::Error(_)
                        ) {
                            None
                        } else {
                            source.output_df.as_ref()
                        }
                    }) {
                        outputs.entry(id).or_insert_with(|| frame.clone());
                    }
                }
            }
        }
        if !outputs.is_empty() {
            context.node_outputs = std::sync::Arc::new(outputs);
        }
    }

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

    let output_df_shared = apply_node_processing(node, input_df, join_df, &context)?;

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
    use seaglass_platform_core::download::payload::CsvFormulaPolicy;
    use seaglass_types::parsed::TransformationType;
    use std::collections::HashMap;

    #[test]
    fn streaming_progress_needs_a_config_that_asks_for_it() {
        let mut options = ExecutionOptions {
            enable_streaming: true,
            ..ExecutionOptions::default()
        };
        assert!(
            !streaming_progress_enabled(&options),
            "no streaming config means no progress reporter"
        );

        options.streaming_config = Some(crate::streaming::StreamingConfig {
            show_progress: false,
            ..crate::streaming::StreamingConfig::default()
        });
        assert!(!streaming_progress_enabled(&options));

        if let Some(config) = options.streaming_config.as_mut() {
            config.show_progress = true;
        }
        assert!(streaming_progress_enabled(&options));
    }

    #[test]
    fn streaming_chunks_run_without_streaming_cache_or_parallel() {
        // Each chunk is loaded whole, so it cannot stream or use the external cache; a
        // streaming request is sequential, and leaving `enable_parallel` set made the chunk
        // plan parallel while the outer plan's log said Sequential.
        let mut options = ExecutionOptions {
            enable_streaming: true,
            enable_cache: true,
            track_memory: true,
            enable_parallel: true,
            execution_facts: Some(planner::ExecutionFacts::default()),
            ..ExecutionOptions::default()
        };
        options.streaming_config = Some(options.effective_streaming_config().into_owned());

        let chunk = source_bounded_chunk_options(&options);

        assert!(!chunk.enable_streaming);
        assert!(chunk.streaming_config.is_none());
        assert!(!chunk.enable_cache);
        assert!(!chunk.track_memory);
        assert!(!chunk.enable_parallel);
        assert!(chunk.execution_facts.is_none());
    }

    #[test]
    fn provider_sink_audit_fact_uses_published_digest_not_submitted_digest() {
        use seaglass_registry_model::{CacheDecision, ExecutionMode, ExecutionReceiptStatus};
        let mut receipt = seaglass_registry_model::ExecutionReceipt {
            provider: "host".into(),
            provider_version: "1".into(),
            abi_version: "1".into(),
            operation: "write".into(),
            mode: ExecutionMode::SinkWrite,
            product_kind: None,
            artifact_fingerprint: None,
            manifest_fingerprint: None,
            policy_fingerprint: None,
            runtime_budget_identity: None,
            adapter_fingerprint: None,
            params_hash: "params".into(),
            input_schema_hash: None,
            input_data_hash: Some("submitted".into()),
            plan_hash: None,
            runner_hash: None,
            output_schema_hash: None,
            output_data_hash: Some("published".into()),
            capabilities_used: Vec::new(),
            cache_decision: CacheDecision::Bypassed,
            cache_denial_reason: None,
            endpoint_ref: None,
            credential_ref_hash: None,
            idempotency_key: None,
            transaction_ref: None,
            status: ExecutionReceiptStatus::Succeeded,
            diagnostics: Vec::new(),
            provenance_edges: Vec::new(),
        };
        let fact = provider_artifact_fact(&receipt, planner::FileArtifactDirection::Sink);
        assert_eq!(fact.digest_hex.as_deref(), Some("published"));
        receipt.params_hash = "another-destination".into();
        let other = provider_artifact_fact(&receipt, planner::FileArtifactDirection::Sink);
        assert_ne!(fact.artifact_identity, other.artifact_identity);
    }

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

    #[test]
    fn reapply_rejects_failed_primary_branches_without_hiding_missing_branch_errors() {
        use seaglass_types::pipeline::{Node, NodeExecutionState};

        let source_id: seaglass_kernel::pipeline::NodeId =
            ("source").try_into().expect("valid source ID");
        let timestamp = Utc.with_ymd_and_hms(2026, 4, 10, 0, 0, 0).unwrap();
        for unmatched in [false, true] {
            let mut source = Node::new(source_id.clone(), "Source");
            let retained =
                std::sync::Arc::new(df!("name" => &["stale"]).expect("retained source rows"));
            let mut consumer = Node::new(
                ("consumer").try_into().expect("valid consumer ID"),
                "Consumer",
            );
            consumer.input_source = if unmatched {
                crate::InputSource::NodeUnmatched(source_id.clone())
            } else {
                crate::InputSource::Node(source_id.clone())
            };
            let mut pipeline = Pipeline::with_nodes(vec![source.clone(), consumer.clone()]);

            // A missing source and a present source without this branch still
            // report the resolver's original, distinct dependency errors.
            pipeline.pipeline[1].input_source = if unmatched {
                crate::InputSource::NodeUnmatched(("absent").try_into().expect("valid absent ID"))
            } else {
                crate::InputSource::Node(("absent").try_into().expect("valid absent ID"))
            };
            let missing = reapply_node_transformations_at(&mut pipeline, 1, timestamp)
                .expect_err("missing source must remain an error");
            assert!(matches!(
                missing,
                ExecutorError::NodeDependency(message) if message == "Source node not found"
            ));
            pipeline.pipeline[1].input_source = consumer.input_source.clone();
            let no_branch = reapply_node_transformations_at(&mut pipeline, 1, timestamp)
                .expect_err("missing branch must remain an error");
            let expected = if unmatched {
                "Source node has no split unmatched output"
            } else {
                "Source node has no output"
            };
            assert!(matches!(
                no_branch,
                ExecutorError::NodeDependency(message) if message == expected
            ));

            source.execution_state = NodeExecutionState::Error("most recent run failed".into());
            source.output_df = Some(retained.clone());
            source.split_unmatched_df = Some(retained);
            pipeline.pipeline[0] = source;
            let failed = reapply_node_transformations_at(&mut pipeline, 1, timestamp)
                .expect_err("failed source must not supply retained branch rows");
            assert!(matches!(
                failed,
                ExecutorError::NodeDependency(message) if message.contains("Source node 'source' failed")
            ));
            assert!(pipeline.pipeline[1].output_df.is_none());
        }
    }

    fn sql_now_pipeline() -> Pipeline {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new(("sql_now").try_into().expect("valid fixture ID"), "SQL now");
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

        assert_eq!(first, replay);
        assert_eq!(
            first.schema_version,
            audit_receipt::EXECUTION_RECEIPT_SCHEMA_VERSION
        );
        assert_eq!(
            first.output_digest.algorithm,
            audit_receipt::AUDIT_DIGEST_ALGORITHM
        );
        assert_eq!(first.output_digest.hex.len(), BLAKE3_HEX_LEN);
        assert_eq!(first.nodes.len(), 1);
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

        assert_eq!(first.execution_timestamp, replay.execution_timestamp);
        assert_eq!(
            first.options.require_explicit_execution_timestamp,
            replay.options.require_explicit_execution_timestamp
        );
        assert!(first.options.require_explicit_execution_timestamp);
        assert!(!compatibility.options.require_explicit_execution_timestamp);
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
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(vec![input_path
            .to_string_lossy()
            .to_string()]);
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
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(vec![input_path
            .to_string_lossy()
            .to_string()]);
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
        pipeline.io.output =
            seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path.clone());
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;

        let result =
            execute_pipeline_with_options(&mut pipeline, None, ExecutionOptions::default())
                .expect("file-backed pipeline should execute");

        assert_eq!(
            result.receipt.plan.csv_formula_policy,
            Some(CsvFormulaPolicy::Escape)
        );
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
    fn csv_export_effect_records_published_policy_with_non_csv_primary_sink() {
        let dir = execution_sink_temp_dir();
        let (csv_path, csv_relative) = relative_execution_output(&dir, "effect.csv");
        let (json_path, json_relative) = relative_execution_output(&dir, "effect.json");
        let (primary_path, primary_relative) = relative_execution_output(&dir, "primary.parquet");
        let run = || {
            let mut pipeline = passthrough_pipeline();
            pipeline.io.output =
                seaglass_kernel::pipeline::OutputEndpoint::File(primary_relative.clone());
            pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
            for (format, relative) in [("csv", &csv_relative), ("json", &json_relative)] {
                let mut params = HashMap::from([
                    ("output_path".to_string(), relative.clone()),
                    ("format".to_string(), format.to_string()),
                ]);
                if format == "csv" {
                    params.insert("csv_delimiter".to_string(), "comma".to_string());
                }
                pipeline.pipeline[0].transformations.push(Transformation {
                    type_name: TransformationType::Export,
                    enabled: true,
                    params: Some(params),
                    ..Default::default()
                });
            }
            execute_pipeline_with_options(
                &mut pipeline,
                Some(df!("text" => ["=SUM(1,2)", "-command"], "count" => [-7_i64, 2]).unwrap()),
                ExecutionOptions {
                    execution_timestamp: Some(fixed_replay_timestamp()),
                    ..Default::default()
                },
            )
            .expect("export effects and primary sink should publish")
            .receipt
        };
        let first = run();
        let rows: Vec<_> = csv::Reader::from_path(&csv_path)
            .unwrap()
            .records()
            .map(|row| row.unwrap())
            .collect();
        assert_eq!(rows[0].get(0), Some("'=SUM(1,2)"));
        assert_eq!(rows[0].get(1), Some("-7"));
        assert_eq!(rows[1].get(0), Some("'-command"));
        assert_eq!(first.plan.csv_formula_policy, None);
        assert_eq!(first.export_effects.len(), 2);
        assert_eq!(first.export_effects[0].format, "csv");
        assert_eq!(
            first.export_effects[0].csv_formula_policy,
            Some(CsvFormulaPolicy::Escape)
        );
        assert_eq!(first.export_effects[0].node_index, 0);
        assert_eq!(first.export_effects[0].transformation_index, 0);
        assert_eq!(first.export_effects[1].format, "json");
        assert_eq!(first.export_effects[1].csv_formula_policy, None);
        assert_eq!(first.export_effects[1].transformation_index, 1);
        assert!(json_path.exists());
        assert!(primary_path.exists());
        let serialized = serde_json::to_value(&first).expect("receipt JSON");
        assert_eq!(
            serialized["export_effects"][0]["csv_formula_policy"],
            "escape"
        );
        std::fs::remove_file(csv_path).unwrap();
        std::fs::remove_file(json_path).unwrap();
        std::fs::remove_file(primary_path).unwrap();
        let replay = run();
        assert_eq!(first.run_id, replay.run_id);
        assert_eq!(first, replay);
    }

    #[test]
    fn failed_export_does_not_erase_prior_published_effect_or_claim_rollback() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_path) =
            relative_execution_output(&dir, "published-before-error.csv");
        let mut pipeline = passthrough_pipeline();
        for _ in 0..2 {
            pipeline.pipeline[0].transformations.push(Transformation {
                type_name: TransformationType::Export,
                enabled: true,
                params: Some(HashMap::from([
                    ("output_path".to_string(), relative_path.clone()),
                    ("format".to_string(), "csv".to_string()),
                    ("csv_delimiter".to_string(), "comma".to_string()),
                ])),
                ..Default::default()
            });
        }
        let failure = execute_pipeline_with_failure_receipt(
            &mut pipeline,
            Some(df!("text" => ["=SUM(1,2)"]).unwrap()),
            ExecutionOptions {
                execution_timestamp: Some(fixed_replay_timestamp()),
                ..Default::default()
            },
        )
        .expect_err("second export must reject overwrite");
        let ExecutionFailureReceiptError::Failure(failure) = failure else {
            panic!("execution failure should include an audit receipt");
        };
        assert!(
            output_path.exists(),
            "first export publication cannot be rolled back"
        );
        assert_eq!(failure.receipt.failed_phase, "execution");
        assert_eq!(failure.receipt.export_effects.len(), 1);
        assert_eq!(failure.receipt.export_effects[0].transformation_index, 0);
        assert_eq!(
            failure.receipt.export_effects[0].csv_formula_policy,
            Some(CsvFormulaPolicy::Escape)
        );
    }

    #[test]
    fn configured_but_disabled_csv_export_is_not_a_published_effect() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_path) = relative_execution_output(&dir, "disabled.csv");
        let mut pipeline = passthrough_pipeline();
        pipeline.pipeline[0].transformations.push(Transformation {
            type_name: TransformationType::Export,
            enabled: false,
            params: Some(HashMap::from([
                ("output_path".to_string(), relative_path),
                ("format".to_string(), "csv".to_string()),
                ("csv_delimiter".to_string(), "comma".to_string()),
            ])),
            ..Default::default()
        });
        let result = execute_pipeline_with_options(
            &mut pipeline,
            Some(df!("text" => ["=SUM(1,2)"]).unwrap()),
            ExecutionOptions {
                execution_timestamp: Some(fixed_replay_timestamp()),
                ..Default::default()
            },
        )
        .expect("disabled export should not run");
        assert!(!output_path.exists());
        assert!(result.receipt.export_effects.is_empty());
        assert_eq!(result.receipt.plan.csv_formula_policy, None);
    }

    #[test]
    fn csv_sink_receipt_policy_and_run_identity_replay_with_fixed_inputs() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output_path) = relative_execution_output(&dir, "replay.csv");
        let run = || {
            let mut pipeline = passthrough_pipeline();
            pipeline.io.output =
                seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path.clone());
            pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
            execute_pipeline_with_options(
                &mut pipeline,
                Some(df!("value" => ["=SUM(1,2)", "plain"]).expect("input frame")),
                ExecutionOptions {
                    execution_timestamp: Some(fixed_replay_timestamp()),
                    ..ExecutionOptions::default()
                },
            )
            .expect("CSV sink should execute")
            .receipt
        };
        let first = run();
        let published = std::fs::read_to_string(&output_path).expect("published CSV");
        let decoded = csv::Reader::from_reader(published.as_bytes())
            .records()
            .next()
            .expect("CSV result row")
            .expect("decode CSV result");
        assert_eq!(decoded.get(0), Some("'=SUM(1,2)"));
        assert_eq!(
            first.plan.csv_formula_policy,
            Some(CsvFormulaPolicy::Escape)
        );
        let serialized_plan = serde_json::to_value(&first.plan).expect("serialize receipt plan");
        assert_eq!(serialized_plan["csv_formula_policy"], "escape");
        let decoded_plan: audit_receipt::ExecutionPlanReceipt =
            serde_json::from_value(serialized_plan).expect("decode receipt plan");
        assert_eq!(decoded_plan, first.plan);
        std::fs::remove_file(&output_path).expect("remove first replay output");
        let replay = run();
        assert_eq!(first.run_id, replay.run_id);
        assert_eq!(first, replay);
    }

    #[test]
    fn csv_source_matches_eager_header_and_malformed_boundaries() {
        for (content, has_header) in [("name,value\n", true), ("1,alice\n2,bob\n", false)] {
            let eager = data_loading::load_csv_from_bytes(content.as_bytes(), has_header)
                .expect("supported CSV should parse eagerly");
            let mut source = SourceBoundedCsvSource::from_reader(
                std::io::Cursor::new(content.as_bytes()),
                has_header,
                b',',
                1,
            )
            .expect("same CSV should open incrementally");
            let mut rows = 0;
            while let Some(chunk) = source.next_chunk().expect("bounded CSV chunk should parse") {
                assert_eq!(chunk.schema(), eager.schema());
                rows += chunk.height();
            }
            assert_eq!(rows, eager.height());
        }
        for (content, has_header) in [("", false), ("name,value\nalice,1,unexpected\n", true)] {
            assert!(
                data_loading::load_csv_from_bytes(content.as_bytes(), has_header).is_err(),
                "eager should reject malformed/empty CSV"
            );
            let bounded = SourceBoundedCsvSource::from_reader(
                std::io::Cursor::new(content.as_bytes()),
                has_header,
                b',',
                1,
            );
            assert!(
                bounded.is_err(),
                "bounded source should reject the same CSV"
            );
        }
    }

    #[test]
    fn csv_source_reads_input_once_across_many_chunks_with_stable_schema() {
        struct CountingReader<R> {
            input: R,
            bytes_read: std::sync::Arc<std::sync::atomic::AtomicUsize>,
        }
        impl<R: std::io::Read> std::io::Read for CountingReader<R> {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                let count = self.input.read(buffer)?;
                self.bytes_read
                    .fetch_add(count, std::sync::atomic::Ordering::Relaxed);
                Ok(count)
            }
        }
        let mut input = String::from("value,note\n");
        for index in 0..2_000 {
            input.push_str(&format!("{index},row-{index}\n"));
        }
        let bytes_read = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut source = SourceBoundedCsvSource::from_reader(
            CountingReader {
                input: std::io::Cursor::new(input.as_bytes()),
                bytes_read: std::sync::Arc::clone(&bytes_read),
            },
            true,
            b',',
            7,
        )
        .expect("bounded CSV source should open");
        let mut rows = 0;
        let mut chunks = 0;
        while let Some(frame) = source.next_chunk().expect("CSV chunk should parse") {
            assert_eq!(
                frame.column("value").expect("stable column").dtype(),
                &polars::prelude::DataType::Int64
            );
            rows += frame.height();
            chunks += 1;
        }
        assert_eq!(rows, 2_000);
        assert!(chunks > 200);
        assert_eq!(
            bytes_read.load(std::sync::atomic::Ordering::Relaxed),
            input.len(),
            "source must not reopen or reread prefixes per chunk"
        );
    }

    #[test]
    fn csv_source_keeps_crlf_pair_when_read_block_ends_between_them() {
        const SAMPLE_ROWS: usize = CSV_SOURCE_SCHEMA_SAMPLE_RECORDS;
        // After the header and the schema sample, one long record's `\r` is
        // the last byte of the first read block; its `\n` only arrives with
        // the next refill, while chunking (not schema sampling) is scanning.
        let mut input = String::from("value\r\n");
        input.push_str(&"a\r\n".repeat(SAMPLE_ROWS));
        let long_len = CSV_SOURCE_READ_BLOCK_BYTES - input.len() - 1;
        input.push_str(&"x".repeat(long_len));
        input.push_str("\r\nz\r\n");
        assert_eq!(input.as_bytes()[CSV_SOURCE_READ_BLOCK_BYTES - 1], b'\r');
        let mut source = SourceBoundedCsvSource::from_reader(
            std::io::Cursor::new(input.into_bytes()),
            true,
            b',',
            1,
        )
        .expect("bounded CSV source should open");
        let mut lengths = Vec::new();
        while let Some(frame) = source.next_chunk().expect("CSV chunk should parse") {
            let column = frame.column("value").expect("value column");
            let values = column.str().expect("string column");
            lengths.extend(values.iter().map(|value| value.map(str::len)));
        }
        assert_eq!(
            lengths.len(),
            SAMPLE_ROWS + 2,
            "a split CRLF must not add an empty row"
        );
        assert_eq!(lengths[SAMPLE_ROWS..], [Some(long_len), Some(1)]);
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
    fn prepared_csv_stage_preserves_new_destination_on_receipt_failure() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output_path) = relative_execution_output(&dir, "sentinel.csv");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path);
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
        pipeline.io.delimiter = ",".to_string();
        let mut writer = streaming_writer_for_pipeline(&pipeline, Default::default())
            .expect("CSV writer should open");
        let chunk = df!("value" => [1_i64]).expect("chunk fixture");
        writer.write_chunk(&chunk).expect("CSV chunk should stage");
        let prepared = writer
            .prepare_source_bounded()
            .expect("CSV stage should flush without publishing");
        let stage_path = prepared
            .staged_path()
            .expect("prepared CSV retains its stage")
            .to_path_buf();
        assert!(stage_path.exists());
        assert!(!output_path.exists(), "preparation must not publish output");
        std::fs::write(&output_path, b"sentinel\n").expect("seed destination after preparation");

        let options = ExecutionOptions::default();
        let facts = planner::ExecutionFacts::default();
        let plan = planner::build_execution_plan(&pipeline, &options, &facts)
            .expect("receipt planning should succeed");
        let receipt_error =
            audit_receipt::build_execution_receipt(audit_receipt::ExecutionReceiptInput {
                pipeline: &pipeline,
                final_output: &SharedDataFrame::from(DataFrame::empty()),
                options: &options,
                facts: &facts,
                plan: &plan,
                cache: audit_receipt::CacheAuditSummary { hits: 0, misses: 0 },
                diagnostics: &[],
                digest_memo: &frame_digest::FrameDigestMemo::new(),
                streamed_output_digest: None,
                export_effects: &[],
                rejected_rows: &[],
            })
            .expect_err("missing semantic timestamp must reject receipt before commit");
        assert!(matches!(
            receipt_error,
            audit_receipt::AuditReceiptError::MissingExecutionTimestamp
        ));
        drop(prepared);
        assert_eq!(
            std::fs::read(&output_path).expect("sentinel stays readable"),
            b"sentinel\n"
        );
        assert!(!stage_path.exists(), "receipt failure left a CSV stage");
    }

    #[test]
    fn prepared_csv_commit_rejects_new_destination_without_clobbering_it() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output_path) = relative_execution_output(&dir, "race.csv");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path);
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
        pipeline.io.delimiter = ",".to_string();
        let mut writer = streaming_writer_for_pipeline(&pipeline, Default::default())
            .expect("CSV writer should open");
        writer
            .write_chunk(&df!("value" => [1_i64]).expect("chunk fixture"))
            .expect("CSV chunk should stage");
        let prepared = writer
            .prepare_source_bounded()
            .expect("CSV stage should flush without publishing");
        let stage_path = prepared
            .staged_path()
            .expect("prepared CSV retains its stage")
            .to_path_buf();
        std::fs::write(&output_path, b"sentinel\n").expect("simulate concurrent sink creation");
        let error = prepared
            .commit()
            .expect_err("commit must not replace a destination created after preparation");
        assert!(matches!(error, ExecutorError::OutputPathRejected { .. }));
        assert_eq!(
            std::fs::read(&output_path).expect("sentinel stays readable"),
            b"sentinel\n"
        );
        assert!(!stage_path.exists(), "failed commit left a CSV stage");
    }

    #[test]
    fn prepared_parquet_commit_rejects_new_destination_without_clobbering_it() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output) = relative_execution_output(&dir, "race.parquet");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output);
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
        let mut writer =
            streaming_writer_for_source_bounded_pipeline(&pipeline, Default::default())
                .expect("Parquet writer");
        writer
            .write_chunk(&df!("value" => [1_i64]).unwrap())
            .expect("stage Parquet row group");
        let prepared = writer
            .prepare_source_bounded()
            .expect("finish and sync Parquet footer");
        let stage_path = prepared.staged_path().expect("stage path").to_path_buf();
        assert!(!output_path.exists(), "preparation must not publish");
        std::fs::write(&output_path, b"sentinel\n").expect("simulate concurrent destination");
        assert!(matches!(
            prepared.commit(),
            Err(ExecutorError::OutputPathRejected { .. })
        ));
        assert_eq!(std::fs::read(&output_path).unwrap(), b"sentinel\n");
        assert!(
            !stage_path.exists(),
            "failed commit must clean the staged Parquet file"
        );
    }

    #[test]
    fn source_bounded_parquet_schema_mismatch_cleans_staged_output() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output) = relative_execution_output(&dir, "schema.parquet");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output);
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
        let mut writer =
            streaming_writer_for_source_bounded_pipeline(&pipeline, Default::default())
                .expect("Parquet writer");
        writer
            .write_chunk(&df!("value" => [1_i64]).unwrap())
            .expect("first schema");
        let error = writer
            .write_chunk(&df!("other" => [2_i64]).unwrap())
            .expect_err("inconsistent chunk schema must reject");
        assert!(error.to_string().contains("same schema"));
        drop(writer);
        assert!(!output_path.exists());
        assert!(std::fs::read_dir(dir.path()).unwrap().all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("streaming-tmp")
        }));
    }

    fn write_parquet_groups(path: &Path, groups: &[DataFrame]) {
        use polars::prelude::{ParquetCompression, ParquetWriter};
        let file = std::fs::File::create(path).expect("create Parquet input");
        let mut writer = ParquetWriter::new(file)
            .with_compression(ParquetCompression::Snappy)
            .batched(groups.first().expect("Parquet groups").schema())
            .expect("begin Parquet fixture");
        for group in groups {
            writer.write_batch(group).expect("append Parquet row group");
        }
        writer.finish().expect("write Parquet footer");
    }

    #[test]
    fn source_bounded_parquet_empty_input_preserves_schema_and_footer() {
        use polars::prelude::{ParquetCompression, ParquetReader, ParquetWriter, SerReader};
        let dir = execution_sink_temp_dir();
        let input_path = dir.path().join("empty.parquet");
        let file = std::fs::File::create(&input_path).unwrap();
        let writer = ParquetWriter::new(file)
            .with_compression(ParquetCompression::Snappy)
            .batched(df!("age" => Vec::<i64>::new()).unwrap().schema())
            .unwrap();
        writer.finish().expect("empty source footer");
        let (output_path, relative_output) =
            relative_execution_output(&dir, "empty-output.parquet");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(vec![input_path
            .to_string_lossy()
            .into_owned()]);
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output);
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
        let result = execute_pipeline_with_options(
            &mut pipeline,
            None,
            ExecutionOptions {
                enable_streaming: true,
                streaming_config: Some(crate::streaming::StreamingConfig::default()),
                ..Default::default()
            },
        )
        .expect("empty group list should preserve a usable schema");
        assert_eq!(result.receipt.plan.csv_formula_policy, None);
        let output = ParquetReader::new(std::fs::File::open(&output_path).unwrap())
            .finish()
            .expect("published empty Parquet footer");
        assert_eq!(output.height(), 0);
        assert_eq!(
            output.column("age").unwrap().dtype(),
            &polars::prelude::DataType::Int64
        );
        let ExecutionOutputContract::SourceBoundedFileSink(summary) = result.output_contract else {
            panic!("empty Parquet must retain bounded result contract");
        };
        assert_eq!(summary.row_count, 0);
    }

    #[test]
    fn source_bounded_parquet_publishes_all_groups_with_exact_receipt() {
        use polars::prelude::{ParquetReader, SerReader};
        let dir = execution_sink_temp_dir();
        let input_path = dir.path().join("source.parquet");
        let groups = [
            df!("age" => [1_i64, 2], "label" => ["one", "two"]).unwrap(),
            df!("age" => [3_i64, 4], "label" => ["three", "four"]).unwrap(),
            df!("age" => [5_i64, 6], "label" => ["five", "six"]).unwrap(),
        ];
        write_parquet_groups(&input_path, &groups);
        let (output_path, relative_output) = relative_execution_output(&dir, "bounded.parquet");
        let mut pipeline = passthrough_pipeline();
        pipeline.pipeline[0]
            .validations
            .push(seaglass_types::pipeline::Validation::new(
                "age threshold",
                "age > 2",
                "age below threshold",
            ));
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(vec![input_path
            .to_string_lossy()
            .into_owned()]);
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output);
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
        pipeline.io.parquet_options = Some(seaglass_types::pipeline::config::ParquetOptions {
            compression: seaglass_kernel::pipeline::config::ParquetCompression::Uncompressed,
        });
        let options = ExecutionOptions {
            enable_streaming: true,
            streaming_config: Some(crate::streaming::StreamingConfig {
                chunk_size: 2,
                ..Default::default()
            }),
            input_load_policy: Some(data_loading::FileLoadPolicy::new(
                vec![dir.path().to_path_buf()],
                1,
            )),
            ..Default::default()
        };
        let result = execute_pipeline_with_options(&mut pipeline, None, options)
            .expect("Parquet groups should stream without whole-file byte admission");
        let mut published = ParquetReader::new(std::fs::File::open(&output_path).unwrap());
        let metadata = published.get_metadata().expect("finished Parquet footer");
        assert_eq!(metadata.row_groups.len(), 3);
        for group in &metadata.row_groups {
            for column in group.parquet_columns() {
                assert_eq!(
                    column.compression(),
                    polars_parquet::parquet::compression::Compression::Uncompressed
                );
            }
        }
        let output = published.finish().expect("published Parquet should decode");
        assert_eq!(output.height(), 6);
        assert_eq!(
            output
                .column("age")
                .unwrap()
                .i64()
                .unwrap()
                .into_no_null_iter()
                .collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5, 6]
        );
        assert_eq!(
            (0..output.height())
                .map(|index| output.column("label").unwrap().str().unwrap().get(index))
                .collect::<Vec<_>>(),
            vec![
                Some("one"),
                Some("two"),
                Some("three"),
                Some("four"),
                Some("five"),
                Some("six")
            ]
        );
        assert_eq!(output.schema(), groups[0].schema());
        assert_eq!(result.output.height(), 0);
        let ExecutionOutputContract::SourceBoundedFileSink(summary) = &result.output_contract
        else {
            panic!("Parquet sink should return bounded artifact summary");
        };
        assert_eq!((summary.row_count, summary.chunk_count), (6, 3));
        assert_eq!(result.receipt.plan.streaming_mode, "source_bounded");
        assert_eq!(
            result.decision_report.plan.streaming_mode.mode,
            StreamingModeCode::SourceBounded
        );
        assert_eq!(result.receipt.nodes[0].validation_warning_count, 2);
        assert_eq!(
            pipeline.pipeline[0]
                .validation_report
                .as_ref()
                .unwrap()
                .issue_counts()
                .warnings,
            2
        );
        let sink = result
            .receipt
            .facts
            .file_artifacts
            .iter()
            .find(|artifact| artifact.direction == "sink")
            .expect("sink receipt");
        assert_eq!(sink.format, "parquet");
        assert_eq!(
            sink.digest.as_ref().map(|digest| digest.hex.as_str()),
            Some(
                blake3::hash(&std::fs::read(&output_path).unwrap())
                    .to_hex()
                    .as_str()
            )
        );
    }

    #[test]
    fn source_bounded_parquet_rejects_late_validation_and_discards_stage() {
        let dir = execution_sink_temp_dir();
        let input_path = dir.path().join("validation.parquet");
        write_parquet_groups(
            &input_path,
            &[
                df!("age" => [1_i64, 2]).unwrap(),
                df!("age" => [3_i64, -1]).unwrap(),
            ],
        );
        let (output_path, relative_output) = relative_execution_output(&dir, "rejected.parquet");
        let mut pipeline = passthrough_pipeline();
        pipeline.pipeline[0].validations.push(
            seaglass_types::pipeline::Validation::new(
                "positive",
                "age > 0",
                "age must be positive",
            )
            .with_mode(seaglass_types::validation::ValidationMode::Fail),
        );
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(vec![input_path
            .to_string_lossy()
            .into_owned()]);
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output);
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
        let failure = execute_pipeline_with_failure_receipt(
            &mut pipeline,
            None,
            ExecutionOptions {
                enable_streaming: true,
                streaming_config: Some(crate::streaming::StreamingConfig {
                    chunk_size: 2,
                    ..Default::default()
                }),
                execution_timestamp: Some(fixed_replay_timestamp()),
                ..Default::default()
            },
        )
        .expect_err("later group must fail validation before publication");
        let (failure, report) = match failure {
            ExecutionFailureReceiptError::FailureWithValidationReport(failure, report) => {
                (failure, report)
            }
            other => panic!("validation should produce a failure receipt with findings: {other:?}"),
        };
        assert_eq!(failure.receipt.failed_phase, "validation");
        assert_eq!(report.issue_counts().errors, 1);
        assert!(!output_path.exists());
        assert!(std::fs::read_dir(dir.path()).unwrap().all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("streaming-tmp")
        }));
    }

    #[test]
    fn source_bounded_parquet_rejects_oversized_later_group_before_decode() {
        let dir = execution_sink_temp_dir();
        let input_path = dir.path().join("too-many-rows.parquet");
        write_parquet_groups(
            &input_path,
            &[
                df!("age" => [1_i64]).unwrap(),
                df!("age" => [2_i64, 3]).unwrap(),
            ],
        );
        let (output_path, relative_output) =
            relative_execution_output(&dir, "not-published.parquet");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(vec![input_path
            .to_string_lossy()
            .into_owned()]);
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output);
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
        let failure = execute_pipeline_with_failure_receipt(
            &mut pipeline,
            None,
            ExecutionOptions {
                enable_streaming: true,
                streaming_config: Some(crate::streaming::StreamingConfig {
                    chunk_size: 1,
                    ..Default::default()
                }),
                execution_timestamp: Some(fixed_replay_timestamp()),
                ..Default::default()
            },
        )
        .expect_err("row-group admission must reject oversized second group");
        let ExecutionFailureReceiptError::Failure(failure) = failure else {
            panic!("row-group admission should produce failure receipt");
        };
        assert_eq!(failure.receipt.failed_phase, "streaming_source");
        assert!(!output_path.exists());
        assert!(std::fs::read_dir(dir.path()).unwrap().all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("streaming-tmp")
        }));
    }

    #[test]
    fn source_bounded_parquet_rejects_uncompressed_group_before_decode() {
        let dir = execution_sink_temp_dir();
        let input_path = dir.path().join("expanded.parquet");
        let large = "x".repeat(1_100_000);
        write_parquet_groups(
            &input_path,
            &[
                df!("payload" => ["small"]).unwrap(),
                df!("payload" => [large.as_str()]).unwrap(),
            ],
        );
        let (output_path, relative_output) =
            relative_execution_output(&dir, "not-published.parquet");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(vec![input_path
            .to_string_lossy()
            .into_owned()]);
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output);
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
        let failure = execute_pipeline_with_failure_receipt(
            &mut pipeline,
            None,
            ExecutionOptions {
                enable_streaming: true,
                streaming_config: Some(crate::streaming::StreamingConfig {
                    chunk_size: 1,
                    max_chunk_memory_mb: 1,
                    ..Default::default()
                }),
                execution_timestamp: Some(fixed_replay_timestamp()),
                ..Default::default()
            },
        )
        .expect_err("compressed small but expanded oversized group must fail before decoding");
        let ExecutionFailureReceiptError::Failure(failure) = failure else {
            panic!("byte admission should return a failure receipt");
        };
        assert_eq!(failure.receipt.failed_phase, "streaming_source");
        assert!(
            failure.error.contains("limit 1048576 bytes"),
            "{}",
            failure.error
        );
        assert!(!output_path.exists());
        assert!(std::fs::read_dir(dir.path()).unwrap().all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("streaming-tmp")
        }));
    }

    #[test]
    fn source_bounded_streaming_csv_avoids_eager_whole_file_loader() {
        const SOURCE_BOUNDED_CHUNK_SIZE: u32 = 2;
        const EAGER_READ_LIMIT_BYTES: u64 = 1;
        const EXPECTED_ROW_COUNT: u64 = 4;
        const EXPECTED_CHUNK_COUNT: u64 = 2;
        let dir = execution_sink_temp_dir();
        let input_path = dir.path().join("input.csv");
        std::fs::write(&input_path, "value\nok\n\"=SUM(1,2)\"\n+calc\nsafe\n")
            .expect("seed source csv");
        let (output_path, relative_output_path) = relative_execution_output(&dir, "bounded.csv");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(vec![input_path
            .to_string_lossy()
            .to_string()]);
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path);
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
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
        let csv_values = csv::Reader::from_path(&output_path)
            .expect("read published CSV")
            .records()
            .map(|row| {
                row.expect("decode CSV row")
                    .get(0)
                    .expect("value cell")
                    .to_string()
            })
            .collect::<Vec<_>>();
        assert_eq!(csv_values, ["ok", "'=SUM(1,2)", "'+calc", "safe"]);
        assert_eq!(
            result.receipt.plan.csv_formula_policy,
            Some(CsvFormulaPolicy::Escape)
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
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(vec![input_path
            .to_string_lossy()
            .to_string()]);
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path);
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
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
        pipeline.io.output =
            seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path.clone());
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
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
            result.receipt.plan.csv_formula_policy,
            Some(CsvFormulaPolicy::Escape)
        );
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
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path);
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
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
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path);
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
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
        pipeline.io.input =
            seaglass_kernel::pipeline::InputEndpoint::Files(
                vec!["/does/not/exist.csv".to_string()],
            );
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

        let result =
            preflight_pipeline_with_options_and_facts(&mut pipeline, false, options, facts)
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
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
        pipeline.io.output =
            seaglass_kernel::pipeline::OutputEndpoint::File(DENIED_OUTPUT_PATH.to_string());
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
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

    #[test]
    fn url_file_artifact_identity_is_hash_only() {
        // `https://host/data.csv` parses as a relative path, so it was published verbatim and
        // the receipt's redaction guard then failed the run with
        // "audit receipt contains non-redacted material: raw URL is present".
        let identity = receipt_safe_file_artifact_identity("https://example.invalid/data.csv");

        assert!(identity.starts_with("blake3:"), "{identity}");
        assert!(!identity.contains("://"), "{identity}");
        assert_eq!(identity.len(), "blake3:".len() + BLAKE3_HEX_LEN);
    }

    #[test]
    fn windows_style_file_artifact_identity_is_hash_only() {
        // A Linux file literally named `C:/x.csv` is relative but the receipt guard reads the
        // drive-letter prefix as an absolute private path.
        let identity = receipt_safe_file_artifact_identity("C:/x.csv");

        assert!(identity.starts_with("blake3:"), "{identity}");
        assert!(!identity.contains("C:"), "{identity}");
        assert_eq!(identity.len(), "blake3:".len() + BLAKE3_HEX_LEN);
    }

    fn passthrough_pipeline() -> Pipeline {
        let mut pipeline = Pipeline::new();
        pipeline.pipeline = vec![Node::new(
            "passthrough".try_into().expect("valid fixture ID"),
            "Passthrough",
        )];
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
        configured_pipeline.io.output =
            seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path);
        configured_pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;

        publish_execution_sink_output(
            &configured_pipeline,
            &result,
            &planner::memory_sink_plan(),
            &ExecutionOptions::default(),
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
    fn default_memory_sink_limit_accepts_half_million_row_numeric_output() {
        const ROW_COUNT: usize = 500_000;
        const ROW_COUNT_I64: i64 = 500_000;
        const COLUMN_COUNT: usize = 10;
        let columns = (0..COLUMN_COUNT)
            .map(|index| {
                let values = (0..ROW_COUNT_I64).collect::<Vec<i64>>();
                Column::new(format!("c{index}").into(), values)
            })
            .collect::<Vec<_>>();
        let frame = DataFrame::new(ROW_COUNT, columns).expect("numeric frame should build");
        let shared_output: SharedDataFrame = frame.into();

        validate_execution_sink_result(ExecutionSinkResultRequest {
            sink: planner::SinkPolicy::Memory,
            output: &shared_output,
            limits: ExecutionSinkLimits::default(),
        })
        .expect("500k x 10 numeric output fits the default memory sink budget");
    }

    #[test]
    fn memory_sink_result_rejects_output_above_row_limit() {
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
                .contains("output row limit exceeded"),
            "expected row limit error, got: {message}"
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
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path);
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;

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
            relative_execution_output(&dir, "unsupported.xls");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path);
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Excel;

        let plan =
            planner::build_execution_sink_plan(&pipeline, planner::SinkPolicy::StreamingFile)
                .expect("streaming sink plan should build");
        assert_eq!(
            seaglass_registry_model::evaluate_shared_sink_policy(&plan.shared_policy_facts())
                .denial_class,
            Some(seaglass_registry_model::SharedSinkDenialClass::UnsupportedFormat),
        );
        let error = validate_execution_sink_policy(ExecutionSinkPolicyRequest {
            pipeline: &pipeline,
            plan: &plan,
            limits: ExecutionSinkLimits::default(),
        })
        .expect_err("legacy .xls must be rejected by the streaming sink before output effects");
        assert!(
            matches!(&error, ExecutorError::UnsupportedFormat(_)),
            "unexpected streaming sink error: {error}"
        );
        assert!(
            error
                .to_string()
                .contains("Legacy .xls streaming sinks are not supported; use .xlsx"),
            "the rejection must name the replacement: {error}"
        );
        assert!(
            !output_path.exists(),
            "unsupported streaming sink format must not create output artifact"
        );

        let (xlsx_path, relative_xlsx_path) = relative_execution_output(&dir, "supported.xlsx");
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_xlsx_path);
        let xlsx_plan =
            planner::build_execution_sink_plan(&pipeline, planner::SinkPolicy::StreamingFile)
                .expect("XLSX streaming sink plan should build");
        validate_execution_sink_policy(ExecutionSinkPolicyRequest {
            pipeline: &pipeline,
            plan: &xlsx_plan,
            limits: ExecutionSinkLimits::default(),
        })
        .expect("native XLSX streaming output must remain supported");
        assert!(
            !xlsx_path.exists(),
            "preflight must not create an XLSX artifact"
        );
    }

    #[test]
    fn streaming_file_sink_policy_preserves_existing_output_without_overwrite() {
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output_path) = relative_execution_output(&dir, "existing.csv");
        std::fs::write(&output_path, "existing\n").expect("seed existing output");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path);
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;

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
            message.contains("streaming sink cannot replace an existing output"),
            "a streaming refusal must not suggest --overwrite, got: {message}"
        );
        let contents = std::fs::read_to_string(&output_path).expect("existing output remains");
        assert_eq!(contents, "existing\n");
    }

    #[test]
    fn a_dry_run_may_plan_a_streaming_sink_over_an_existing_output() {
        // A dry run publishes nothing, so an existing destination must not block planning;
        // only a real streaming run (which cannot replace a file) is refused.
        let dir = execution_sink_temp_dir();
        let (output_path, relative_output_path) = relative_execution_output(&dir, "existing.csv");
        std::fs::write(&output_path, "existing\n").expect("seed existing output");
        let mut pipeline = passthrough_pipeline();
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path);
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;

        let plan = planner::build_execution_sink_plan_with_overwrite(
            &pipeline,
            planner::SinkPolicy::StreamingFile,
            true,
            true,
        )
        .expect("a dry-run streaming sink plan should build");
        assert!(plan.allow_overwrite, "a dry run carries replace authority");
        validate_execution_sink_policy(ExecutionSinkPolicyRequest {
            pipeline: &pipeline,
            plan: &plan,
            limits: ExecutionSinkLimits::default(),
        })
        .expect("a dry run must plan over an existing streaming output");
        assert_eq!(
            std::fs::read_to_string(&output_path).expect("existing output remains"),
            "existing\n",
            "planning a dry run must not touch the file"
        );
    }

    #[test]
    fn chunk_merge_keeps_one_execution_error_warning() {
        // A rule that cannot run reports the same execution error in every chunk; an in-memory
        // run reports it once, and a streamed run used to report it once per chunk.
        let warning = "Validation 'r': Validation execution error: not found: unable to find \
                       column \"nope\". Available columns: [\"id\", \"n\"]"
            .to_string();
        let mut chunk_report = crate::validation::ValidationReport::new();
        chunk_report.warnings.push(warning.clone());
        chunk_report
            .warnings
            .push("Validation 'r' failed at row 3".to_string());
        let mut node = Node::new("a".try_into().expect("valid fixture ID"), "A");
        node.validation_report = Some(chunk_report);
        let mut chunk_pipeline = passthrough_pipeline();
        chunk_pipeline.pipeline = vec![node];
        let mut accumulated = vec![crate::validation::ValidationReport::new()];

        for _ in 0..3 {
            let mut chunk_report = crate::validation::ValidationReport::new();
            chunk_report.warnings.push(warning.clone());
            chunk_report
                .warnings
                .push("Validation 'r' failed at row 3".to_string());
            chunk_pipeline.pipeline[0].validation_report = Some(chunk_report);
            merge_chunk_validation_reports(&mut accumulated, &mut chunk_pipeline);
        }

        let warnings = &accumulated[0].warnings;
        assert_eq!(
            warnings.iter().filter(|entry| *entry == &warning).count(),
            1,
            "{warnings:?}"
        );
        assert_eq!(
            warnings
                .iter()
                .filter(|entry| entry.as_str() == "Validation 'r' failed at row 3")
                .count(),
            3,
            "{warnings:?}"
        );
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
        let mut node = Node::new(
            ("bad").try_into().expect("valid fixture ID"),
            "Invalid dependency",
        );
        node.input_source =
            crate::InputSource::Node("missing".try_into().expect("valid fixture ID"));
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

    #[test]
    fn validation_failure_receipt_redacts_sensitive_dependency_name() {
        let secret = "violet-anvil";
        let mut pipeline = Pipeline::new();
        let mut node = Node::new(
            ("bad").try_into().expect("valid fixture ID"),
            "Invalid dependency",
        );
        node.input_source = crate::InputSource::Node(
            format!("X-API-Key={secret}")
                .try_into()
                .expect("valid fixture ID"),
        );
        pipeline.pipeline.push(node);

        let error = execute_pipeline_with_failure_receipt_at(
            &mut pipeline,
            Some(replay_input()),
            ExecutionOptions::default(),
            ExecutionFacts::default(),
            fixed_replay_timestamp(),
        )
        .expect_err("missing dependency should return a failure receipt");
        let ExecutionFailureReceiptError::Failure(failure) = error else {
            panic!("validation should produce a failure receipt");
        };
        assert_eq!(failure.receipt.failed_phase, "validation");
        let public_json = serde_json::to_string(&failure).expect("failure should serialize");
        assert!(
            !public_json.contains(secret),
            "failure receipt exposed the dependency value"
        );
        assert!(failure.error.contains("redacted"), "{failure:?}");
    }
}
