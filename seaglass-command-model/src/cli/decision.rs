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
    pub warnings: Vec<String>,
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

    #[error("Unknown template '{requested}'. Available templates: {available}")]
    UnknownNewTemplate {
        requested: String,
        available: String,
    },
}

pub fn plan_new_template(facts: NewTemplateFacts) -> Result<NewTemplatePlan, CommandPlanError> {
    let template_name = facts
        .requested_template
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

pub fn plan_execution_options(
    facts: ExecutionOptionFacts,
) -> Result<ExecutionOptionsPlan, CommandPlanError> {
    let has_explicit_execution_timestamp = facts.explicit_execution_timestamp.is_some();
    let has_any_execution_timestamp =
        has_explicit_execution_timestamp || facts.shell_execution_timestamp.is_some();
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
        warnings: facts.warnings,
    })
}

#[cfg(test)]
#[path = "decision/tests.rs"]
mod tests;
