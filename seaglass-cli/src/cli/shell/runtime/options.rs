type Outcome<T> = crate::cli::errors::Result<T>;
type Timestamp = chrono::DateTime<chrono::Utc>;
type CliPlanError = seaglass_command_model::cli_plan::CommandPlanError;
type ExecutionOptionFacts = seaglass_command_model::cli_plan::ExecutionOptionFacts;
type ExecutionOptionsPlan = seaglass_command_model::cli_plan::ExecutionOptionsPlan;

const DEFAULT_CACHE_DIR: &str = ".seaglass_cache";
const DEFAULT_CACHE_SIZE_MB: u64 = 1000;
const DEFAULT_CACHE_EXPIRATION_SECONDS: u64 = 86_400;
const DEFAULT_STREAMING_CHUNK_SIZE: usize = 10_000;
const DEFAULT_STREAMING_THRESHOLD_MB: usize = 100;
const DEFAULT_STREAMING_CHUNK_MEMORY_MB: u64 = 50;
const DEFAULT_PARALLEL_MIN_NODES: u32 = 3;
const BYTES_PER_MIB: usize = 1_048_576;

#[allow(unknown_lints)]
#[allow(
    ambient_clock,
    reason = "CLI shell captures semantic execution timestamp before calling deterministic runtime core"
)]
fn execution_timestamp_boundary() -> Timestamp {
    chrono::Utc::now()
}

/// Imperative shell: capture current Unix epoch seconds via the single shell clock boundary.
pub(crate) fn current_epoch_secs_boundary() -> u64 {
    u64::try_from(execution_timestamp_boundary().timestamp()).unwrap_or(0)
}

fn invalid_argument(message: String) -> crate::cli::errors::Error {
    crate::cli::errors::Error::InvalidArguments { message }
}

/// An unparsable `--execution-timestamp` is refused rather than replaced by the clock: the
/// option exists to fix the time a replay sees, so a typo must not silently change it.
fn parse_execution_timestamp(
    matches: &clap::ArgMatches,
    has_audit_receipt_arg: bool,
) -> Outcome<Option<Timestamp>> {
    crate::cli::shell::args::parse_execution_timestamp_if_present(matches).map_err(|message| {
        invalid_argument(if has_audit_receipt_arg {
            format!("{message}. Audit receipts require a valid explicit --execution-timestamp.")
        } else {
            message
        })
    })
}

fn plan_error_to_cli(error: CliPlanError) -> crate::cli::errors::Error {
    crate::cli::errors::Error::InvalidArguments {
        message: error.to_string(),
    }
}

struct ParsedLimits {
    streaming_chunk_rows: Option<usize>,
    streaming_threshold_mb: Option<usize>,
    memory_budget_mb: Option<usize>,
    max_output_rows: Option<usize>,
    parallel_threads: Option<u32>,
}

fn parse_limits(matches: &clap::ArgMatches) -> Outcome<ParsedLimits> {
    debug_assert!(BYTES_PER_MIB > 0);
    debug_assert!(DEFAULT_STREAMING_CHUNK_SIZE > 0);
    // A value that does not parse is a usage error, not a warning: these options are
    // limits and budgets, and ignoring one would run the pipeline without it.
    let streaming_chunk_rows =
        crate::cli::shell::args::parse_optional_usize(matches, "streaming-chunk-size")
            .map_err(invalid_argument)?;
    if let Some(rows) = streaming_chunk_rows.filter(|rows| u32::try_from(*rows).is_err()) {
        return Err(invalid_argument(format!(
            "Invalid --streaming-chunk-size value '{rows}': at most {} rows",
            u32::MAX
        )));
    }
    let streaming_threshold_mb =
        crate::cli::shell::args::parse_optional_usize(matches, "streaming-threshold-mb")
            .map_err(invalid_argument)?;
    let memory_budget_mb =
        crate::cli::shell::args::parse_optional_usize(matches, "memory-budget-mb")
            .map_err(invalid_argument)?;
    // The executor converts MB to bytes and refused an unrepresentable value as a
    // configuration error (exit 4); it is an invalid argument, so refuse it here.
    if let Some(budget_mb) = memory_budget_mb {
        if budget_mb.checked_mul(BYTES_PER_MIB).is_none() {
            return Err(invalid_argument(format!(
                "Invalid --memory-budget-mb value '{budget_mb}': {budget_mb}MB cannot be represented as bytes"
            )));
        }
    }
    let max_output_rows = crate::cli::shell::args::parse_optional_usize(matches, "max-output-rows")
        .map_err(invalid_argument)?;
    if max_output_rows == Some(0) {
        return Err(invalid_argument(
            "Invalid --max-output-rows value '0': must be greater than zero".to_string(),
        ));
    }
    let parallel_threads = crate::cli::shell::args::parse_optional_u32(matches, "parallel-threads")
        .map_err(invalid_argument)?;
    Ok(ParsedLimits {
        streaming_chunk_rows,
        streaming_threshold_mb,
        memory_budget_mb,
        max_output_rows,
        parallel_threads,
    })
}

pub(super) fn options_from_matches(matches: &clap::ArgMatches) -> Outcome<super::ExecutionOptions> {
    debug_assert!(DEFAULT_CACHE_SIZE_MB > 0);
    debug_assert!(DEFAULT_PARALLEL_MIN_NODES > 0);
    let limits = parse_limits(matches)?;
    let has_audit_receipt_arg = matches.contains_id("audit-receipt")
        && matches
            .try_get_one::<String>("audit-receipt")
            .ok()
            .flatten()
            .is_some();
    let explicit_execution_timestamp = parse_execution_timestamp(matches, has_audit_receipt_arg)?;
    let shell_execution_timestamp = if explicit_execution_timestamp.is_some() {
        None
    } else {
        Some(execution_timestamp_boundary())
    };
    let facts = ExecutionOptionFacts {
        skip_unchanged: crate::cli::shell::args::flag(matches, "skip-unchanged"),
        verbose: crate::cli::shell::args::flag(matches, "verbose"),
        enable_cache: crate::cli::shell::args::flag(matches, "enable-cache"),
        cache_dir: crate::cli::shell::args::optional_path(matches, "cache-dir"),
        track_memory: crate::cli::shell::args::flag(matches, "track-memory"),
        enable_type_inference: crate::cli::shell::args::flag(matches, "enable-type-inference"),
        dry_run: crate::cli::shell::args::flag(matches, "dry-run"),
        enable_memory_budget: crate::cli::shell::args::flag(matches, "enable-memory-budget"),
        memory_budget_mb: limits.memory_budget_mb,
        enable_streaming: crate::cli::shell::args::flag(matches, "enable-streaming"),
        streaming_chunk_rows: limits.streaming_chunk_rows,
        streaming_threshold_mb: limits.streaming_threshold_mb,
        enable_parallel: crate::cli::shell::args::flag(matches, "enable-parallel"),
        parallel_threads: limits.parallel_threads,
        no_lazy: crate::cli::shell::args::flag(matches, "no-lazy"),
        explicit_execution_timestamp,
        shell_execution_timestamp,
        requires_replayable_audit_receipt: has_audit_receipt_arg,
        requires_data_preview: crate::cli::shell::args::flag(matches, "show-data-preview"),
    };
    // A dry run writes nothing, so an existing destination must not block
    // planning; the overwrite authority only decides whether the sink may
    // replace an existing file during execution.
    let allow_output_overwrite = crate::cli::shell::args::flag(matches, "overwrite")
        || crate::cli::shell::args::flag(matches, "dry-run");
    seaglass_command_model::cli_plan::plan_execution_options(facts)
        .map(|plan| {
            let mut options = from_plan(plan);
            options.allow_output_overwrite = allow_output_overwrite;
            options.max_output_rows = limits.max_output_rows;
            options
        })
        .map_err(plan_error_to_cli)
}

fn from_plan(plan: ExecutionOptionsPlan) -> super::ExecutionOptions {
    super::ExecutionOptions {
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

pub(super) fn cache_config(
    options: &super::ExecutionOptions,
) -> Option<seaglass_runtime::CacheConfig> {
    if !options.enable_cache {
        return None;
    }
    Some(seaglass_runtime::CacheConfig {
        cache_dir: options
            .cache_dir
            .clone()
            .unwrap_or_else(|| std::path::PathBuf::from(DEFAULT_CACHE_DIR)),
        max_size_mb: DEFAULT_CACHE_SIZE_MB,
        expiration_seconds: DEFAULT_CACHE_EXPIRATION_SECONDS,
        compress: true,
    })
}

pub(super) fn streaming_config(
    options: &super::ExecutionOptions,
) -> Option<seaglass_runtime::StreamingConfig> {
    debug_assert!(DEFAULT_STREAMING_CHUNK_SIZE > 0);
    debug_assert!(DEFAULT_STREAMING_THRESHOLD_MB > 0);
    let chunk_rows = options
        .streaming_chunk_rows
        .unwrap_or(DEFAULT_STREAMING_CHUNK_SIZE);
    let threshold_mb = options
        .streaming_threshold_mb
        .unwrap_or(DEFAULT_STREAMING_THRESHOLD_MB);
    let has_custom_chunk = chunk_rows != DEFAULT_STREAMING_CHUNK_SIZE;
    let has_custom_threshold = threshold_mb != DEFAULT_STREAMING_THRESHOLD_MB;
    if !(options.enable_streaming || has_custom_chunk || has_custom_threshold) {
        return None;
    }
    let Ok(chunk_size) = u32::try_from(chunk_rows) else {
        return None;
    };
    let Ok(auto_streaming_threshold_mb) = u64::try_from(threshold_mb) else {
        return None;
    };
    Some(seaglass_runtime::StreamingConfig {
        enabled: options.enable_streaming,
        chunk_size,
        auto_streaming_threshold_mb,
        show_progress: options.verbose,
        max_chunk_memory_mb: DEFAULT_STREAMING_CHUNK_MEMORY_MB,
    })
}

pub(super) fn parallel_config(
    options: &super::ExecutionOptions,
) -> Option<seaglass_runtime::ParallelConfig> {
    if !(options.enable_parallel || options.parallel_threads.is_some()) {
        return None;
    }
    Some(seaglass_runtime::ParallelConfig {
        enabled: options.enable_parallel || cfg!(not(target_arch = "wasm32")),
        max_threads: options.parallel_threads,
        min_nodes_for_parallel: DEFAULT_PARALLEL_MIN_NODES,
        work_stealing: true,
    })
}
