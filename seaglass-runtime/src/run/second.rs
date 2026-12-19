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
    pub cache_config: Option<super::first::CacheConfig>,
    /// Enable streaming mode for large files.
    pub enable_streaming: bool,
    /// Streaming configuration.
    pub streaming_config: Option<super::first::StreamingConfig>,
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
    pub parallel_config: Option<super::first::ParallelConfig>,
    /// Enable fully lazy execution.
    pub fully_lazy_execution: bool,
    /// Permit atomic replacement of an existing native output file.
    pub allow_output_overwrite: bool,
    /// Native file-loading policy for path approval and whole-file read limits.
    pub input_load_policy: Option<super::first::FileLoadPolicy>,
    /// Semantic execution timestamp supplied by the shell boundary.
    pub execution_timestamp: Option<chrono::DateTime<chrono::Utc>>,
    /// Replay/planner facts supplied by the caller or captured by shell helpers.
    pub execution_facts: Option<super::first::ExecutionFacts>,
    /// Require callers to provide `execution_timestamp` instead of using a shell fallback.
    pub require_explicit_execution_timestamp: bool,
    /// Request-scoped extension policy for optional evaluator components.
    pub extension_policy: super::first::RuntimeExtensionPolicy,
    /// Caller-owned provider endpoint host; durable requests cannot enable this.
    pub provider_host: Option<seaglass_registry_model::ProviderHostCapability>,
}

impl ExecutionOptions {
    pub fn new() -> Self {
        Self::default()
    }

    /// Attach a caller-owned provider endpoint host capability to these execution options.
    pub fn with_provider_host(
        mut self,
        provider_host: seaglass_registry_model::ProviderHostCapability,
    ) -> Self {
        self.provider_host = Some(provider_host);
        self
    }

    pub(crate) fn into_engine_options(
        self,
    ) -> Result<seaglass_pipeline::executor::ExecutionOptions, super::fifth::RuntimeOptionsError>
    {
        super::fifth::validate_execution_options(&self)?;
        let cache = super::fifth::compose_cache(self.enable_cache, self.cache_config.as_ref())?;
        Ok(seaglass_pipeline::executor::ExecutionOptions {
            skip_unchanged: self.skip_unchanged,
            verbose: self.verbose,
            enable_cache: self.enable_cache,
            cache,
            enable_streaming: self.enable_streaming,
            streaming_config: self
                .streaming_config
                .map(super::sixth::engine_streaming_config),
            track_memory: self.track_memory,
            enable_type_inference: self.enable_type_inference,
            dry_run: self.dry_run,
            enable_memory_budget: self.enable_memory_budget,
            memory_budget_mb: self.memory_budget_mb,
            max_output_rows: self.max_output_rows,
            max_output_estimated_bytes: None,
            enable_parallel: self.enable_parallel,
            parallel_config: self
                .parallel_config
                .map(super::sixth::engine_parallel_config),
            fully_lazy_execution: self.fully_lazy_execution,
            allow_output_overwrite: self.allow_output_overwrite,
            input_load_policy: self
                .input_load_policy
                .map(super::sixth::engine_file_load_policy),
            execution_timestamp: self.execution_timestamp,
            execution_facts: self
                .execution_facts
                .map(super::sixth::engine_execution_facts),
            require_explicit_execution_timestamp: self.require_explicit_execution_timestamp,
            extension_policy: super::seventh::engine_extension_policy(self.extension_policy),
            provider_host: self.provider_host,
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
            extension_policy: super::first::RuntimeExtensionPolicy::default(),
            provider_host: None,
        }
    }
}

impl From<seaglass_pipeline::executor::ExecutionOptions> for ExecutionOptions {
    fn from(options: seaglass_pipeline::executor::ExecutionOptions) -> Self {
        Self {
            skip_unchanged: options.skip_unchanged,
            verbose: options.verbose,
            enable_cache: options.enable_cache,
            cache_config: None,
            enable_streaming: options.enable_streaming,
            streaming_config: options
                .streaming_config
                .map(super::sixth::runtime_streaming_config),
            track_memory: options.track_memory,
            enable_type_inference: options.enable_type_inference,
            dry_run: options.dry_run,
            enable_memory_budget: options.enable_memory_budget,
            memory_budget_mb: options.memory_budget_mb,
            max_output_rows: options.max_output_rows,
            enable_parallel: options.enable_parallel,
            parallel_config: options
                .parallel_config
                .map(super::sixth::runtime_parallel_config),
            fully_lazy_execution: options.fully_lazy_execution,
            allow_output_overwrite: options.allow_output_overwrite,
            input_load_policy: options
                .input_load_policy
                .map(super::sixth::runtime_file_load_policy),
            execution_timestamp: options.execution_timestamp,
            execution_facts: options
                .execution_facts
                .map(super::sixth::runtime_execution_facts),
            require_explicit_execution_timestamp: options.require_explicit_execution_timestamp,
            extension_policy: super::seventh::runtime_extension_policy(options.extension_policy),
            provider_host: options.provider_host,
        }
    }
}
