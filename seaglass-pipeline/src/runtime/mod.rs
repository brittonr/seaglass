//! Embedded headless runtime facade.
//!
//! This module is the supported native host API for executing durable
//! `PipelineSpec` payloads without exposing CLI, web, document, viewmodel, or
//! compute-backend API types. It is an imperative shell over backend-neutral
//! request/result/table types.

// thiserror derives `Self { source }` from a `#[from] source` field declaration; the
// generated initializers trip `redundant_field_names` at the field's span.
#![allow(clippy::redundant_field_names)]

pub mod steel_mapping;
pub mod steel_runtime_adapter;
mod table;

pub use table::{
    RuntimeArrowTable, RuntimeColumn, RuntimeDataType, RuntimeTable, RuntimeTableError,
    RuntimeValue,
};

use crate::executor::data_loading::FileLoadPolicy;
use crate::executor::{
    self, ExecutionDecisionReport, ExecutionFailureReceipt, ExecutionOptions, ExecutionReceipt,
};
use crate::schema::Pipeline;
use crate::validation::ValidationReport;
use crate::{validated_pipeline, validation};
use seaglass_kernel::pipeline::PipelineSpec;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use thiserror::Error;

const STEEL_UNSUPPORTED_POLICY_REASON: &str =
    "Steel scripted transformations require explicit runtime policy opt-in";
const STEEL_TRANSFORMATION_TYPE_NAMES: &[&str] = &[
    "SteelLisp",
    "SteelScript",
    "SteelScriptedTransformation",
    "steel-lisp",
    "steel-script",
    "steel-scripted-transformation",
];

static RUNTIME_BOOTSTRAP: OnceLock<Result<(), String>> = OnceLock::new();

/// Runtime backend selected for one full execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeBackend {
    /// Default Seaglass backend backed by the current executor implementation.
    Polars,
}

impl RuntimeBackend {
    /// Stable backend name for diagnostics and metadata.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Polars => "polars",
        }
    }
}

impl std::fmt::Display for RuntimeBackend {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Backend-neutral execution-plan outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimePlanOutcome {
    /// Requested policy was supported as-is.
    Supported,
    /// Requested policy was supported with explicit barriers.
    SupportedWithBarriers,
    /// Requested policy was downgraded with a stable reason.
    Downgraded { reason: String },
}

impl RuntimePlanOutcome {
    pub(crate) fn from_policy_outcome(outcome: &crate::executor::planner::PolicyOutcome) -> Self {
        match outcome {
            crate::executor::planner::PolicyOutcome::Supported => Self::Supported,
            crate::executor::planner::PolicyOutcome::SupportedWithBarriers => {
                Self::SupportedWithBarriers
            }
            crate::executor::planner::PolicyOutcome::Downgraded { reason } => Self::Downgraded {
                reason: reason.clone(),
            },
        }
    }
}

/// Runtime errors returned by the embedded facade.
#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("failed to initialize runtime transformations: {reason}")]
    TransformationBootstrap { reason: String },

    #[error("pipeline path '{path}' is not valid UTF-8")]
    NonUtf8Path { path: PathBuf },

    #[error("unsupported pipeline file extension for '{path}'. Expected {expected}")]
    UnsupportedPipelineFormat { path: PathBuf, expected: String },

    #[error("failed to read pipeline file '{path}': {source}")]
    PipelineRead {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to load pipeline file '{path}': {reason}")]
    PipelineLoad { path: PathBuf, reason: String },

    #[error("pipeline validation failed: {reason}")]
    PipelineValidation { reason: String },
    #[error("invalid durable pipeline field: {source}")]
    InvalidDurableSpec {
        #[from]
        source: seaglass_types::parsed::ParseError,
    },

    #[error("pipeline validation failed: {reason}")]
    PipelineValidationWithReceipt {
        /// Stable diagnostic text.
        reason: String,
        /// Replayable validation failure receipt built after loading the durable pipeline.
        receipt: Box<ExecutionFailureReceipt>,
    },

    #[error("file-driven runtime requires an input file in the pipeline or request overrides")]
    MissingInputFile,

    #[error("file-driven runtime requires an output file in the pipeline or request overrides")]
    MissingOutputFile,

    #[error("runtime request invalid: {reason}")]
    InvalidRequest { reason: String },

    #[error("Steel scripted transformations are disabled by runtime policy: {reason}")]
    SteelUnsupportedPolicy { reason: String },

    #[error("Steel scripted transformation execution failed: {reason}")]
    SteelExecution { reason: String },

    #[error("pipeline execution failed on backend '{backend}': {reason}")]
    ExecutionFailed {
        /// Backend selected for this failed execution.
        backend: RuntimeBackend,
        /// Stable diagnostic text.
        reason: String,
    },

    /// Execution failure that still carries the validation findings computed
    /// before the abort, so hosts can publish requested validation reports.
    #[error("pipeline execution failed on backend '{backend}': {reason}")]
    ExecutionFailedWithValidationReport {
        /// Backend selected for this failed execution.
        backend: RuntimeBackend,
        /// Stable diagnostic text.
        reason: String,
        /// Replayable failure receipt returned by the executor.
        receipt: Box<ExecutionFailureReceipt>,
        /// Findings computed before the failure.
        validation_report: Box<ValidationReport>,
    },

    #[error("pipeline execution failed on backend '{backend}': {reason}")]
    ExecutionFailedWithReceipt {
        /// Backend selected for this failed execution.
        backend: RuntimeBackend,
        /// Stable diagnostic text.
        reason: String,
        /// Replayable failure receipt returned by the executor.
        receipt: Box<ExecutionFailureReceipt>,
    },
}

/// In-memory embedded execution request.
#[derive(Debug, Clone)]
pub struct InMemoryRuntimeRequest {
    /// Durable pipeline payload supplied by the host application.
    pub pipeline: PipelineSpec,
    /// Caller-owned backend-neutral input data.
    pub input: RuntimeTable,
    /// Executor options for this run.
    pub options: ExecutionOptions,
}

/// File-driven headless execution request.
#[derive(Debug, Clone)]
pub struct FileRuntimeRequest {
    /// Pipeline file to load.
    pub pipeline_path: PathBuf,
    /// Nickel import paths used when `pipeline_path` is `.ncl`.
    pub import_paths: Vec<PathBuf>,
    /// Optional input file override applied after loading the durable payload.
    pub input_path_override: Option<PathBuf>,
    /// Optional output file override applied after loading the durable payload.
    pub output_path_override: Option<PathBuf>,
    /// Optional rejected-rows output override (`validation.rejected_output`).
    pub rejected_output_override: Option<PathBuf>,
    /// Optional failing-row policy override (`validation.on_failure`).
    pub on_failure_override: Option<seaglass_types::pipeline::config::ValidationFailureMode>,
    /// Executor options for this run.
    pub options: ExecutionOptions,
    /// Explicit file policy for path checks and load limits.
    pub file_policy: RuntimeFilePolicy,
}

/// Explicit file policy for file-driven runtime requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeFilePolicy {
    /// Require at least one input file before execution.
    pub require_input_file: bool,
    /// Require an output file path before execution.
    pub require_output_file: bool,
    /// Check input file existence before execution.
    pub verify_input_paths: bool,
    /// Permit atomic replacement of an existing native output file.
    pub allow_output_overwrite: bool,
    /// Optional low-level input loader policy. If omitted, one is derived from input files.
    pub input_load_policy: Option<FileLoadPolicy>,
}

impl RuntimeFilePolicy {
    pub fn new() -> Self {
        Self {
            require_input_file: true,
            require_output_file: true,
            verify_input_paths: true,
            allow_output_overwrite: false,
            input_load_policy: None,
        }
    }
}

impl Default for RuntimeFilePolicy {
    fn default() -> Self {
        Self {
            require_input_file: true,
            require_output_file: true,
            verify_input_paths: true,
            allow_output_overwrite: false,
            input_load_policy: None,
        }
    }
}

/// Prepared file-driven request after loading, overrides, and structural validation.
#[derive(Debug, Clone)]
pub struct PreparedFileRuntimeRequest {
    /// Durable pipeline payload used by the executor boundary.
    pub pipeline: PipelineSpec,
    /// Executor options with file-loading policy resolved.
    pub options: ExecutionOptions,
}

/// Stable execution metadata returned alongside runtime output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeExecutionMetadata {
    /// Backend selected once for the full execution.
    pub backend: RuntimeBackend,
    /// Number of nodes executed by the engine.
    pub nodes_executed: usize,
    /// Rows in the input table the engine executed against, when one was loaded.
    pub input_rows: Option<usize>,
    /// Execution time reported by the executor.
    pub execution_time_ms: u128,
    /// Cache hits reported by the executor.
    pub cache_hits: usize,
    /// Cache misses reported by the executor.
    pub cache_misses: usize,
    /// Planner-visible policy outcome for this execution.
    pub plan_outcome: RuntimePlanOutcome,
    /// Redaction-safe semantic execution decision report.
    pub decision_report: ExecutionDecisionReport,
    /// Steel scripted transformation cache/provenance identities observed for this run.
    pub steel_transformations: Vec<steel_runtime_adapter::RuntimeSteelTransformationIdentity>,
}

/// Backend-neutral validation summary produced during execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeValidationSummary {
    /// Total validation errors across all nodes.
    pub error_count: usize,
    /// Total validation warnings across all nodes.
    pub warning_count: usize,
}

/// Stable preflight metadata returned without executing nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePreflightMetadata {
    /// Backend selected for the preflighted logical plan.
    pub backend: RuntimeBackend,
    /// Planner-visible policy outcome for this preflight.
    pub plan_outcome: RuntimePlanOutcome,
    /// Redaction-safe semantic preflight decision report.
    pub decision_report: ExecutionDecisionReport,
}

/// Embedded runtime preflight result.
#[derive(Debug, Clone)]
pub struct RuntimePreflightResult {
    /// Durable pipeline payload after runtime file overrides and validation.
    pub pipeline: PipelineSpec,
    /// Stable metadata and decision report for host integrations.
    pub metadata: RuntimePreflightMetadata,
}

/// Embedded runtime execution result.
#[derive(Debug, Clone)]
pub struct RuntimeExecutionResult {
    /// Durable pipeline payload after runtime file overrides and validation.
    pub pipeline: PipelineSpec,
    /// Backend-neutral output table.
    pub output: RuntimeTable,
    /// Stable metadata for host integrations and CLI presentation.
    pub metadata: RuntimeExecutionMetadata,
    /// Stable replayable execution receipt.
    pub receipt: ExecutionReceipt,
    /// Provider endpoint receipts from the host, when endpoints were invoked.
    pub provider_receipts: Vec<seaglass_registry_model::ExecutionReceipt>,
    /// Backend-neutral validation summary.
    pub validation: RuntimeValidationSummary,
    /// Detailed validation findings produced during execution.
    pub validation_report: ValidationReport,
}

/// Initialize transformation registry and Nickel contract metadata for runtime execution.
pub fn bootstrap_runtime() -> Result<(), RuntimeError> {
    RUNTIME_BOOTSTRAP
        .get_or_init(bootstrap_runtime_once)
        .clone()
        .map_err(|reason| RuntimeError::TransformationBootstrap { reason })
}

fn bootstrap_runtime_once() -> Result<(), String> {
    seaglass_transformations::init::try_init_builtin_transformations()
        .map_err(|error| error.to_string())?;

    let metadata = seaglass_transformations::registry::list_transformations()
        .map_err(|error| error.to_string())?;
    seaglass_config_nickel::set_transformation_metadata(metadata);
    Ok(())
}

/// Execute a durable pipeline with caller-supplied in-memory input data.
pub fn execute_in_memory(
    request: InMemoryRuntimeRequest,
) -> Result<RuntimeExecutionResult, RuntimeError> {
    execute_pipeline_spec(request.pipeline, Some(request.input), request.options)
}

/// Preflight a durable pipeline with caller-supplied in-memory input metadata.
pub fn preflight_in_memory(
    request: InMemoryRuntimeRequest,
) -> Result<RuntimePreflightResult, RuntimeError> {
    preflight_pipeline_spec(request.pipeline, true, request.options)
}

/// Load, validate, and prepare a file-driven runtime request without executing it.
pub fn prepare_file_runtime_request(
    request: FileRuntimeRequest,
) -> Result<PreparedFileRuntimeRequest, RuntimeError> {
    bootstrap_runtime()?;

    let mut pipeline = seaglass_pipeline_io::service::load_pipeline_file(
        &request.pipeline_path,
        &request.import_paths,
    )
    .map_err(map_pipeline_file_error)?;
    apply_file_overrides(&mut pipeline, &request)?;
    let options = resolve_file_execution_options(&pipeline, request.options, &request.file_policy);
    let pipeline = validate_loaded_pipeline_with_receipt(pipeline, &options)?;
    validate_file_runtime_io_with_receipt(&pipeline, &options, &request.file_policy)?;

    if request.file_policy.verify_input_paths {
        validation::verify_input_files_exist(&pipeline).map_err(|error| {
            validation_failure_with_receipt(&pipeline, &options, error.to_string())
        })?;
    }

    Ok(PreparedFileRuntimeRequest {
        pipeline: pipeline.durable_spec(),
        options,
    })
}

/// Execute a prepared file-driven runtime request.
pub fn execute_prepared_file(
    request: PreparedFileRuntimeRequest,
) -> Result<RuntimeExecutionResult, RuntimeError> {
    execute_pipeline_spec(request.pipeline, None, request.options)
}

/// Preflight a prepared file-driven runtime request without executing nodes.
pub fn preflight_prepared_file(
    request: PreparedFileRuntimeRequest,
) -> Result<RuntimePreflightResult, RuntimeError> {
    preflight_pipeline_spec(request.pipeline, false, request.options)
}

/// Execute a durable pipeline with an optional in-memory input table (pass `None` when
/// the pipeline reads from host-authorized provider sources or files).
pub fn execute_spec_with_optional_input(
    pipeline: PipelineSpec,
    input: Option<RuntimeTable>,
    options: ExecutionOptions,
) -> Result<RuntimeExecutionResult, RuntimeError> {
    execute_pipeline_spec(pipeline, input, options)
}

/// Load and execute a pipeline file through the embedded runtime facade.
pub fn execute_file(request: FileRuntimeRequest) -> Result<RuntimeExecutionResult, RuntimeError> {
    let prepared = prepare_file_runtime_request(request)?;
    execute_prepared_file(prepared)
}

/// Load and preflight a pipeline file through the embedded runtime facade.
pub fn preflight_file(request: FileRuntimeRequest) -> Result<RuntimePreflightResult, RuntimeError> {
    let prepared = prepare_file_runtime_request(request)?;
    preflight_prepared_file(prepared)
}

fn validate_runtime_pipeline_spec(spec: &PipelineSpec) -> Result<(), RuntimeError> {
    Pipeline::validate_durable_spec(spec)
        .map_err(|source| RuntimeError::InvalidDurableSpec { source })
}

fn execute_pipeline_spec(
    pipeline_spec: PipelineSpec,
    input_table: Option<RuntimeTable>,
    options: ExecutionOptions,
) -> Result<RuntimeExecutionResult, RuntimeError> {
    validate_runtime_pipeline_spec(&pipeline_spec)?;
    bootstrap_runtime()?;
    validate_steel_runtime_policy(&pipeline_spec, &options)?;
    let steel_evaluations =
        evaluate_enabled_steel_runtime_transformations(&pipeline_spec, &options)?;
    let steel_output = steel_runtime_adapter::materialize_last_enabled_steel_result(
        &steel_evaluations,
    )
    .map_err(|error| RuntimeError::SteelExecution {
        reason: error.to_string(),
    })?;

    let backend_pipeline_spec = pipeline_spec_without_enabled_steel_transformations(&pipeline_spec);
    let mut pipeline = Pipeline::from_durable_spec(&backend_pipeline_spec)
        .map_err(|source| RuntimeError::InvalidDurableSpec { source })?;
    let mut execution =
        crate::backend::execute_runtime_pipeline(&mut pipeline, input_table, options)
            .map_err(|error| runtime_execution_error(RuntimeBackend::Polars, error))?;
    if let Some(output) = steel_output {
        execution.output = output;
    }
    let input_frame = pipeline.original_df.as_ref();
    if input_frame.width() > 0 || input_frame.height() > 0 {
        execution.metadata.input_rows = Some(input_frame.height());
    }
    execution.metadata.steel_transformations = steel_evaluations
        .into_iter()
        .map(|evaluation| evaluation.identity)
        .collect();

    let findings = validation_report_from_pipeline(&pipeline);
    let validation = validation_summary_from_findings(&findings);
    Ok(RuntimeExecutionResult {
        pipeline: pipeline_spec,
        output: execution.output,
        metadata: execution.metadata,
        receipt: execution.receipt,
        provider_receipts: execution.provider_receipts,
        validation,
        validation_report: findings,
    })
}

fn preflight_pipeline_spec(
    pipeline_spec: PipelineSpec,
    input_data_provided: bool,
    options: ExecutionOptions,
) -> Result<RuntimePreflightResult, RuntimeError> {
    validate_runtime_pipeline_spec(&pipeline_spec)?;
    bootstrap_runtime()?;
    validate_steel_runtime_policy(&pipeline_spec, &options)?;
    let backend_pipeline_spec = pipeline_spec_without_enabled_steel_transformations(&pipeline_spec);
    let mut pipeline = Pipeline::from_durable_spec(&backend_pipeline_spec)
        .map_err(|source| RuntimeError::InvalidDurableSpec { source })?;
    let selected =
        crate::backend::select_backend_for_pipeline(&pipeline, &options).map_err(|error| {
            RuntimeError::ExecutionFailed {
                backend: RuntimeBackend::Polars,
                reason: error.to_string(),
            }
        })?;
    let preflight =
        executor::preflight_pipeline_with_options(&mut pipeline, input_data_provided, options)
            .map_err(|error| RuntimeError::ExecutionFailed {
                backend: selected.backend,
                reason: error.to_string(),
            })?;

    Ok(RuntimePreflightResult {
        pipeline: pipeline_spec,
        metadata: RuntimePreflightMetadata {
            backend: selected.backend,
            plan_outcome: RuntimePlanOutcome::from_policy_outcome(&preflight.plan_outcome),
            decision_report: preflight.decision_report,
        },
    })
}

fn validate_steel_runtime_policy(
    pipeline_spec: &PipelineSpec,
    options: &ExecutionOptions,
) -> Result<(), RuntimeError> {
    if !pipeline_contains_steel_scripted_transformation(pipeline_spec) {
        return Ok(());
    }

    if options
        .extension_policy
        .steel_scripted_transformations
        .is_allowed()
    {
        return Ok(());
    }

    Err(RuntimeError::SteelUnsupportedPolicy {
        reason: STEEL_UNSUPPORTED_POLICY_REASON.to_string(),
    })
}

fn evaluate_enabled_steel_runtime_transformations(
    pipeline_spec: &PipelineSpec,
    options: &ExecutionOptions,
) -> Result<Vec<steel_runtime_adapter::EvaluatedSteelTransformation>, RuntimeError> {
    let policy_fingerprint = options.extension_policy.fingerprint();
    steel_runtime_adapter::evaluate_enabled_steel_transformations(
        pipeline_spec,
        &policy_fingerprint,
    )
    .map_err(|error| RuntimeError::SteelExecution {
        reason: error.to_string(),
    })
}

fn pipeline_spec_without_enabled_steel_transformations(
    pipeline_spec: &PipelineSpec,
) -> PipelineSpec {
    let mut stripped = pipeline_spec.clone();
    for node in &mut stripped.pipeline {
        node.transformations.retain(|transformation| {
            !transformation.enabled || !is_steel_transformation_type(&transformation.type_name)
        });
    }
    stripped
}

fn pipeline_contains_steel_scripted_transformation(pipeline_spec: &PipelineSpec) -> bool {
    pipeline_spec.pipeline.iter().any(|node| {
        node.transformations.iter().any(|transformation| {
            transformation.enabled && is_steel_transformation_type(&transformation.type_name)
        })
    })
}

fn is_steel_transformation_type(type_name: &str) -> bool {
    STEEL_TRANSFORMATION_TYPE_NAMES
        .iter()
        .any(|reserved| type_name.eq_ignore_ascii_case(reserved))
}

fn runtime_execution_error(
    backend: RuntimeBackend,
    error: crate::backend::polars::PolarsBackendError,
) -> RuntimeError {
    match error {
        crate::backend::polars::PolarsBackendError::ExecutionWithReceipt(error) => match error {
            crate::executor::ExecutionFailureReceiptError::Failure(failure) => {
                let failure = *failure;
                RuntimeError::ExecutionFailedWithReceipt {
                    backend,
                    reason: failure.error,
                    receipt: Box::new(failure.receipt),
                }
            }
            crate::executor::ExecutionFailureReceiptError::FailureWithValidationReport(
                failure,
                validation_report,
            ) => {
                let failure = *failure;
                RuntimeError::ExecutionFailedWithValidationReport {
                    backend,
                    reason: failure.error,
                    receipt: Box::new(failure.receipt),
                    validation_report,
                }
            }
            crate::executor::ExecutionFailureReceiptError::ReceiptConstruction(error) => {
                RuntimeError::ExecutionFailed {
                    backend,
                    reason: error.to_string(),
                }
            }
        },
        other => RuntimeError::ExecutionFailed {
            backend,
            reason: other.to_string(),
        },
    }
}

fn validation_report_from_pipeline(pipeline: &Pipeline) -> ValidationReport {
    pipeline.get_merged_validation_report()
}

fn validation_summary_from_findings(findings: &ValidationReport) -> RuntimeValidationSummary {
    let counts = findings.issue_counts();
    RuntimeValidationSummary {
        error_count: counts.errors,
        warning_count: counts.warnings,
    }
}

fn map_pipeline_file_error(
    error: seaglass_pipeline_io::service::PipelineFileLoadError,
) -> RuntimeError {
    use seaglass_pipeline_io::service::PipelineFileLoadError;

    match error {
        PipelineFileLoadError::NonUtf8Path { path } => RuntimeError::NonUtf8Path { path },
        PipelineFileLoadError::UnsupportedFormat { path } => {
            RuntimeError::UnsupportedPipelineFormat {
                path,
                expected: ".ncl, .json, .sg, .pr, or .prb".to_string(),
            }
        }
        PipelineFileLoadError::Read { path, source } => RuntimeError::PipelineRead { path, source },
        PipelineFileLoadError::Load { path, reason } => RuntimeError::PipelineLoad { path, reason },
    }
}

fn validate_loaded_pipeline_with_receipt(
    pipeline: Pipeline,
    options: &ExecutionOptions,
) -> Result<Pipeline, RuntimeError> {
    if let Err(error) = executor::validation::validation_execution_policy(&pipeline.validation) {
        return Err(validation_failure_with_receipt(
            &pipeline,
            options,
            error.to_string(),
        ));
    }
    match validated_pipeline::parse_pipeline(pipeline.clone()) {
        Ok(validated) => Ok(validated.into_inner()),
        Err(error) => Err(validation_failure_with_receipt(
            &pipeline,
            options,
            error.to_string(),
        )),
    }
}

fn validation_failure_with_receipt(
    pipeline: &Pipeline,
    options: &ExecutionOptions,
    reason: String,
) -> RuntimeError {
    debug_assert_ne!(reason.len(), 0);
    let facts = options.execution_facts.clone().unwrap_or_default();
    let diagnostics = vec![reason.clone()];
    debug_assert_eq!(diagnostics.len(), 1);
    let failure = match executor::audit_receipt::build_execution_failure(
        executor::audit_receipt::ExecutionFailureInput {
            pipeline,
            options,
            facts: &facts,
            failed_phase: "validation",
            error: &reason,
            diagnostics: &diagnostics,
            export_effects: &[],
        },
    ) {
        Ok(failure) => failure,
        Err(error) => {
            return RuntimeError::PipelineValidation {
                reason: reason_from_unavailable_validation_receipt(&reason, error),
            };
        }
    };
    RuntimeError::PipelineValidationWithReceipt {
        reason,
        receipt: Box::new(failure.receipt),
    }
}

fn reason_from_unavailable_validation_receipt(
    validation_reason: &str,
    receipt_error: executor::audit_receipt::AuditReceiptError,
) -> String {
    match receipt_error {
        executor::audit_receipt::AuditReceiptError::MissingExecutionTimestamp => {
            validation_reason.to_string()
        }
        other => other.to_string(),
    }
}

fn apply_file_overrides(
    pipeline: &mut Pipeline,
    request: &FileRuntimeRequest,
) -> Result<(), RuntimeError> {
    if request.input_path_override.is_some() && pipeline.io.source_endpoint().is_some() {
        return Err(validation_failure_with_receipt(
            pipeline,
            &request.options,
            "input path override conflicts with the pipeline's provider source endpoint"
                .to_string(),
        ));
    }
    if request.output_path_override.is_some() && pipeline.io.sink_endpoint().is_some() {
        return Err(validation_failure_with_receipt(
            pipeline,
            &request.options,
            "output path override conflicts with the pipeline's provider sink endpoint".to_string(),
        ));
    }
    if let Some(input_path) = request.input_path_override.as_ref() {
        apply_input_override(pipeline, input_path)?;
    }
    if let Some(output_path) = request.output_path_override.as_ref() {
        pipeline.io.output =
            seaglass_kernel::pipeline::OutputEndpoint::File(path_to_pipeline_string(output_path)?);
    }
    if let Some(rejected_path) = request.rejected_output_override.as_ref() {
        pipeline.validation.rejected_output = Some(path_to_pipeline_string(rejected_path)?);
    }
    if let Some(mode) = request.on_failure_override {
        pipeline.validation.on_failure = mode;
    }
    Ok(())
}

fn apply_input_override(pipeline: &mut Pipeline, input_path: &Path) -> Result<(), RuntimeError> {
    let input_path = path_to_pipeline_string(input_path)?;
    // `--input` names *the* input, so it replaces a declared list rather than its first
    // entry: with `input_files = ["a.csv", "b.csv"]` and `--input c.csv`, the run read
    // `c.csv` and `b.csv` and concatenated them, with no message.
    pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(vec![input_path]);
    Ok(())
}

fn path_to_pipeline_string(path: &Path) -> Result<String, RuntimeError> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| RuntimeError::NonUtf8Path {
            path: path.to_path_buf(),
        })
}

fn validate_file_runtime_io_with_receipt(
    pipeline: &Pipeline,
    options: &ExecutionOptions,
    policy: &RuntimeFilePolicy,
) -> Result<(), RuntimeError> {
    if policy.require_input_file
        && !has_input_file(pipeline)
        && pipeline.io.source_endpoint().is_none()
        && pipeline.io.source_endpoints().is_empty()
    {
        return Err(validation_failure_with_receipt(
            pipeline,
            options,
            RuntimeError::MissingInputFile.to_string(),
        ));
    }
    if policy.require_output_file
        && !has_output_file(pipeline)
        && pipeline.io.sink_endpoint().is_none()
        && pipeline.io.sink_endpoints().is_empty()
    {
        return Err(validation_failure_with_receipt(
            pipeline,
            options,
            RuntimeError::MissingOutputFile.to_string(),
        ));
    }
    if let Err(reason) = validate_preserves_tabular_runtime_paths(pipeline) {
        return Err(validation_failure_with_receipt(pipeline, options, reason));
    }
    Ok(())
}

fn validate_preserves_tabular_runtime_paths(pipeline: &Pipeline) -> Result<(), String> {
    for input_file in pipeline.io.input_files() {
        seaglass_data_io::file_formats::ensure_tabular_path_supported(input_file)
            .map_err(|error| error.to_string())?;
    }
    if let Some(output_file) = pipeline.io.output_file() {
        seaglass_data_io::file_formats::ensure_tabular_path_supported(output_file)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn has_input_file(pipeline: &Pipeline) -> bool {
    pipeline
        .io
        .input_files()
        .iter()
        .any(|input_file| !input_file.trim().is_empty())
}

fn has_output_file(pipeline: &Pipeline) -> bool {
    pipeline
        .io
        .output_file()
        .is_some_and(|output_file| !output_file.trim().is_empty())
}

fn resolve_file_execution_options(
    pipeline: &Pipeline,
    mut options: ExecutionOptions,
    policy: &RuntimeFilePolicy,
) -> ExecutionOptions {
    options.input_load_policy = resolved_input_load_policy(pipeline, policy);
    options.allow_output_overwrite = policy.allow_output_overwrite;
    if options.execution_facts.is_none() {
        options.execution_facts = executor::capture_execution_facts(pipeline, false, &options).ok();
    }
    options
}

fn resolved_input_load_policy(
    pipeline: &Pipeline,
    policy: &RuntimeFilePolicy,
) -> Option<FileLoadPolicy> {
    if !has_input_file(pipeline) {
        return None;
    }

    policy
        .input_load_policy
        .clone()
        .or_else(|| Some(FileLoadPolicy::for_input_files(pipeline.io.input_files())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use seaglass_kernel::pipeline::{NodeSpec, TransformationSpec};

    const VALIDATION_REASON: &str = "input file 'missing.csv' does not exist";
    const PRESERVES_REJECTION_YEAR: i32 = 2026;
    const PRESERVES_REJECTION_MONTH: u32 = 7;
    const PRESERVES_REJECTION_DAY: u32 = 19;
    const PRESERVES_REJECTION_ARTIFACT_COUNT: usize = 2;

    #[test]
    fn the_input_override_replaces_the_declared_file_list() {
        // With `input_files = ["a.csv", "b.csv"]` and `--input c.csv`, the run replaced only
        // the first entry and concatenated `c.csv` with `b.csv`, with no message.
        let mut pipeline = Pipeline::new();
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(vec![
            "a.csv".to_string(),
            "b.csv".to_string(),
        ]);

        apply_input_override(&mut pipeline, std::path::Path::new("c.csv"))
            .expect("a relative override path is accepted");

        match &pipeline.io.input {
            seaglass_kernel::pipeline::InputEndpoint::Files(files) => {
                assert_eq!(files, &["c.csv".to_string()]);
            }
            other => panic!("expected a file list, got {other:?}"),
        }
    }

    #[test]
    fn validation_failure_preserves_reason_when_receipt_timestamp_missing() {
        let error = validation_failure_with_receipt(
            &Pipeline::new(),
            &ExecutionOptions::default(),
            VALIDATION_REASON.to_string(),
        );

        match error {
            RuntimeError::PipelineValidation { reason } => assert_eq!(reason, VALIDATION_REASON),
            other => panic!("expected validation error without receipt, got {other:?}"),
        }
    }

    #[test]
    fn validation_failure_includes_receipt_when_timestamp_supplied() {
        let options = ExecutionOptions {
            execution_timestamp: Some(Utc.with_ymd_and_hms(2026, 5, 16, 0, 0, 0).unwrap()),
            ..ExecutionOptions::default()
        };
        let error = validation_failure_with_receipt(
            &Pipeline::new(),
            &options,
            VALIDATION_REASON.to_string(),
        );

        match error {
            RuntimeError::PipelineValidationWithReceipt { reason, receipt } => {
                assert_eq!(reason, VALIDATION_REASON);
                assert_eq!(receipt.error, VALIDATION_REASON);
                assert_eq!(receipt.failed_phase, "validation");
            }
            other => panic!("expected validation error with receipt, got {other:?}"),
        }
    }

    #[test]
    fn runtime_preserves_gate_records_unsupported_facts_before_path_checks() {
        let mut pipeline = Pipeline::new();
        pipeline.io.input =
            seaglass_kernel::pipeline::InputEndpoint::Files(vec!["missing-source.pr".to_string()]);
        pipeline.io.output =
            seaglass_kernel::pipeline::OutputEndpoint::File("missing-sink.prb".to_string());
        let mut options = ExecutionOptions {
            execution_timestamp: Some(
                Utc.with_ymd_and_hms(
                    PRESERVES_REJECTION_YEAR,
                    PRESERVES_REJECTION_MONTH,
                    PRESERVES_REJECTION_DAY,
                    0,
                    0,
                    0,
                )
                .unwrap(),
            ),
            ..ExecutionOptions::default()
        };
        options.execution_facts = Some(
            executor::capture_execution_facts(&pipeline, false, &options)
                .expect("Preserves rejection facts should capture without file I/O"),
        );

        let error = validate_file_runtime_io_with_receipt(
            &pipeline,
            &options,
            &RuntimeFilePolicy::default(),
        )
        .expect_err("runtime must reject Preserves paths before existence checks");

        match error {
            RuntimeError::PipelineValidationWithReceipt { reason, receipt } => {
                assert_eq!(
                    reason,
                    seaglass_data_io::file_formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
                );
                assert_eq!(
                    receipt.facts.file_artifacts.len(),
                    PRESERVES_REJECTION_ARTIFACT_COUNT
                );
                assert!(receipt.facts.file_artifacts.iter().all(|artifact| {
                    artifact.support_decision.starts_with("unsupported:")
                        && artifact.digest.is_none()
                        && artifact.unavailable_reason.as_deref()
                            == Some(
                                "Preserves tabular request was rejected before file or connector I/O",
                            )
                }));
            }
            other => panic!("expected Preserves validation receipt, got {other:?}"),
        }
    }

    #[test]
    fn default_policy_rejects_steel_scripted_transformation_before_execution() {
        let pipeline = steel_pipeline_spec("SteelLisp");
        let error = validate_steel_runtime_policy(&pipeline, &ExecutionOptions::default())
            .expect_err("default policy must reject Steel scripted transformations");

        match error {
            RuntimeError::SteelUnsupportedPolicy { reason } => {
                assert!(reason.contains("Steel scripted transformations"));
                assert!(reason.contains("runtime policy"));
            }
            other => panic!("expected SteelUnsupportedPolicy, got {other:?}"),
        }
    }

    #[test]
    fn explicit_policy_allows_steel_policy_preflight() {
        let pipeline = steel_pipeline_spec("steel-scripted-transformation");
        let options = ExecutionOptions {
            extension_policy:
                crate::executor::RuntimeExtensionPolicy::allow_steel_scripted_transformations(
                    "test-policy-v1",
                ),
            ..ExecutionOptions::default()
        };

        validate_steel_runtime_policy(&pipeline, &options)
            .expect("explicit Steel policy should pass preflight");
    }

    #[test]
    fn runtime_extension_policy_fingerprint_changes_with_steel_policy() {
        let reject = crate::executor::RuntimeExtensionPolicy::default();
        let allow_a = crate::executor::RuntimeExtensionPolicy::allow_steel_scripted_transformations(
            "policy-a",
        );
        let allow_b = crate::executor::RuntimeExtensionPolicy::allow_steel_scripted_transformations(
            "policy-b",
        );

        assert_ne!(reject.fingerprint(), allow_a.fingerprint());
        assert_ne!(allow_a.fingerprint(), allow_b.fingerprint());
        assert_eq!(allow_a.fingerprint(), allow_a.fingerprint());
    }

    #[test]
    fn in_memory_preflight_returns_shared_decision_shape() {
        let result = preflight_in_memory(InMemoryRuntimeRequest {
            pipeline: passthrough_pipeline_spec(),
            input: one_row_table(),
            options: ExecutionOptions::default(),
        })
        .expect("in-memory preflight should build report");

        assert_eq!(result.metadata.backend, RuntimeBackend::Polars);
        assert_eq!(
            result.metadata.decision_report.mode,
            crate::executor::DecisionReportMode::Preflight
        );
        assert_eq!(result.metadata.decision_report.nodes.len(), 1);
        assert_eq!(
            result.metadata.decision_report.nodes[0].action,
            crate::executor::NodeActionCode::WouldRun
        );
    }

    #[test]
    fn in_memory_preflight_rejects_steel_without_policy() {
        let error = preflight_in_memory(InMemoryRuntimeRequest {
            pipeline: steel_pipeline_spec("SteelLisp"),
            input: one_row_table(),
            options: ExecutionOptions::default(),
        })
        .expect_err("default policy should reject Steel before preflight planning");

        assert!(matches!(error, RuntimeError::SteelUnsupportedPolicy { .. }));
    }

    #[test]
    fn direct_spec_entrypoints_reject_invalid_version() {
        use seaglass_types::parsed::ParseError;

        let mut spec = passthrough_pipeline_spec();
        spec.version = "invalid".to_string();
        for result in [
            execute_in_memory(InMemoryRuntimeRequest {
                pipeline: spec.clone(),
                input: one_row_table(),
                options: ExecutionOptions::default(),
            })
            .map(|_| ()),
            preflight_in_memory(InMemoryRuntimeRequest {
                pipeline: spec,
                input: one_row_table(),
                options: ExecutionOptions::default(),
            })
            .map(|_| ()),
        ] {
            assert!(
                matches!(
                    result,
                    Err(RuntimeError::InvalidDurableSpec {
                        source: ParseError::InvalidFormat { field: "version", value }
                    }) if value == "invalid"
                ),
                "expected typed error for invalid version"
            );
        }
    }

    #[test]
    fn pipeline_wire_rejects_inline_endpoint_credentials() {
        let authority = "postgres://user:password@host/db";
        for (field, endpoint_name, param_name, param_value, secret) in [
            (
                "source_endpoint",
                "incoming",
                "dsn_ref",
                authority,
                authority,
            ),
            (
                "source_endpoint",
                "incoming",
                "dsn_ref",
                "violet-anvil",
                "violet-anvil",
            ),
            (
                "sink_endpoint",
                "outgoing",
                "api_token",
                "violet-anvil",
                "violet-anvil",
            ),
            ("sink_endpoint", authority, "partition", "today", authority),
            (
                "source_endpoint",
                "incoming",
                "tag",
                "Bearer violet-anvil",
                "violet-anvil",
            ),
            (
                "source_endpoint",
                "incoming",
                "tag",
                "cOoKiE: session=violet-anvil",
                "violet-anvil",
            ),
        ] {
            let mut wire = serde_json::to_value(passthrough_pipeline_spec())
                .expect("valid pipeline should serialize");
            let io = wire["io"].as_object_mut().expect("pipeline io object");
            if field == "source_endpoint" {
                io.remove("input_files");
            } else {
                io.remove("output_file");
            }
            io.insert(
                field.to_string(),
                serde_json::json!({
                    "provider": "plugin:warehouse",
                    "endpoint": endpoint_name,
                    "params": std::collections::BTreeMap::from([(param_name, param_value)]),
                }),
            );
            let reason = serde_json::from_value::<PipelineSpec>(wire)
                .expect_err("invalid provider request must fail at the wire boundary")
                .to_string();
            assert!(reason.contains("inline credential"), "{reason}");
            assert!(!reason.contains(secret), "{reason}");
        }
    }

    fn passthrough_pipeline_spec() -> PipelineSpec {
        const TEST_CREATED_AT: &str = "2026-01-01T00:00:00Z";

        let node = NodeSpec::new(
            ("node-1").try_into().expect("valid fixture ID"),
            "passthrough",
        );
        let mut pipeline = PipelineSpec::new(TEST_CREATED_AT.to_string());
        pipeline.pipeline = vec![node];
        pipeline
    }

    fn one_row_table() -> RuntimeTable {
        const TEST_VALUE: i64 = 1;
        RuntimeTable::new(vec![RuntimeColumn::integers("value", [TEST_VALUE]).unwrap()]).unwrap()
    }

    fn steel_pipeline_spec(type_name: &str) -> PipelineSpec {
        const TEST_CREATED_AT: &str = "2026-01-01T00:00:00Z";

        let mut node = NodeSpec::new(
            ("node-1").try_into().expect("valid fixture ID"),
            "steel node",
        );
        node.transformations.push(TransformationSpec {
            type_name: type_name.to_string(),
            column: "value".to_string(),
            description: "bounded Steel scripted transformation".to_string(),
            enabled: true,
            order: 0,
            ..TransformationSpec::default()
        });

        let mut pipeline = PipelineSpec::new(TEST_CREATED_AT.to_string());
        pipeline.pipeline = vec![node];
        pipeline
    }
}
