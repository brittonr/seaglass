//! Runtime-owned execution request and option DTOs.
//!
//! The public facade keeps host-facing configuration in this crate and converts
//! to executor internals only at the adapter boundary before delegating to the
//! pipeline engine.

use chrono::{DateTime, Utc};
use seaglass_kernel::pipeline::spec::PipelineSpec;
use std::path::PathBuf;

use seaglass_pipeline::runtime::{
    RuntimeError, RuntimeExecutionResult, RuntimePreflightResult, RuntimeTable,
};

#[cfg(not(target_arch = "wasm32"))]
type EngineCacheConfig = seaglass_pipeline::cache::CacheConfig;
type EngineCacheCapability = seaglass_pipeline::cache::port::CacheCapability;
type EngineExecutionFacts = seaglass_pipeline::executor::ExecutionFacts;
type EngineExecutionOptions = seaglass_pipeline::executor::ExecutionOptions;
type EngineFactSource = seaglass_pipeline::executor::FactSource;
type EngineFileArtifactDirection = seaglass_pipeline::executor::FileArtifactDirection;
type EngineFileArtifactFact = seaglass_pipeline::executor::FileArtifactFact;
type EngineFileLoadPolicy = seaglass_pipeline::executor::data_loading::FileLoadPolicy;
type EngineParallelConfig = seaglass_pipeline::parallel::ParallelConfig;
type EngineRuntimeExtensionPolicy = seaglass_pipeline::executor::RuntimeExtensionPolicy;
type EngineRuntimeFilePolicy = seaglass_pipeline::runtime::RuntimeFilePolicy;
type EngineSteelRuntimePolicy = seaglass_pipeline::executor::SteelRuntimePolicy;
type EngineStreamingChunkEstimate = seaglass_pipeline::executor::StreamingChunkEstimate;
type EngineStreamingProgressEstimateMethod =
    seaglass_pipeline::executor::StreamingProgressEstimateMethod;
type EngineStreamingProgressFacts = seaglass_pipeline::executor::StreamingProgressFacts;
type EngineStreamingConfig = seaglass_pipeline::streaming::StreamingConfig;

const DEFAULT_FACT_UNAVAILABLE_REASON: &str = "not supplied";
const MISSING_EXECUTION_TIMESTAMP: &str = "execution timestamp is required";
const MISSING_EXECUTION_FACTS: &str = "execution facts are required";
const EMPTY_STREAMING_UNKNOWN_REASON: &str = "streaming unknown reason must not be empty";
const EMPTY_FILE_SIZE_UNAVAILABLE_REASON: &str =
    "file size unavailable reason must not be empty when supplied";
const EMPTY_ARTIFACT_FORMAT: &str = "file artifact format must not be empty";
const EMPTY_ARTIFACT_PLATFORM: &str = "file artifact platform must not be empty";
const EMPTY_ARTIFACT_IDENTITY: &str = "file artifact identity must not be empty";
const EMPTY_ARTIFACT_SUPPORT_DECISION: &str = "file artifact support decision must not be empty";
const EMPTY_ARTIFACT_DIGEST_ALGORITHM: &str = "file artifact digest algorithm must not be empty";
const EMPTY_ARTIFACT_DIGEST_HEX: &str = "file artifact digest hex must not be empty";
const EMPTY_ARTIFACT_UNAVAILABLE_REASON: &str =
    "file artifact unavailable reason must not be empty when supplied";
const UNPAIRED_ARTIFACT_DIGEST: &str =
    "file artifact digest algorithm and digest hex must be supplied together";
const MISSING_ARTIFACT_DIGEST_EXPLANATION: &str =
    "file artifact without a digest must include an unavailable reason";

/// Runtime-owned native cache configuration for host applications.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheConfig {
    pub cache_dir: PathBuf,
    pub max_size_mb: u64,
    pub expiration_seconds: u64,
    pub compress: bool,
}

/// Runtime-owned web cache configuration source.
#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheConfig {
    /// Read the web-shaped cache configuration from browser storage.
    BrowserStorage,
}

/// Runtime-owned streaming configuration for host applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingConfig {
    pub enabled: bool,
    pub chunk_size: u32,
    pub auto_streaming_threshold_mb: u64,
    pub show_progress: bool,
    pub max_chunk_memory_mb: u64,
}

/// Runtime-owned parallel execution configuration for host applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParallelConfig {
    pub max_threads: Option<u32>,
    pub enabled: bool,
    pub min_nodes_for_parallel: u32,
    pub work_stealing: bool,
}

/// Runtime-owned native file-loading policy for host applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileLoadPolicy {
    pub approved_roots: Vec<PathBuf>,
    pub max_whole_file_read_bytes: u64,
}

impl FileLoadPolicy {
    pub fn new(approved_roots: Vec<PathBuf>, max_whole_file_read_bytes: u64) -> Self {
        Self {
            approved_roots,
            max_whole_file_read_bytes,
        }
    }
}

/// Runtime-owned planner facts supplied by host applications.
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
            first_input_file_size_unavailable_reason: Some(
                DEFAULT_FACT_UNAVAILABLE_REASON.to_string(),
            ),
            streaming_chunk_estimate: StreamingChunkEstimate::Unknown {
                reason: DEFAULT_FACT_UNAVAILABLE_REASON.to_string(),
            },
            streaming_progress: StreamingProgressFacts::default(),
            file_artifacts: Vec::new(),
        }
    }
}

/// Runtime-owned source marker for host-supplied facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FactSource {
    NotSupplied,
    CallerSupplied,
    CapturedAtShell,
}

/// Runtime-owned streaming chunk estimate for host-supplied facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamingChunkEstimate {
    Known { chunks: usize },
    Unknown { reason: String },
}

/// Runtime-owned streaming progress facts for replay/audit receipts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingProgressFacts {
    pub source_byte_count: Option<u64>,
    pub row_count: Option<u64>,
    pub chunk_row_count: Option<u32>,
    pub estimate_method: StreamingProgressEstimateMethod,
    pub approximate: bool,
    pub unknown_reason: Option<String>,
}

impl Default for StreamingProgressFacts {
    fn default() -> Self {
        Self {
            source_byte_count: None,
            row_count: None,
            chunk_row_count: None,
            estimate_method: StreamingProgressEstimateMethod::NotSupplied,
            approximate: false,
            unknown_reason: Some(DEFAULT_FACT_UNAVAILABLE_REASON.to_string()),
        }
    }
}

/// Runtime-owned streaming progress estimate source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamingProgressEstimateMethod {
    NotSupplied,
    ByteMetadata,
    RowCount,
    Unknown,
}

/// Runtime-owned file artifact direction for execution facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileArtifactDirection {
    Source,
    Sink,
}

/// Runtime-owned file artifact fact for replay/audit planning.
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

/// Request-scoped runtime policy for optional evaluator components.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeExtensionPolicy {
    pub steel_scripted_transformations: SteelRuntimePolicy,
}

impl RuntimeExtensionPolicy {
    pub fn new() -> Self {
        Self::default()
    }

    /// Allow the built-in Steel evaluator with an explicit replay/cache policy fingerprint.
    pub fn allow_steel_scripted_transformations(policy_fingerprint: impl Into<String>) -> Self {
        Self {
            steel_scripted_transformations: SteelRuntimePolicy::AllowBuiltInEvaluator {
                policy_fingerprint: policy_fingerprint.into(),
            },
        }
    }

    /// Stable fingerprint used in execution provenance/cache identity.
    pub fn fingerprint(&self) -> String {
        engine_extension_policy(self.clone()).fingerprint()
    }
}

impl Default for RuntimeExtensionPolicy {
    fn default() -> Self {
        Self {
            steel_scripted_transformations: SteelRuntimePolicy::Reject,
        }
    }
}

/// Runtime-owned policy for built-in Steel Lisp scripted transformations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SteelRuntimePolicy {
    /// Reject Steel scripted transformations before executing script text.
    Reject,
    /// Permit the built-in evaluator. This is not a plugin-host grant.
    AllowBuiltInEvaluator {
        /// Caller-owned stable policy fingerprint for replay/cache identity.
        policy_fingerprint: String,
    },
}

impl SteelRuntimePolicy {
    pub fn is_allowed(&self) -> bool {
        matches!(self, Self::AllowBuiltInEvaluator { .. })
    }
}

/// Runtime-owned execution options for host applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionOptions {
    /// Skip nodes where input data hasn't changed.
    pub skip_unchanged: bool,
    /// Enable verbose logging.
    pub verbose: bool,
    /// Enable the platform cache selected by the runtime composition shell.
    pub enable_cache: bool,
    /// Platform cache configuration or explicit web configuration source.
    pub cache_config: Option<CacheConfig>,
    /// Enable streaming mode for large files.
    pub enable_streaming: bool,
    /// Streaming configuration.
    pub streaming_config: Option<StreamingConfig>,
    /// Enable memory tracking.
    pub track_memory: bool,
    /// Enable automatic type inference and conversion.
    pub enable_type_inference: bool,
    /// Dry run mode - preview transformations without saving output.
    pub dry_run: bool,
    /// Enable memory budget management for result sharing.
    pub enable_memory_budget: bool,
    /// Memory budget in MB. When absent, the engine default applies.
    pub memory_budget_mb: Option<usize>,
    /// Maximum output rows the execution sink admits before failing closed.
    /// When absent, the engine default bound applies.
    pub max_output_rows: Option<usize>,
    /// Enable parallel node execution.
    pub enable_parallel: bool,
    /// Parallel execution configuration.
    pub parallel_config: Option<ParallelConfig>,
    /// Enable fully lazy execution.
    pub fully_lazy_execution: bool,
    /// Permit atomic replacement of an existing native output file.
    pub allow_output_overwrite: bool,
    /// Native file-loading policy for path approval and whole-file read limits.
    pub input_load_policy: Option<FileLoadPolicy>,
    /// Semantic execution timestamp supplied by the shell boundary.
    pub execution_timestamp: Option<DateTime<Utc>>,
    /// Replay/planner facts supplied by the caller or captured by shell helpers.
    pub execution_facts: Option<ExecutionFacts>,
    /// Require callers to provide `execution_timestamp` instead of using a shell fallback.
    pub require_explicit_execution_timestamp: bool,
    /// Request-scoped extension policy for optional evaluator components.
    pub extension_policy: RuntimeExtensionPolicy,
}

impl ExecutionOptions {
    pub fn new() -> Self {
        Self::default()
    }

    fn into_engine_options(self) -> Result<EngineExecutionOptions, RuntimeOptionsError> {
        validate_execution_options(&self)?;
        let cache = compose_cache(self.enable_cache, self.cache_config.as_ref())?;
        Ok(EngineExecutionOptions {
            skip_unchanged: self.skip_unchanged,
            verbose: self.verbose,
            enable_cache: self.enable_cache,
            cache,
            enable_streaming: self.enable_streaming,
            streaming_config: self.streaming_config.map(engine_streaming_config),
            track_memory: self.track_memory,
            enable_type_inference: self.enable_type_inference,
            dry_run: self.dry_run,
            enable_memory_budget: self.enable_memory_budget,
            memory_budget_mb: self.memory_budget_mb,
            max_output_rows: self.max_output_rows,
            max_output_estimated_bytes: None,
            enable_parallel: self.enable_parallel,
            parallel_config: self.parallel_config.map(engine_parallel_config),
            fully_lazy_execution: self.fully_lazy_execution,
            allow_output_overwrite: self.allow_output_overwrite,
            input_load_policy: self.input_load_policy.map(engine_file_load_policy),
            execution_timestamp: self.execution_timestamp,
            execution_facts: self.execution_facts.map(engine_execution_facts),
            require_explicit_execution_timestamp: self.require_explicit_execution_timestamp,
            extension_policy: engine_extension_policy(self.extension_policy),
        })
    }
}

impl Default for ExecutionOptions {
    fn default() -> Self {
        Self {
            skip_unchanged: false,
            verbose: false,
            enable_cache: false,
            cache_config: None,
            enable_streaming: false,
            streaming_config: None,
            track_memory: false,
            enable_type_inference: false,
            dry_run: false,
            enable_memory_budget: false,
            memory_budget_mb: None,
            max_output_rows: None,
            enable_parallel: false,
            parallel_config: None,
            fully_lazy_execution: true,
            allow_output_overwrite: false,
            input_load_policy: None,
            execution_timestamp: None,
            execution_facts: None,
            require_explicit_execution_timestamp: false,
            extension_policy: RuntimeExtensionPolicy::default(),
        }
    }
}

/// Proof-mode request construction errors for runtime-owned options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeterministicExecutionRequestError {
    MissingExecutionTimestamp,
    MissingExecutionFacts,
    MalformedExecutionFacts { reason: String },
}

impl std::fmt::Display for DeterministicExecutionRequestError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingExecutionTimestamp => formatter.write_str(MISSING_EXECUTION_TIMESTAMP),
            Self::MissingExecutionFacts => formatter.write_str(MISSING_EXECUTION_FACTS),
            Self::MalformedExecutionFacts { reason } => {
                write!(formatter, "malformed execution facts: {reason}")
            }
        }
    }
}

impl std::error::Error for DeterministicExecutionRequestError {}

/// Runtime-owned proof-mode options for replay, audit receipts, and cache evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicExecutionRequest {
    execution_timestamp: DateTime<Utc>,
    facts: ExecutionFacts,
    options: ExecutionOptions,
}

impl DeterministicExecutionRequest {
    pub fn new(
        execution_timestamp: DateTime<Utc>,
        facts: ExecutionFacts,
        options: ExecutionOptions,
    ) -> Result<Self, DeterministicExecutionRequestError> {
        validate_proof_execution_facts(&facts)?;
        let mut proof_options = options;
        proof_options.execution_timestamp = Some(execution_timestamp);
        proof_options.execution_facts = Some(facts.clone());
        proof_options.require_explicit_execution_timestamp = true;
        Ok(Self {
            execution_timestamp,
            facts,
            options: proof_options,
        })
    }

    pub fn from_options(
        options: ExecutionOptions,
    ) -> Result<Self, DeterministicExecutionRequestError> {
        let execution_timestamp = options
            .execution_timestamp
            .ok_or(DeterministicExecutionRequestError::MissingExecutionTimestamp)?;
        let facts = options
            .execution_facts
            .clone()
            .ok_or(DeterministicExecutionRequestError::MissingExecutionFacts)?;
        Self::new(execution_timestamp, facts, options)
    }

    pub fn execution_timestamp(&self) -> DateTime<Utc> {
        self.execution_timestamp
    }

    pub fn facts(&self) -> &ExecutionFacts {
        &self.facts
    }

    pub fn options(&self) -> &ExecutionOptions {
        &self.options
    }

    pub fn into_options(self) -> ExecutionOptions {
        self.options
    }
}

impl From<DeterministicExecutionRequest> for ExecutionOptions {
    fn from(request: DeterministicExecutionRequest) -> Self {
        request.into_options()
    }
}

fn validate_proof_execution_facts(
    facts: &ExecutionFacts,
) -> Result<(), DeterministicExecutionRequestError> {
    validate_proof_streaming_estimate(&facts.streaming_chunk_estimate)?;
    validate_proof_unavailable_reason(
        facts.first_input_file_size_unavailable_reason.as_deref(),
        EMPTY_FILE_SIZE_UNAVAILABLE_REASON,
    )?;
    for artifact in &facts.file_artifacts {
        validate_proof_file_artifact(artifact)?;
    }
    Ok(())
}

fn validate_proof_streaming_estimate(
    estimate: &StreamingChunkEstimate,
) -> Result<(), DeterministicExecutionRequestError> {
    match estimate {
        StreamingChunkEstimate::Known { .. } => Ok(()),
        StreamingChunkEstimate::Unknown { reason } => {
            validate_proof_text(reason, EMPTY_STREAMING_UNKNOWN_REASON)
        }
    }
}

fn validate_proof_file_artifact(
    fact: &FileArtifactFact,
) -> Result<(), DeterministicExecutionRequestError> {
    validate_proof_text(&fact.format, EMPTY_ARTIFACT_FORMAT)?;
    validate_proof_text(&fact.platform, EMPTY_ARTIFACT_PLATFORM)?;
    validate_proof_text(&fact.artifact_identity, EMPTY_ARTIFACT_IDENTITY)?;
    validate_proof_text(&fact.support_decision, EMPTY_ARTIFACT_SUPPORT_DECISION)?;
    validate_proof_digest_pair(fact)?;
    validate_proof_unavailable_reason(
        fact.unavailable_reason.as_deref(),
        EMPTY_ARTIFACT_UNAVAILABLE_REASON,
    )
}

fn validate_proof_digest_pair(
    fact: &FileArtifactFact,
) -> Result<(), DeterministicExecutionRequestError> {
    match (fact.digest_algorithm.as_deref(), fact.digest_hex.as_deref()) {
        (Some(algorithm), Some(hex)) => {
            validate_proof_text(algorithm, EMPTY_ARTIFACT_DIGEST_ALGORITHM)?;
            validate_proof_text(hex, EMPTY_ARTIFACT_DIGEST_HEX)
        }
        (None, None) => {
            require_proof_missing_digest_explanation(fact.unavailable_reason.as_deref())
        }
        _ => malformed_proof_fact(UNPAIRED_ARTIFACT_DIGEST),
    }
}

fn require_proof_missing_digest_explanation(
    unavailable_reason: Option<&str>,
) -> Result<(), DeterministicExecutionRequestError> {
    match unavailable_reason {
        Some(reason) => validate_proof_text(reason, EMPTY_ARTIFACT_UNAVAILABLE_REASON),
        None => malformed_proof_fact(MISSING_ARTIFACT_DIGEST_EXPLANATION),
    }
}

fn validate_proof_unavailable_reason(
    reason: Option<&str>,
    error: &str,
) -> Result<(), DeterministicExecutionRequestError> {
    match reason {
        Some(reason) => validate_proof_text(reason, error),
        None => Ok(()),
    }
}

fn validate_proof_text(value: &str, error: &str) -> Result<(), DeterministicExecutionRequestError> {
    if value.trim().is_empty() {
        return malformed_proof_fact(error);
    }
    Ok(())
}

fn malformed_proof_fact(reason: &str) -> Result<(), DeterministicExecutionRequestError> {
    Err(
        DeterministicExecutionRequestError::MalformedExecutionFacts {
            reason: reason.to_string(),
        },
    )
}

impl From<EngineExecutionOptions> for ExecutionOptions {
    fn from(options: EngineExecutionOptions) -> Self {
        Self {
            skip_unchanged: options.skip_unchanged,
            verbose: options.verbose,
            enable_cache: options.enable_cache,
            cache_config: None,
            enable_streaming: options.enable_streaming,
            streaming_config: options.streaming_config.map(runtime_streaming_config),
            track_memory: options.track_memory,
            enable_type_inference: options.enable_type_inference,
            dry_run: options.dry_run,
            enable_memory_budget: options.enable_memory_budget,
            memory_budget_mb: options.memory_budget_mb,
            max_output_rows: options.max_output_rows,
            enable_parallel: options.enable_parallel,
            parallel_config: options.parallel_config.map(runtime_parallel_config),
            fully_lazy_execution: options.fully_lazy_execution,
            allow_output_overwrite: options.allow_output_overwrite,
            input_load_policy: options.input_load_policy.map(runtime_file_load_policy),
            execution_timestamp: options.execution_timestamp,
            execution_facts: options.execution_facts.map(runtime_execution_facts),
            require_explicit_execution_timestamp: options.require_explicit_execution_timestamp,
            extension_policy: runtime_extension_policy(options.extension_policy),
        }
    }
}

/// In-memory embedded execution request.
#[derive(Debug, Clone)]
pub struct InMemoryRuntimeRequest {
    /// Durable pipeline payload supplied by the host application.
    pub pipeline: PipelineSpec,
    /// Caller-owned backend-neutral input data.
    pub input: RuntimeTable,
    /// Runtime-owned options for this run.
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
    /// Runtime-owned options for this run.
    pub options: ExecutionOptions,
    /// Explicit file policy for path checks and load limits.
    pub file_policy: RuntimeFilePolicy,
}

/// Runtime-owned file policy for file-driven runtime requests.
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
        Self::default()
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
    /// Runtime-owned options with file-loading policy resolved.
    pub options: ExecutionOptions,
    /// Effective cache policy retained across the prepare/execute round-trip
    /// (RT-7: prevents EnabledCacheMissingConfiguration on execution).
    pub cache_config: Option<CacheConfig>,
}

/// Execute a durable pipeline with caller-supplied in-memory input data.
pub fn execute_in_memory(
    request: InMemoryRuntimeRequest,
) -> Result<RuntimeExecutionResult, RuntimeError> {
    let request = engine_in_memory_request(request)?;
    seaglass_pipeline::runtime::execute_in_memory(request)
}

/// Preflight a durable pipeline with caller-supplied in-memory input metadata.
pub fn preflight_in_memory(
    request: InMemoryRuntimeRequest,
) -> Result<RuntimePreflightResult, RuntimeError> {
    let request = engine_in_memory_request(request)?;
    seaglass_pipeline::runtime::preflight_in_memory(request)
}

/// Load, validate, and prepare a file-driven runtime request without executing it.
pub fn prepare_file_runtime_request(
    request: FileRuntimeRequest,
) -> Result<PreparedFileRuntimeRequest, RuntimeError> {
    // RT-7: the facade<=>engine options round-trip collapses `cache_config`
    // to `None` (see From<EngineExecutionOptions>). Capture it before the
    // conversion and restore it on the prepared facade request so execute can
    // re-compose the cache instead of failing with EnabledCacheMissingConfiguration.
    let cache_config = request.options.cache_config.clone();
    let request = engine_file_request(request)?;
    let prepared = seaglass_pipeline::runtime::prepare_file_runtime_request(request)?;
    let mut facade = runtime_prepared_file_request(prepared);
    facade.cache_config = cache_config;
    Ok(facade)
}

/// Execute a prepared file-driven runtime request.
pub fn execute_prepared_file(
    request: PreparedFileRuntimeRequest,
) -> Result<RuntimeExecutionResult, RuntimeError> {
    let request = engine_prepared_file_request(request)?;
    seaglass_pipeline::runtime::execute_prepared_file(request)
}

/// Preflight a prepared file-driven runtime request without executing nodes.
pub fn preflight_prepared_file(
    request: PreparedFileRuntimeRequest,
) -> Result<RuntimePreflightResult, RuntimeError> {
    let request = engine_prepared_file_request(request)?;
    seaglass_pipeline::runtime::preflight_prepared_file(request)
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

#[derive(Debug, Clone, PartialEq, Eq)]
enum RuntimeOptionsError {
    EmptySteelPolicyFingerprint,
    #[cfg(not(target_arch = "wasm32"))]
    EmptyCacheDirectory,
    #[cfg(not(target_arch = "wasm32"))]
    ZeroCacheSize,
    EnabledCacheMissingConfiguration,
    CacheInitializationFailed {
        reason: String,
    },
    ZeroStreamingChunkSize,
    ZeroParallelThreadCount,
    ZeroParallelNodeThreshold,
    ZeroWholeFileReadLimit,
}

impl std::fmt::Display for RuntimeOptionsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptySteelPolicyFingerprint => formatter
                .write_str("Steel scripted transformation policy fingerprint must not be empty"),
            #[cfg(not(target_arch = "wasm32"))]
            Self::EmptyCacheDirectory => {
                formatter.write_str("runtime cache directory must not be empty")
            }
            #[cfg(not(target_arch = "wasm32"))]
            Self::ZeroCacheSize => {
                formatter.write_str("runtime cache max_size_mb must be greater than zero")
            }
            Self::EnabledCacheMissingConfiguration => formatter
                .write_str("runtime cache is enabled but no cache configuration was supplied"),
            Self::CacheInitializationFailed { reason } => {
                write!(formatter, "runtime cache initialization failed: {reason}")
            }
            Self::ZeroStreamingChunkSize => {
                formatter.write_str("runtime streaming chunk_size must be greater than zero")
            }
            Self::ZeroParallelThreadCount => formatter
                .write_str("runtime parallel max_threads must be greater than zero when supplied"),
            Self::ZeroParallelNodeThreshold => formatter
                .write_str("runtime parallel min_nodes_for_parallel must be greater than zero"),
            Self::ZeroWholeFileReadLimit => formatter
                .write_str("runtime file load max_whole_file_read_bytes must be greater than zero"),
        }
    }
}

impl std::error::Error for RuntimeOptionsError {}

fn validate_execution_options(options: &ExecutionOptions) -> Result<(), RuntimeOptionsError> {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(config) = options.cache_config.as_ref() {
        validate_cache_config(config)?;
    }
    if let Some(config) = options.streaming_config.as_ref() {
        validate_streaming_config(config)?;
    }
    if let Some(config) = options.parallel_config.as_ref() {
        validate_parallel_config(config)?;
    }
    if let Some(policy) = options.input_load_policy.as_ref() {
        validate_file_load_policy(policy)?;
    }
    validate_extension_policy(&options.extension_policy)
}

fn compose_cache(
    enable_cache: bool,
    config: Option<&CacheConfig>,
) -> Result<EngineCacheCapability, RuntimeOptionsError> {
    if !enable_cache {
        return Ok(EngineCacheCapability::disabled());
    }
    compose_platform_cache(config)
}

#[cfg(not(target_arch = "wasm32"))]
fn compose_platform_cache(
    config: Option<&CacheConfig>,
) -> Result<EngineCacheCapability, RuntimeOptionsError> {
    let config = config.ok_or(RuntimeOptionsError::EnabledCacheMissingConfiguration)?;
    validate_cache_config(config)?;
    let adapter = seaglass_pipeline::cache::NativeCacheAdapter::new(engine_cache_config(config))
        .map_err(|error| RuntimeOptionsError::CacheInitializationFailed {
            reason: error.to_string(),
        })?;
    Ok(EngineCacheCapability::enabled(adapter))
}

#[cfg(target_arch = "wasm32")]
fn compose_platform_cache(
    config: Option<&CacheConfig>,
) -> Result<EngineCacheCapability, RuntimeOptionsError> {
    let config = config.ok_or(RuntimeOptionsError::EnabledCacheMissingConfiguration)?;
    let CacheConfig::BrowserStorage = config;
    crate::web_cache::compose_web_cache_from_storage().map_err(|error| {
        RuntimeOptionsError::CacheInitializationFailed {
            reason: error.to_string(),
        }
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn validate_cache_config(config: &CacheConfig) -> Result<(), RuntimeOptionsError> {
    if config.cache_dir.as_os_str().is_empty() {
        return Err(RuntimeOptionsError::EmptyCacheDirectory);
    }
    if config.max_size_mb == 0 {
        return Err(RuntimeOptionsError::ZeroCacheSize);
    }
    Ok(())
}

fn validate_streaming_config(config: &StreamingConfig) -> Result<(), RuntimeOptionsError> {
    if config.chunk_size == 0 {
        return Err(RuntimeOptionsError::ZeroStreamingChunkSize);
    }
    Ok(())
}

fn validate_parallel_config(config: &ParallelConfig) -> Result<(), RuntimeOptionsError> {
    if matches!(config.max_threads, Some(0)) {
        return Err(RuntimeOptionsError::ZeroParallelThreadCount);
    }
    if config.min_nodes_for_parallel == 0 {
        return Err(RuntimeOptionsError::ZeroParallelNodeThreshold);
    }
    Ok(())
}

fn validate_file_load_policy(policy: &FileLoadPolicy) -> Result<(), RuntimeOptionsError> {
    if policy.max_whole_file_read_bytes == 0 {
        return Err(RuntimeOptionsError::ZeroWholeFileReadLimit);
    }
    Ok(())
}

fn validate_extension_policy(policy: &RuntimeExtensionPolicy) -> Result<(), RuntimeOptionsError> {
    match &policy.steel_scripted_transformations {
        SteelRuntimePolicy::Reject => Ok(()),
        SteelRuntimePolicy::AllowBuiltInEvaluator { policy_fingerprint } => {
            if policy_fingerprint.trim().is_empty() {
                return Err(RuntimeOptionsError::EmptySteelPolicyFingerprint);
            }
            Ok(())
        }
    }
}

fn invalid_request(error: RuntimeOptionsError) -> RuntimeError {
    RuntimeError::InvalidRequest {
        reason: error.to_string(),
    }
}

fn engine_in_memory_request(
    request: InMemoryRuntimeRequest,
) -> Result<seaglass_pipeline::runtime::InMemoryRuntimeRequest, RuntimeError> {
    Ok(seaglass_pipeline::runtime::InMemoryRuntimeRequest {
        pipeline: request.pipeline,
        input: request.input,
        options: request
            .options
            .into_engine_options()
            .map_err(invalid_request)?,
    })
}

fn engine_file_request(
    request: FileRuntimeRequest,
) -> Result<seaglass_pipeline::runtime::FileRuntimeRequest, RuntimeError> {
    Ok(seaglass_pipeline::runtime::FileRuntimeRequest {
        pipeline_path: request.pipeline_path,
        import_paths: request.import_paths,
        input_path_override: request.input_path_override,
        output_path_override: request.output_path_override,
        options: request
            .options
            .into_engine_options()
            .map_err(invalid_request)?,
        file_policy: engine_runtime_file_policy(request.file_policy),
    })
}

fn engine_prepared_file_request(
    request: PreparedFileRuntimeRequest,
) -> Result<seaglass_pipeline::runtime::PreparedFileRuntimeRequest, RuntimeError> {
    // RT-7: the prepared facade retained the effective cache configuration;
    // restore it before engine option composition so an enabled cache is
    // never re-validated without a configuration.
    let mut options = request.options;
    options.cache_config = request.cache_config;
    Ok(seaglass_pipeline::runtime::PreparedFileRuntimeRequest {
        pipeline: request.pipeline,
        options: options.into_engine_options().map_err(invalid_request)?,
    })
}

fn runtime_prepared_file_request(
    request: seaglass_pipeline::runtime::PreparedFileRuntimeRequest,
) -> PreparedFileRuntimeRequest {
    PreparedFileRuntimeRequest {
        pipeline: request.pipeline,
        options: ExecutionOptions::from(request.options),
        // RT-7: prepare_file_runtime_request restores the effective value.
        cache_config: None,
    }
}

fn engine_runtime_file_policy(policy: RuntimeFilePolicy) -> EngineRuntimeFilePolicy {
    EngineRuntimeFilePolicy {
        require_input_file: policy.require_input_file,
        require_output_file: policy.require_output_file,
        verify_input_paths: policy.verify_input_paths,
        allow_output_overwrite: policy.allow_output_overwrite,
        input_load_policy: policy.input_load_policy.map(engine_file_load_policy),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn engine_cache_config(config: &CacheConfig) -> EngineCacheConfig {
    EngineCacheConfig {
        cache_dir: config.cache_dir.clone(),
        max_size_mb: config.max_size_mb,
        expiration_seconds: config.expiration_seconds,
        compress: config.compress,
    }
}

fn engine_streaming_config(config: StreamingConfig) -> EngineStreamingConfig {
    EngineStreamingConfig {
        enabled: config.enabled,
        chunk_size: config.chunk_size,
        auto_streaming_threshold_mb: config.auto_streaming_threshold_mb,
        show_progress: config.show_progress,
        max_chunk_memory_mb: config.max_chunk_memory_mb,
    }
}

fn runtime_streaming_config(config: EngineStreamingConfig) -> StreamingConfig {
    StreamingConfig {
        enabled: config.enabled,
        chunk_size: config.chunk_size,
        auto_streaming_threshold_mb: config.auto_streaming_threshold_mb,
        show_progress: config.show_progress,
        max_chunk_memory_mb: config.max_chunk_memory_mb,
    }
}

fn engine_parallel_config(config: ParallelConfig) -> EngineParallelConfig {
    EngineParallelConfig {
        max_threads: config.max_threads,
        enabled: config.enabled,
        min_nodes_for_parallel: config.min_nodes_for_parallel,
        work_stealing: config.work_stealing,
    }
}

fn runtime_parallel_config(config: EngineParallelConfig) -> ParallelConfig {
    ParallelConfig {
        max_threads: config.max_threads,
        enabled: config.enabled,
        min_nodes_for_parallel: config.min_nodes_for_parallel,
        work_stealing: config.work_stealing,
    }
}

fn engine_file_load_policy(policy: FileLoadPolicy) -> EngineFileLoadPolicy {
    EngineFileLoadPolicy {
        approved_roots: policy.approved_roots,
        max_whole_file_read_bytes: policy.max_whole_file_read_bytes,
    }
}

fn runtime_file_load_policy(policy: EngineFileLoadPolicy) -> FileLoadPolicy {
    FileLoadPolicy {
        approved_roots: policy.approved_roots,
        max_whole_file_read_bytes: policy.max_whole_file_read_bytes,
    }
}

fn engine_execution_facts(facts: ExecutionFacts) -> EngineExecutionFacts {
    EngineExecutionFacts {
        first_input_file_size_bytes: facts.first_input_file_size_bytes,
        first_input_file_size_source: engine_fact_source(facts.first_input_file_size_source),
        first_input_file_size_unavailable_reason: facts.first_input_file_size_unavailable_reason,
        streaming_chunk_estimate: engine_streaming_chunk_estimate(facts.streaming_chunk_estimate),
        streaming_progress: engine_streaming_progress_facts(facts.streaming_progress),
        file_artifacts: facts
            .file_artifacts
            .into_iter()
            .map(engine_file_artifact_fact)
            .collect(),
    }
}

fn runtime_execution_facts(facts: EngineExecutionFacts) -> ExecutionFacts {
    ExecutionFacts {
        first_input_file_size_bytes: facts.first_input_file_size_bytes,
        first_input_file_size_source: runtime_fact_source(facts.first_input_file_size_source),
        first_input_file_size_unavailable_reason: facts.first_input_file_size_unavailable_reason,
        streaming_chunk_estimate: runtime_streaming_chunk_estimate(facts.streaming_chunk_estimate),
        streaming_progress: runtime_streaming_progress_facts(facts.streaming_progress),
        file_artifacts: facts
            .file_artifacts
            .into_iter()
            .map(runtime_file_artifact_fact)
            .collect(),
    }
}

fn engine_fact_source(source: FactSource) -> EngineFactSource {
    match source {
        FactSource::NotSupplied => EngineFactSource::NotSupplied,
        FactSource::CallerSupplied => EngineFactSource::CallerSupplied,
        FactSource::CapturedAtShell => EngineFactSource::CapturedAtShell,
    }
}

fn runtime_fact_source(source: EngineFactSource) -> FactSource {
    match source {
        EngineFactSource::NotSupplied => FactSource::NotSupplied,
        EngineFactSource::CallerSupplied => FactSource::CallerSupplied,
        EngineFactSource::CapturedAtShell => FactSource::CapturedAtShell,
    }
}

fn engine_streaming_chunk_estimate(
    estimate: StreamingChunkEstimate,
) -> EngineStreamingChunkEstimate {
    match estimate {
        StreamingChunkEstimate::Known { chunks } => EngineStreamingChunkEstimate::Known { chunks },
        StreamingChunkEstimate::Unknown { reason } => {
            EngineStreamingChunkEstimate::Unknown { reason }
        }
    }
}

fn runtime_streaming_chunk_estimate(
    estimate: EngineStreamingChunkEstimate,
) -> StreamingChunkEstimate {
    match estimate {
        EngineStreamingChunkEstimate::Known { chunks } => StreamingChunkEstimate::Known { chunks },
        EngineStreamingChunkEstimate::Unknown { reason } => {
            StreamingChunkEstimate::Unknown { reason }
        }
    }
}

fn engine_streaming_progress_facts(facts: StreamingProgressFacts) -> EngineStreamingProgressFacts {
    EngineStreamingProgressFacts {
        source_byte_count: facts.source_byte_count,
        row_count: facts.row_count,
        chunk_row_count: facts.chunk_row_count,
        estimate_method: engine_streaming_progress_estimate_method(facts.estimate_method),
        approximate: facts.approximate,
        unknown_reason: facts.unknown_reason,
    }
}

fn runtime_streaming_progress_facts(facts: EngineStreamingProgressFacts) -> StreamingProgressFacts {
    StreamingProgressFacts {
        source_byte_count: facts.source_byte_count,
        row_count: facts.row_count,
        chunk_row_count: facts.chunk_row_count,
        estimate_method: runtime_streaming_progress_estimate_method(facts.estimate_method),
        approximate: facts.approximate,
        unknown_reason: facts.unknown_reason,
    }
}

fn engine_streaming_progress_estimate_method(
    method: StreamingProgressEstimateMethod,
) -> EngineStreamingProgressEstimateMethod {
    match method {
        StreamingProgressEstimateMethod::NotSupplied => {
            EngineStreamingProgressEstimateMethod::NotSupplied
        }
        StreamingProgressEstimateMethod::ByteMetadata => {
            EngineStreamingProgressEstimateMethod::ByteMetadata
        }
        StreamingProgressEstimateMethod::RowCount => {
            EngineStreamingProgressEstimateMethod::RowCount
        }
        StreamingProgressEstimateMethod::Unknown => EngineStreamingProgressEstimateMethod::Unknown,
    }
}

fn runtime_streaming_progress_estimate_method(
    method: EngineStreamingProgressEstimateMethod,
) -> StreamingProgressEstimateMethod {
    match method {
        EngineStreamingProgressEstimateMethod::NotSupplied => {
            StreamingProgressEstimateMethod::NotSupplied
        }
        EngineStreamingProgressEstimateMethod::ByteMetadata => {
            StreamingProgressEstimateMethod::ByteMetadata
        }
        EngineStreamingProgressEstimateMethod::RowCount => {
            StreamingProgressEstimateMethod::RowCount
        }
        EngineStreamingProgressEstimateMethod::Unknown => StreamingProgressEstimateMethod::Unknown,
    }
}

fn engine_file_artifact_fact(fact: FileArtifactFact) -> EngineFileArtifactFact {
    EngineFileArtifactFact {
        direction: engine_file_artifact_direction(fact.direction),
        format: fact.format,
        platform: fact.platform,
        artifact_identity: fact.artifact_identity,
        support_decision: fact.support_decision,
        digest_algorithm: fact.digest_algorithm,
        digest_hex: fact.digest_hex,
        unavailable_reason: fact.unavailable_reason,
    }
}

fn runtime_file_artifact_fact(fact: EngineFileArtifactFact) -> FileArtifactFact {
    FileArtifactFact {
        direction: runtime_file_artifact_direction(fact.direction),
        format: fact.format,
        platform: fact.platform,
        artifact_identity: fact.artifact_identity,
        support_decision: fact.support_decision,
        digest_algorithm: fact.digest_algorithm,
        digest_hex: fact.digest_hex,
        unavailable_reason: fact.unavailable_reason,
    }
}

fn engine_file_artifact_direction(direction: FileArtifactDirection) -> EngineFileArtifactDirection {
    match direction {
        FileArtifactDirection::Source => EngineFileArtifactDirection::Source,
        FileArtifactDirection::Sink => EngineFileArtifactDirection::Sink,
    }
}

fn runtime_file_artifact_direction(
    direction: EngineFileArtifactDirection,
) -> FileArtifactDirection {
    match direction {
        EngineFileArtifactDirection::Source => FileArtifactDirection::Source,
        EngineFileArtifactDirection::Sink => FileArtifactDirection::Sink,
    }
}

fn engine_extension_policy(policy: RuntimeExtensionPolicy) -> EngineRuntimeExtensionPolicy {
    EngineRuntimeExtensionPolicy {
        steel_scripted_transformations: engine_steel_policy(policy.steel_scripted_transformations),
    }
}

fn runtime_extension_policy(policy: EngineRuntimeExtensionPolicy) -> RuntimeExtensionPolicy {
    RuntimeExtensionPolicy {
        steel_scripted_transformations: runtime_steel_policy(policy.steel_scripted_transformations),
    }
}

fn engine_steel_policy(policy: SteelRuntimePolicy) -> EngineSteelRuntimePolicy {
    match policy {
        SteelRuntimePolicy::Reject => EngineSteelRuntimePolicy::Reject,
        SteelRuntimePolicy::AllowBuiltInEvaluator { policy_fingerprint } => {
            EngineSteelRuntimePolicy::AllowBuiltInEvaluator { policy_fingerprint }
        }
    }
}

fn runtime_steel_policy(policy: EngineSteelRuntimePolicy) -> SteelRuntimePolicy {
    match policy {
        EngineSteelRuntimePolicy::Reject => SteelRuntimePolicy::Reject,
        EngineSteelRuntimePolicy::AllowBuiltInEvaluator { policy_fingerprint } => {
            SteelRuntimePolicy::AllowBuiltInEvaluator { policy_fingerprint }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn max_output_rows_propagates_to_engine_options() {
        let options = ExecutionOptions {
            max_output_rows: Some(2_000_000),
            ..ExecutionOptions::default()
        };
        let engine = options
            .into_engine_options()
            .expect("default runtime options should convert");
        assert_eq!(engine.max_output_rows, Some(2_000_000));
        assert_eq!(engine.max_output_estimated_bytes, None);
    }

    const CACHE_DIR: &str = "target/runtime-cache";
    const CACHE_SIZE_MB: u64 = 16;
    const CACHE_EXPIRATION_SECONDS: u64 = 60;
    const STREAMING_CHUNK_SIZE: u32 = 128;
    const STREAMING_THRESHOLD_MB: u64 = 8;
    const STREAMING_CHUNK_MEMORY_MB: u64 = 32;
    const PARALLEL_THREADS: u32 = 2;
    const PARALLEL_NODE_THRESHOLD: u32 = 3;
    const FILE_READ_LIMIT_BYTES: u64 = 4096;
    const POLICY_FINGERPRINT: &str = "runtime-policy-v1";
    const PROOF_YEAR: i32 = 2026;
    const PROOF_MONTH: u32 = 5;
    const PROOF_DAY: u32 = 5;
    const PROOF_HOUR: u32 = 12;
    const PROOF_MINUTE: u32 = 30;
    const PROOF_SECOND: u32 = 45;
    const PROOF_FILE_SIZE_BYTES: u64 = 128;
    const PROOF_CHUNK_COUNT: usize = 4;
    const PROOF_DIGEST_HEX: &str =
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn deterministic_request_builds_complete_proof_options() {
        let facts = complete_proof_facts();
        let request = DeterministicExecutionRequest::new(
            proof_timestamp(),
            facts.clone(),
            ExecutionOptions::new(),
        )
        .expect("complete runtime proof request should build");

        assert_eq!(request.execution_timestamp(), proof_timestamp());
        assert_eq!(request.facts(), &facts);
        assert!(request.options().require_explicit_execution_timestamp);
        assert_eq!(
            request.options().execution_timestamp,
            Some(proof_timestamp())
        );
        assert_eq!(request.options().execution_facts.as_ref(), Some(&facts));
    }

    #[test]
    fn deterministic_request_rejects_missing_timestamp() {
        let mut options = ExecutionOptions::new();
        options.execution_facts = Some(complete_proof_facts());

        let error = DeterministicExecutionRequest::from_options(options)
            .expect_err("missing timestamp should fail closed");

        assert_eq!(
            error,
            DeterministicExecutionRequestError::MissingExecutionTimestamp
        );
    }

    #[test]
    fn deterministic_request_rejects_missing_facts() {
        let mut options = ExecutionOptions::new();
        options.execution_timestamp = Some(proof_timestamp());

        let error = DeterministicExecutionRequest::from_options(options)
            .expect_err("missing facts should fail closed");

        assert_eq!(
            error,
            DeterministicExecutionRequestError::MissingExecutionFacts
        );
    }

    #[test]
    fn deterministic_request_rejects_malformed_facts() {
        let mut facts = complete_proof_facts();
        facts.file_artifacts[0].digest_algorithm = None;

        let error =
            DeterministicExecutionRequest::new(proof_timestamp(), facts, ExecutionOptions::new())
                .expect_err("unpaired artifact digest should fail closed");

        assert_eq!(
            error,
            DeterministicExecutionRequestError::MalformedExecutionFacts {
                reason: UNPAIRED_ARTIFACT_DIGEST.to_string(),
            }
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn runtime_options_convert_valid_configuration_to_executor_options() {
        let options = valid_runtime_options();

        let engine = options
            .clone()
            .into_engine_options()
            .expect("valid options should convert");

        assert!(engine.cache.is_enabled());
        assert_eq!(engine.enable_cache, options.enable_cache);
        assert_eq!(
            engine.streaming_config.is_some(),
            options.streaming_config.is_some()
        );
        assert_eq!(
            engine.parallel_config.is_some(),
            options.parallel_config.is_some()
        );
        assert_eq!(
            engine.execution_facts.is_some(),
            options.execution_facts.is_some()
        );
    }

    #[test]
    fn runtime_extension_policy_fingerprint_matches_executor_adapter() {
        let policy =
            RuntimeExtensionPolicy::allow_steel_scripted_transformations(POLICY_FINGERPRINT);
        let engine_policy = engine_extension_policy(policy.clone());

        assert_eq!(policy.fingerprint(), engine_policy.fingerprint());
    }

    #[test]
    fn runtime_options_reject_empty_steel_policy_fingerprint() {
        let mut options = ExecutionOptions::new();
        options.extension_policy =
            RuntimeExtensionPolicy::allow_steel_scripted_transformations(" ");

        let error = options
            .into_engine_options()
            .expect_err("empty Steel policy fingerprint should fail closed");

        assert_eq!(error, RuntimeOptionsError::EmptySteelPolicyFingerprint);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn runtime_options_reject_enabled_cache_without_configuration() {
        let mut options = ExecutionOptions::new();
        options.enable_cache = true;

        let error = options
            .into_engine_options()
            .expect_err("enabled cache without configuration should fail closed");

        assert_eq!(error, RuntimeOptionsError::EnabledCacheMissingConfiguration);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn runtime_options_reject_zero_cache_size() {
        let mut options = ExecutionOptions::new();
        options.enable_cache = true;
        options.cache_config = Some(CacheConfig {
            cache_dir: PathBuf::from(CACHE_DIR),
            max_size_mb: 0,
            expiration_seconds: CACHE_EXPIRATION_SECONDS,
            compress: true,
        });

        let error = options
            .into_engine_options()
            .expect_err("zero cache size should fail closed");

        assert_eq!(error, RuntimeOptionsError::ZeroCacheSize);
    }

    #[test]
    fn runtime_options_reject_zero_streaming_chunk_size() {
        let mut options = ExecutionOptions::new();
        options.streaming_config = Some(StreamingConfig {
            enabled: true,
            chunk_size: 0,
            auto_streaming_threshold_mb: STREAMING_THRESHOLD_MB,
            show_progress: false,
            max_chunk_memory_mb: STREAMING_CHUNK_MEMORY_MB,
        });

        let error = options
            .into_engine_options()
            .expect_err("zero streaming chunk size should fail closed");

        assert_eq!(error, RuntimeOptionsError::ZeroStreamingChunkSize);
    }

    fn proof_timestamp() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(
            PROOF_YEAR,
            PROOF_MONTH,
            PROOF_DAY,
            PROOF_HOUR,
            PROOF_MINUTE,
            PROOF_SECOND,
        )
        .single()
        .expect("fixed proof timestamp should be valid")
    }

    fn complete_proof_facts() -> ExecutionFacts {
        ExecutionFacts {
            first_input_file_size_bytes: Some(PROOF_FILE_SIZE_BYTES),
            first_input_file_size_source: FactSource::CallerSupplied,
            first_input_file_size_unavailable_reason: None,
            streaming_chunk_estimate: StreamingChunkEstimate::Known {
                chunks: PROOF_CHUNK_COUNT,
            },
            streaming_progress: StreamingProgressFacts {
                source_byte_count: Some(PROOF_FILE_SIZE_BYTES),
                row_count: None,
                chunk_row_count: None,
                estimate_method: StreamingProgressEstimateMethod::ByteMetadata,
                approximate: true,
                unknown_reason: Some("input row count not supplied".to_string()),
            },
            file_artifacts: vec![FileArtifactFact {
                direction: FileArtifactDirection::Source,
                format: "csv".to_string(),
                platform: "native".to_string(),
                artifact_identity: "runtime-fixture.csv".to_string(),
                support_decision: "supported".to_string(),
                digest_algorithm: Some("blake3-256".to_string()),
                digest_hex: Some(PROOF_DIGEST_HEX.to_string()),
                unavailable_reason: None,
            }],
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn valid_runtime_options() -> ExecutionOptions {
        ExecutionOptions {
            skip_unchanged: true,
            verbose: true,
            enable_cache: true,
            cache_config: Some(CacheConfig {
                cache_dir: PathBuf::from(CACHE_DIR),
                max_size_mb: CACHE_SIZE_MB,
                expiration_seconds: CACHE_EXPIRATION_SECONDS,
                compress: true,
            }),
            enable_streaming: true,
            streaming_config: Some(StreamingConfig {
                enabled: true,
                chunk_size: STREAMING_CHUNK_SIZE,
                auto_streaming_threshold_mb: STREAMING_THRESHOLD_MB,
                show_progress: true,
                max_chunk_memory_mb: STREAMING_CHUNK_MEMORY_MB,
            }),
            track_memory: true,
            enable_type_inference: true,
            dry_run: true,
            enable_memory_budget: true,
            memory_budget_mb: Some(CACHE_SIZE_MB as usize),
            max_output_rows: Some(2_000_000),
            enable_parallel: true,
            parallel_config: Some(ParallelConfig {
                max_threads: Some(PARALLEL_THREADS),
                enabled: true,
                min_nodes_for_parallel: PARALLEL_NODE_THRESHOLD,
                work_stealing: true,
            }),
            fully_lazy_execution: false,
            allow_output_overwrite: false,
            input_load_policy: Some(FileLoadPolicy::new(
                vec![PathBuf::from(".")],
                FILE_READ_LIMIT_BYTES,
            )),
            execution_timestamp: None,
            execution_facts: Some(ExecutionFacts::default()),
            require_explicit_execution_timestamp: false,
            extension_policy: RuntimeExtensionPolicy::allow_steel_scripted_transformations(
                POLICY_FINGERPRINT,
            ),
        }
    }
}
