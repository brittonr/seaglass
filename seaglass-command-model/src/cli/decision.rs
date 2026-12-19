//! Pure CLI command-plan contracts.
//!
//! This module accepts already-parsed shell facts and returns deterministic
//! execution option plans. Clap parsing, filesystem checks, runtime execution,
//! stdout/stderr, tracing, and process exits stay in `seaglass-cli`.

type Timestamp = chrono::DateTime<chrono::Utc>;

pub const DEFAULT_NEW_TEMPLATE_NAME: &str = "basic";
pub const DEFAULT_NEW_TEMPLATE_OUTPUT_PATH: &str = "pipeline.ncl";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTemplateFacts {
    pub requested_template: Option<String>,
    pub requested_output_path: Option<std::path::PathBuf>,
    pub available_templates: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTemplatePlan {
    pub template_name: String,
    pub output_path: std::path::PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionOptionFacts {
    pub skip_unchanged: bool,
    pub verbose: bool,
    pub enable_cache: bool,
    pub cache_dir: Option<std::path::PathBuf>,
    pub track_memory: bool,
    pub enable_type_inference: bool,
    pub dry_run: bool,
    pub enable_memory_budget: bool,
    pub memory_budget_mb: Option<usize>,
    pub enable_streaming: bool,
    pub streaming_chunk_rows: Option<usize>,
    pub streaming_threshold_mb: Option<usize>,
    pub enable_parallel: bool,
    pub parallel_threads: Option<u32>,
    pub no_lazy: bool,
    pub explicit_execution_timestamp: Option<Timestamp>,
    pub shell_execution_timestamp: Option<Timestamp>,
    pub requires_replayable_audit_receipt: bool,
    pub requires_data_preview: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionOptionsPlan {
    pub skip_unchanged: bool,
    pub verbose: bool,
    pub enable_cache: bool,
    pub cache_dir: Option<std::path::PathBuf>,
    pub track_memory: bool,
    pub enable_type_inference: bool,
    pub dry_run: bool,
    pub enable_memory_budget: bool,
    pub memory_budget_mb: Option<usize>,
    pub enable_streaming: bool,
    pub streaming_chunk_rows: Option<usize>,
    pub streaming_threshold_mb: Option<usize>,
    pub enable_parallel: bool,
    pub parallel_threads: Option<u32>,
    pub no_lazy: bool,
    pub execution_timestamp: Timestamp,
    pub require_explicit_execution_timestamp: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CommandPlanError {
    #[error(
        "--audit-receipt requires explicit --execution-timestamp for replayable audit receipts"
    )]
    AuditReceiptRequiresExplicitTimestamp,

    #[error("shell execution timestamp fact is required when no explicit execution timestamp is provided")]
    MissingShellExecutionTimestamp,

    #[error(
        "--audit-receipt requires a real execution; --dry-run writes no execution receipt"
    )]
    AuditReceiptUnavailableForDryRun,

    #[error(
        "--show-data-preview needs executed rows; --dry-run only plans. Drop --dry-run to print the output sample"
    )]
    DataPreviewUnavailableForDryRun,

    #[error("Unknown template '{requested}'. Available templates: {available}")]
    UnknownNewTemplate {
        requested: String,
        available: String,
    },
}

pub fn plan_new_template(facts: NewTemplateFacts) -> Result<NewTemplatePlan, CommandPlanError> {
    let template_name = facts
        .requested_template
        .map(|name| name.trim().to_string())
        .unwrap_or_else(|| DEFAULT_NEW_TEMPLATE_NAME.to_string());
    let output_path = facts
        .requested_output_path
        .unwrap_or_else(|| std::path::PathBuf::from(DEFAULT_NEW_TEMPLATE_OUTPUT_PATH));
    if facts
        .available_templates
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(&template_name))
    {
        debug_assert!(!template_name.is_empty());
        debug_assert!(facts
            .available_templates
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(&template_name)));
        return Ok(NewTemplatePlan {
            template_name,
            output_path,
        });
    }

    Err(CommandPlanError::UnknownNewTemplate {
        requested: template_name,
        available: facts.available_templates.join(", "),
    })
}

/// Warning for `--cache-dir` given without `--enable-cache`, which never builds a cache.
const CACHE_DIR_WITHOUT_CACHE_WARNING: &str = "--cache-dir has no effect without --enable-cache";

/// Warning for `--memory-budget-mb` given without `--enable-memory-budget`, which applies no budget.
const MEMORY_BUDGET_WITHOUT_BUDGET_WARNING: &str =
    "--memory-budget-mb has no effect without --enable-memory-budget";

/// Warning for `--parallel-threads` given without `--enable-parallel`, which runs sequentially.
const PARALLEL_THREADS_WITHOUT_PARALLEL_WARNING: &str =
    "--parallel-threads alone selects the parallel scheduler only when a group of three or more nodes runs \
     together; pass --enable-parallel to always select it";

/// Warning for `--streaming-chunk-size` given without `--enable-streaming`.
const STREAMING_CHUNK_WITHOUT_STREAMING_WARNING: &str =
    "--streaming-chunk-size sizes chunks only when a stream runs; without --enable-streaming a stream starts only \
     when the input reaches --streaming-threshold-mb (100 MB by default)";

/// Warning for `--streaming-threshold-mb` given without `--enable-streaming`.
const STREAMING_THRESHOLD_WITHOUT_STREAMING_WARNING: &str =
    "--streaming-threshold-mb starts an automatic stream at that input size; pass --enable-streaming to stream \
     regardless of size";

/// `--skip-unchanged` needs a session with an earlier run; a headless CLI run starts fresh.
const SKIP_UNCHANGED_WARNING: &str =
    "--skip-unchanged changes nothing in a fresh CLI run, which has no earlier session state to skip";

/// Functional core: warnings for tuning options whose enabling flag is absent.
fn unapplied_option_warnings(facts: &ExecutionOptionFacts) -> Vec<String> {
    let mut warnings = Vec::new();
    if facts.skip_unchanged {
        warnings.push(SKIP_UNCHANGED_WARNING.to_string());
    }
    if facts.cache_dir.is_some() && !facts.enable_cache {
        warnings.push(CACHE_DIR_WITHOUT_CACHE_WARNING.to_string());
    }
    if facts.memory_budget_mb.is_some() && !facts.enable_memory_budget {
        warnings.push(MEMORY_BUDGET_WITHOUT_BUDGET_WARNING.to_string());
    }
    if facts.parallel_threads.is_some() && !facts.enable_parallel {
        warnings.push(PARALLEL_THREADS_WITHOUT_PARALLEL_WARNING.to_string());
    }
    if facts.streaming_chunk_rows.is_some() && !facts.enable_streaming {
        warnings.push(STREAMING_CHUNK_WITHOUT_STREAMING_WARNING.to_string());
    }
    if facts.streaming_threshold_mb.is_some() && !facts.enable_streaming {
        warnings.push(STREAMING_THRESHOLD_WITHOUT_STREAMING_WARNING.to_string());
    }
    warnings
}

pub fn plan_execution_options(
    facts: ExecutionOptionFacts,
) -> Result<ExecutionOptionsPlan, CommandPlanError> {
    let has_explicit_execution_timestamp = facts.explicit_execution_timestamp.is_some();
    let has_any_execution_timestamp =
        has_explicit_execution_timestamp || facts.shell_execution_timestamp.is_some();
    if facts.requires_replayable_audit_receipt && facts.dry_run {
        return Err(CommandPlanError::AuditReceiptUnavailableForDryRun);
    }
    if facts.requires_data_preview && facts.dry_run {
        return Err(CommandPlanError::DataPreviewUnavailableForDryRun);
    }
    if facts.requires_replayable_audit_receipt && !has_explicit_execution_timestamp {
        return Err(CommandPlanError::AuditReceiptRequiresExplicitTimestamp);
    }

    let Some(execution_timestamp) = facts
        .explicit_execution_timestamp
        .or(facts.shell_execution_timestamp)
    else {
        return Err(CommandPlanError::MissingShellExecutionTimestamp);
    };

    debug_assert!(has_any_execution_timestamp);
    debug_assert!(!facts.requires_replayable_audit_receipt || has_explicit_execution_timestamp);
    let unapplied_warnings = unapplied_option_warnings(&facts);
    Ok(ExecutionOptionsPlan {
        skip_unchanged: facts.skip_unchanged,
        verbose: facts.verbose,
        enable_cache: facts.enable_cache,
        cache_dir: facts.cache_dir,
        track_memory: facts.track_memory,
        enable_type_inference: facts.enable_type_inference,
        dry_run: facts.dry_run,
        enable_memory_budget: facts.enable_memory_budget,
        memory_budget_mb: facts.memory_budget_mb,
        enable_streaming: facts.enable_streaming,
        streaming_chunk_rows: facts.streaming_chunk_rows,
        streaming_threshold_mb: facts.streaming_threshold_mb,
        enable_parallel: facts.enable_parallel,
        parallel_threads: facts.parallel_threads,
        no_lazy: facts.no_lazy,
        execution_timestamp,
        require_explicit_execution_timestamp: has_explicit_execution_timestamp,
        warnings: unapplied_warnings,
    })
}

#[cfg(test)]
#[path = "decision/tests.rs"]
mod tests;
