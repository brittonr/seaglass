type Outcome<T> = crate::cli::errors::Result<T>;
type Timestamp = chrono::DateTime<chrono::Utc>;
type CliPlanError = seaglass_command_model::cli_plan::CommandPlanError;
type CoreOptions = seaglass_runtime::ExecutionOptions;
type ExecutionOptionFacts = seaglass_command_model::cli_plan::ExecutionOptionFacts;
type ExecutionOptionsPlan = seaglass_command_model::cli_plan::ExecutionOptionsPlan;
type ExtensionPolicy = seaglass_runtime::RuntimeExtensionPolicy;
type FileRequest = seaglass_runtime::FileRuntimeRequest;
type FilePolicy = seaglass_runtime::RuntimeFilePolicy;

const DEFAULT_CACHE_DIR: &str = ".seaglass_cache";
const DEFAULT_CACHE_SIZE_MB: u64 = 1000;
const DEFAULT_CACHE_EXPIRATION_SECONDS: u64 = 86_400;
const DEFAULT_STREAMING_CHUNK_SIZE: usize = 10_000;
const DEFAULT_STREAMING_THRESHOLD_MB: usize = 100;
const DEFAULT_STREAMING_CHUNK_MEMORY_MB: u64 = 50;
const DEFAULT_PARALLEL_MIN_NODES: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionRequest {
    pub pipeline_path: std::path::PathBuf,
    pub import_paths: Vec<std::path::PathBuf>,
    pub input_path_override: Option<std::path::PathBuf>,
    pub output_path_override: Option<std::path::PathBuf>,
    pub options: ExecutionOptions,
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
            options: ExecutionOptions::from_matches(matches)?,
        })
    }

    pub fn into_file_runtime_request(self) -> FileRequest {
        let allow_output_overwrite = self.options.allow_output_overwrite;
        FileRequest {
            pipeline_path: self.pipeline_path,
            import_paths: self.import_paths,
            input_path_override: self.input_path_override,
            output_path_override: self.output_path_override,
            options: self.options.into_execution_options(),
            file_policy: runtime_file_policy(allow_output_overwrite),
        }
    }
}

fn runtime_file_policy(allow_output_overwrite: bool) -> FilePolicy {
    FilePolicy {
        require_input_file: true,
        require_output_file: true,
        verify_input_paths: true,
        allow_output_overwrite,
        input_load_policy: None,
    }
}

#[allow(unknown_lints)]
#[allow(
    ambient_clock,
    reason = "CLI shell captures semantic execution timestamp before calling deterministic runtime core"
)]
fn execution_timestamp_boundary() -> Timestamp {
    chrono::Utc::now()
}

fn parse_execution_timestamp(
    matches: &clap::ArgMatches,
    has_audit_receipt_arg: bool,
    warnings: &mut Vec<String>,
) -> Outcome<Option<Timestamp>> {
    if has_audit_receipt_arg {
        return super::args::parse_execution_timestamp_if_present(matches).map_err(|message| {
            crate::cli::errors::Error::InvalidArguments {
                message: message.replace(
                    "Falling back to shell-captured time.",
                    "Audit receipts require a valid explicit --execution-timestamp.",
                ),
            }
        });
    }
    Ok(
        super::args::parse_execution_timestamp_if_present(matches).unwrap_or_else(|warning| {
            warnings.push(warning);
            None
        }),
    )
}

fn plan_error_to_cli(error: CliPlanError) -> crate::cli::errors::Error {
    crate::cli::errors::Error::InvalidArguments {
        message: error.to_string(),
    }
}

impl ExecutionOptions {
    pub fn from_matches(matches: &clap::ArgMatches) -> Outcome<Self> {
        let mut warnings = Vec::new();
        let streaming_chunk_rows =
            super::args::parse_optional_usize(matches, "streaming-chunk-size").unwrap_or_else(
                |warning| {
                    warnings.push(warning);
                    None
                },
            );
        let streaming_threshold_mb =
            super::args::parse_optional_usize(matches, "streaming-threshold-mb").unwrap_or_else(
                |warning| {
                    warnings.push(warning);
                    None
                },
            );
        let memory_budget_mb = super::args::parse_optional_usize(matches, "memory-budget-mb")
            .unwrap_or_else(|warning| {
                warnings.push(warning);
                None
            });
        let max_output_rows = super::args::parse_optional_usize(matches, "max-output-rows")
            .unwrap_or_else(|warning| {
                warnings.push(warning);
                None
            });
        let parallel_threads = super::args::parse_optional_u32(matches, "parallel-threads")
            .unwrap_or_else(|warning| {
                warnings.push(warning);
                None
            });
        let has_audit_receipt_arg = matches.contains_id("audit-receipt")
            && matches
                .try_get_one::<String>("audit-receipt")
                .ok()
                .flatten()
                .is_some();
        let explicit_execution_timestamp =
            parse_execution_timestamp(matches, has_audit_receipt_arg, &mut warnings)?;
        let shell_execution_timestamp = if explicit_execution_timestamp.is_some() {
            None
        } else {
            Some(execution_timestamp_boundary())
        };
        let facts = ExecutionOptionFacts {
            skip_unchanged: super::args::flag(matches, "skip-unchanged"),
            verbose: super::args::flag(matches, "verbose"),
            enable_cache: super::args::flag(matches, "enable-cache"),
            cache_dir: super::args::optional_path(matches, "cache-dir"),
            track_memory: super::args::flag(matches, "track-memory"),
            enable_type_inference: super::args::flag(matches, "enable-type-inference"),
            dry_run: super::args::flag(matches, "dry-run"),
            enable_memory_budget: super::args::flag(matches, "enable-memory-budget"),
            memory_budget_mb,
            enable_streaming: super::args::flag(matches, "enable-streaming"),
            streaming_chunk_rows,
            streaming_threshold_mb,
            enable_parallel: super::args::flag(matches, "enable-parallel"),
            parallel_threads,
            no_lazy: super::args::flag(matches, "no-lazy"),
            explicit_execution_timestamp,
            shell_execution_timestamp,
            requires_replayable_audit_receipt: has_audit_receipt_arg,
            warnings,
        };
        let allow_output_overwrite = super::args::flag(matches, "overwrite");
        seaglass_command_model::cli_plan::plan_execution_options(facts)
            .map(|plan| {
                let mut options = Self::from_plan(plan);
                options.allow_output_overwrite = allow_output_overwrite;
                options.max_output_rows = max_output_rows;
                options
            })
            .map_err(plan_error_to_cli)
    }

    fn from_plan(plan: ExecutionOptionsPlan) -> Self {
        Self {
            skip_unchanged: plan.skip_unchanged,
            verbose: plan.verbose,
            enable_cache: plan.enable_cache,
            cache_dir: plan.cache_dir,
            track_memory: plan.track_memory,
            enable_type_inference: plan.enable_type_inference,
            dry_run: plan.dry_run,
            enable_memory_budget: plan.enable_memory_budget,
            memory_budget_mb: plan.memory_budget_mb,
            max_output_rows: None,
            enable_streaming: plan.enable_streaming,
            streaming_chunk_rows: plan.streaming_chunk_rows,
            streaming_threshold_mb: plan.streaming_threshold_mb,
            enable_parallel: plan.enable_parallel,
            parallel_threads: plan.parallel_threads,
            no_lazy: plan.no_lazy,
            allow_output_overwrite: false,
            execution_timestamp: Some(plan.execution_timestamp),
            require_explicit_execution_timestamp: plan.require_explicit_execution_timestamp,
            warnings: plan.warnings,
        }
    }

    pub fn into_execution_options(self) -> CoreOptions {
        let streaming_config = self.streaming_config();
        let parallel_config = self.parallel_config();
        CoreOptions {
            skip_unchanged: self.skip_unchanged,
            verbose: self.verbose,
            enable_cache: self.enable_cache,
            cache_config: self.cache_config(),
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
        }
    }

    #[allow(dead_code)]
    pub fn log_warnings(&self) {
        for warning in &self.warnings {
            tracing::warn!("{}", warning);
        }
    }

    fn cache_config(&self) -> Option<seaglass_runtime::CacheConfig> {
        if !self.enable_cache {
            return None;
        }
        Some(seaglass_runtime::CacheConfig {
            cache_dir: self
                .cache_dir
                .clone()
                .unwrap_or_else(|| std::path::PathBuf::from(DEFAULT_CACHE_DIR)),
            max_size_mb: DEFAULT_CACHE_SIZE_MB,
            expiration_seconds: DEFAULT_CACHE_EXPIRATION_SECONDS,
            compress: true,
        })
    }

    fn streaming_config(&self) -> Option<seaglass_runtime::StreamingConfig> {
        let chunk_rows = self
            .streaming_chunk_rows
            .unwrap_or(DEFAULT_STREAMING_CHUNK_SIZE);
        let threshold_mb = self
            .streaming_threshold_mb
            .unwrap_or(DEFAULT_STREAMING_THRESHOLD_MB);
        let has_custom_chunk = chunk_rows != DEFAULT_STREAMING_CHUNK_SIZE;
        let has_custom_threshold = threshold_mb != DEFAULT_STREAMING_THRESHOLD_MB;
        if !(self.enable_streaming || has_custom_chunk || has_custom_threshold) {
            return None;
        }
        Some(seaglass_runtime::StreamingConfig {
            enabled: self.enable_streaming,
            chunk_size: chunk_rows as u32,
            auto_streaming_threshold_mb: threshold_mb as u64,
            show_progress: self.verbose,
            max_chunk_memory_mb: DEFAULT_STREAMING_CHUNK_MEMORY_MB,
        })
    }

    fn parallel_config(&self) -> Option<seaglass_runtime::ParallelConfig> {
        if !(self.enable_parallel || self.parallel_threads.is_some()) {
            return None;
        }
        Some(seaglass_runtime::ParallelConfig {
            enabled: self.enable_parallel || cfg!(not(target_arch = "wasm32")),
            max_threads: self.parallel_threads,
            min_nodes_for_parallel: DEFAULT_PARALLEL_MIN_NODES,
            work_stealing: true,
        })
    }
}

#[cfg(test)]
mod tests;
