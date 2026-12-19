/// In-memory embedded execution request.
#[derive(Debug, Clone)]
pub struct InMemoryRuntimeRequest {
    /// Durable pipeline payload supplied by the host application.
    pub pipeline: seaglass_kernel::pipeline::spec::PipelineSpec,
    /// Caller-owned backend-neutral input data.
    pub input: seaglass_pipeline::runtime::RuntimeTable,
    /// Runtime-owned options for this run.
    pub options: super::second::ExecutionOptions,
}

/// File-driven headless execution request.
#[derive(Debug, Clone)]
pub struct FileRuntimeRequest {
    /// Pipeline file to load.
    pub pipeline_path: std::path::PathBuf,
    /// Nickel import paths used when `pipeline_path` is `.ncl`.
    pub import_paths: Vec<std::path::PathBuf>,
    /// Optional input file override applied after loading the durable payload.
    pub input_path_override: Option<std::path::PathBuf>,
    /// Optional output file override applied after loading the durable payload.
    pub output_path_override: Option<std::path::PathBuf>,
    /// Optional rejected-rows output override.
    pub rejected_output_override: Option<std::path::PathBuf>,
    /// Optional failing-row policy override.
    pub on_failure_override: Option<seaglass_types::pipeline::config::ValidationFailureMode>,
    /// Runtime-owned options for this run.
    pub options: super::second::ExecutionOptions,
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
    pub input_load_policy: Option<super::first::FileLoadPolicy>,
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
    pub pipeline: seaglass_kernel::pipeline::spec::PipelineSpec,
    /// Runtime-owned options with file-loading policy resolved.
    pub options: super::second::ExecutionOptions,
    /// Effective cache policy retained across the prepare/execute round-trip
    /// (RT-7: prevents EnabledCacheMissingConfiguration on execution).
    pub cache_config: Option<super::first::CacheConfig>,
}

/// Execute a durable pipeline with caller-supplied in-memory input data.
pub fn execute_in_memory(
    request: InMemoryRuntimeRequest,
) -> Result<
    seaglass_pipeline::runtime::RuntimeExecutionResult,
    seaglass_pipeline::runtime::RuntimeError,
> {
    let request = super::sixth::engine_in_memory_request(request)?;
    seaglass_pipeline::runtime::execute_in_memory(request)
}

/// Execute a durable pipeline with an optional in-memory input table.
///
/// Pass `input = None` when the pipeline reads from host-authorized provider sources
/// (`source_endpoint` / `source_endpoints`) or declared input files.
pub fn execute_spec_with_optional_input(
    pipeline: seaglass_kernel::pipeline::spec::PipelineSpec,
    input: Option<seaglass_pipeline::runtime::RuntimeTable>,
    options: super::second::ExecutionOptions,
) -> Result<
    seaglass_pipeline::runtime::RuntimeExecutionResult,
    seaglass_pipeline::runtime::RuntimeError,
> {
    let engine_options = options
        .into_engine_options()
        .map_err(super::fifth::invalid_request)?;
    seaglass_pipeline::runtime::execute_spec_with_optional_input(pipeline, input, engine_options)
}

/// Preflight a durable pipeline with caller-supplied in-memory input metadata.
pub fn preflight_in_memory(
    request: InMemoryRuntimeRequest,
) -> Result<
    seaglass_pipeline::runtime::RuntimePreflightResult,
    seaglass_pipeline::runtime::RuntimeError,
> {
    let request = super::sixth::engine_in_memory_request(request)?;
    seaglass_pipeline::runtime::preflight_in_memory(request)
}

/// Load, validate, and prepare a file-driven runtime request without executing it.
pub fn prepare_file_runtime_request(
    request: FileRuntimeRequest,
) -> Result<PreparedFileRuntimeRequest, seaglass_pipeline::runtime::RuntimeError> {
    // RT-7: the facade<=>engine options round-trip collapses `cache_config`
    // to `None` (see From<EngineExecutionOptions>). Capture it before the
    // conversion and restore it on the prepared facade request so execute can
    // re-compose the cache instead of failing with EnabledCacheMissingConfiguration.
    let cache_config = request.options.cache_config.clone();
    let request = super::sixth::engine_file_request(request)?;
    let prepared = seaglass_pipeline::runtime::prepare_file_runtime_request(request)?;
    let mut facade = super::sixth::runtime_prepared_file_request(prepared);
    facade.cache_config = cache_config;
    Ok(facade)
}

/// Execute a prepared file-driven runtime request.
pub fn execute_prepared_file(
    request: PreparedFileRuntimeRequest,
) -> Result<
    seaglass_pipeline::runtime::RuntimeExecutionResult,
    seaglass_pipeline::runtime::RuntimeError,
> {
    let request = super::sixth::engine_prepared_file_request(request)?;
    seaglass_pipeline::runtime::execute_prepared_file(request)
}

/// Preflight a prepared file-driven runtime request without executing nodes.
pub fn preflight_prepared_file(
    request: PreparedFileRuntimeRequest,
) -> Result<
    seaglass_pipeline::runtime::RuntimePreflightResult,
    seaglass_pipeline::runtime::RuntimeError,
> {
    let request = super::sixth::engine_prepared_file_request(request)?;
    seaglass_pipeline::runtime::preflight_prepared_file(request)
}

/// Load and execute a pipeline file through the embedded runtime facade.
pub fn execute_file(
    request: FileRuntimeRequest,
) -> Result<
    seaglass_pipeline::runtime::RuntimeExecutionResult,
    seaglass_pipeline::runtime::RuntimeError,
> {
    let prepared = prepare_file_runtime_request(request)?;
    execute_prepared_file(prepared)
}

/// Load and preflight a pipeline file through the embedded runtime facade.
pub fn preflight_file(
    request: FileRuntimeRequest,
) -> Result<
    seaglass_pipeline::runtime::RuntimePreflightResult,
    seaglass_pipeline::runtime::RuntimeError,
> {
    let prepared = prepare_file_runtime_request(request)?;
    preflight_prepared_file(prepared)
}
