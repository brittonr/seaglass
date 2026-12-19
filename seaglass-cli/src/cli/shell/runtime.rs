mod options;
mod provider;

pub(crate) use options::current_epoch_secs_boundary;

type Outcome<T> = crate::cli::errors::Result<T>;
type Timestamp = chrono::DateTime<chrono::Utc>;
type CoreOptions = seaglass_runtime::ExecutionOptions;
type ExtensionPolicy = seaglass_runtime::RuntimeExtensionPolicy;
type FileRequest = seaglass_runtime::FileRuntimeRequest;
type FilePolicy = seaglass_runtime::RuntimeFilePolicy;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionRequest {
    pub pipeline_path: std::path::PathBuf,
    pub import_paths: Vec<std::path::PathBuf>,
    pub input_path_override: Option<std::path::PathBuf>,
    pub output_path_override: Option<std::path::PathBuf>,
    pub rejected_output_override: Option<std::path::PathBuf>,
    pub on_failure_override: Option<seaglass_types::pipeline::config::ValidationFailureMode>,
    pub options: ExecutionOptions,
    pub provider_host: Option<seaglass_registry_model::ProviderHostCapability>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionOptions {
    pub skip_unchanged: bool,
    pub verbose: bool,
    pub enable_cache: bool,
    pub cache_dir: Option<std::path::PathBuf>,
    pub track_memory: bool,
    pub enable_type_inference: bool,
    pub dry_run: bool,
    pub enable_memory_budget: bool,
    pub memory_budget_mb: Option<usize>,
    pub max_output_rows: Option<usize>,
    pub enable_streaming: bool,
    pub streaming_chunk_rows: Option<usize>,
    pub streaming_threshold_mb: Option<usize>,
    pub enable_parallel: bool,
    pub parallel_threads: Option<u32>,
    pub no_lazy: bool,
    pub allow_output_overwrite: bool,
    pub execution_timestamp: Option<Timestamp>,
    pub require_explicit_execution_timestamp: bool,
    pub warnings: Vec<String>,
}

impl ExecutionRequest {
    pub fn from_matches(matches: &clap::ArgMatches) -> Outcome<Self> {
        Ok(Self {
            pipeline_path: std::path::PathBuf::from(super::args::required_string(
                matches, "pipeline",
            )?),
            import_paths: super::args::lib_paths_from_matches(matches)?,
            input_path_override: super::args::optional_path(matches, "input"),
            output_path_override: super::args::optional_path(matches, "output"),
            rejected_output_override: super::args::optional_path(matches, "rejected-output"),
            on_failure_override: super::args::validation_failure_mode(matches)?,
            options: ExecutionOptions::from_matches(matches)?,
            provider_host: provider::matches::from_matches(matches)?,
        })
    }

    pub fn into_file_runtime_request(self) -> FileRequest {
        let allow_output_overwrite = self.options.allow_output_overwrite;
        let mut options = self.options.into_execution_options();
        options.provider_host = self.provider_host;
        FileRequest {
            pipeline_path: self.pipeline_path,
            import_paths: self.import_paths,
            input_path_override: self.input_path_override,
            output_path_override: self.output_path_override,
            rejected_output_override: self.rejected_output_override,
            on_failure_override: self.on_failure_override,
            options,
            file_policy: runtime_file_policy(allow_output_overwrite),
        }
    }
}

const fn runtime_file_policy(allow_output_overwrite: bool) -> FilePolicy {
    FilePolicy {
        require_input_file: true,
        require_output_file: true,
        verify_input_paths: true,
        allow_output_overwrite,
        input_load_policy: None,
    }
}

impl ExecutionOptions {
    pub fn from_matches(matches: &clap::ArgMatches) -> Outcome<Self> {
        options::options_from_matches(matches)
    }

    pub fn into_execution_options(self) -> CoreOptions {
        let streaming_config = options::streaming_config(&self);
        let parallel_config = options::parallel_config(&self);
        let cache_config = options::cache_config(&self);
        CoreOptions {
            skip_unchanged: self.skip_unchanged,
            verbose: self.verbose,
            enable_cache: self.enable_cache,
            cache_config,
            enable_streaming: self.enable_streaming,
            streaming_config,
            track_memory: self.track_memory,
            enable_type_inference: self.enable_type_inference,
            dry_run: self.dry_run,
            enable_memory_budget: self.enable_memory_budget,
            memory_budget_mb: self.memory_budget_mb,
            max_output_rows: self.max_output_rows,
            enable_parallel: self.enable_parallel,
            parallel_config,
            fully_lazy_execution: !self.no_lazy,
            allow_output_overwrite: self.allow_output_overwrite,
            input_load_policy: None,
            execution_timestamp: self.execution_timestamp,
            execution_facts: None,
            require_explicit_execution_timestamp: self.require_explicit_execution_timestamp,
            extension_policy: ExtensionPolicy::new(),
            provider_host: None,
        }
    }

    #[allow(
        dead_code,
        reason = "the compatibility CLI compiles this shared shell alongside runner binaries"
    )]
    pub fn log_warnings(&self) {
        for warning in &self.warnings {
            tracing::warn!("{}", warning);
        }
    }
}

#[cfg(test)]
mod tests;
