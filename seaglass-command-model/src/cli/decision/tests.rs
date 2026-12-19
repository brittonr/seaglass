use super::*;

const VALID_EXPLICIT_TIMESTAMP: &str = "2026-05-05T00:00:00Z";
const VALID_SHELL_TIMESTAMP: &str = "2026-05-06T00:00:00Z";
const COMPOSED_TEMPLATE_NAME: &str = "composed";
const UPPERCASE_BASIC_TEMPLATE_NAME: &str = "BASIC";
const UNKNOWN_TEMPLATE_NAME: &str = "unknown";
const REQUESTED_OUTPUT_PATH: &str = "custom.ncl";

fn timestamp(raw: &str) -> Timestamp {
    chrono::DateTime::parse_from_rfc3339(raw)
        .expect("test timestamp is valid RFC3339")
        .with_timezone(&chrono::Utc)
}

fn new_template_facts() -> NewTemplateFacts {
    NewTemplateFacts {
        requested_template: None,
        requested_output_path: None,
        available_templates: vec![
            DEFAULT_NEW_TEMPLATE_NAME.to_string(),
            COMPOSED_TEMPLATE_NAME.to_string(),
        ],
    }
}

fn minimal_facts() -> ExecutionOptionFacts {
    ExecutionOptionFacts {
        skip_unchanged: false,
        verbose: false,
        enable_cache: false,
        cache_dir: None,
        track_memory: false,
        enable_type_inference: false,
        dry_run: false,
        enable_memory_budget: false,
        memory_budget_mb: None,
        enable_streaming: false,
        streaming_chunk_rows: None,
        streaming_threshold_mb: None,
        enable_parallel: false,
        parallel_threads: None,
        no_lazy: false,
        explicit_execution_timestamp: None,
        shell_execution_timestamp: Some(timestamp(VALID_SHELL_TIMESTAMP)),
        requires_replayable_audit_receipt: false,
        requires_data_preview: false,
    }
}

#[test]
fn plans_default_new_template_command() {
    let plan = plan_new_template(new_template_facts()).expect("default template facts are valid");

    assert_eq!(plan.template_name, DEFAULT_NEW_TEMPLATE_NAME);
    assert_eq!(
        plan.output_path,
        std::path::PathBuf::from(DEFAULT_NEW_TEMPLATE_OUTPUT_PATH)
    );
}

#[test]
fn plans_requested_new_template_command() {
    let mut facts = new_template_facts();
    facts.requested_template = Some(COMPOSED_TEMPLATE_NAME.to_string());
    facts.requested_output_path = Some(std::path::PathBuf::from(REQUESTED_OUTPUT_PATH));

    let plan = plan_new_template(facts).expect("requested template facts are valid");

    assert_eq!(plan.template_name, COMPOSED_TEMPLATE_NAME);
    assert_eq!(
        plan.output_path,
        std::path::PathBuf::from(REQUESTED_OUTPUT_PATH)
    );
}

#[test]
fn plans_template_names_case_insensitively_for_cli_compatibility() {
    let mut facts = new_template_facts();
    facts.requested_template = Some(UPPERCASE_BASIC_TEMPLATE_NAME.to_string());

    let plan = plan_new_template(facts).expect("uppercase template name remains compatible");

    assert_eq!(plan.template_name, UPPERCASE_BASIC_TEMPLATE_NAME);
}

#[test]
fn rejects_unknown_new_template_command() {
    let mut facts = new_template_facts();
    facts.requested_template = Some(UNKNOWN_TEMPLATE_NAME.to_string());

    let error = plan_new_template(facts).expect_err("unknown templates are rejected");

    assert_eq!(
        error,
        CommandPlanError::UnknownNewTemplate {
            requested: UNKNOWN_TEMPLATE_NAME.to_string(),
            available: format!("{DEFAULT_NEW_TEMPLATE_NAME}, {COMPOSED_TEMPLATE_NAME}"),
        }
    );
}

#[test]
fn plans_default_execution_options_from_shell_timestamp() {
    let plan = plan_execution_options(minimal_facts()).expect("facts are valid");

    assert!(!plan.skip_unchanged);
    assert!(!plan.verbose);
    assert!(!plan.enable_cache);
    assert!(!plan.no_lazy);
    assert_eq!(plan.execution_timestamp, timestamp(VALID_SHELL_TIMESTAMP));
    assert!(!plan.require_explicit_execution_timestamp);
}

#[test]
fn plans_explicit_timestamp_as_replay_required() {
    let mut facts = minimal_facts();
    facts.explicit_execution_timestamp = Some(timestamp(VALID_EXPLICIT_TIMESTAMP));
    facts.requires_replayable_audit_receipt = true;
    facts.enable_cache = true;
    facts.cache_dir = Some(std::path::PathBuf::from("cache"));
    facts.memory_budget_mb = Some(512);
    facts.streaming_chunk_rows = Some(4096);
    facts.parallel_threads = Some(4);

    let plan = plan_execution_options(facts).expect("explicit audit timestamp is valid");

    assert!(plan.enable_cache);
    assert_eq!(plan.cache_dir, Some(std::path::PathBuf::from("cache")));
    assert_eq!(plan.memory_budget_mb, Some(512));
    assert_eq!(plan.streaming_chunk_rows, Some(4096));
    assert_eq!(plan.parallel_threads, Some(4));
    assert_eq!(
        plan.execution_timestamp,
        timestamp(VALID_EXPLICIT_TIMESTAMP)
    );
    assert!(plan.require_explicit_execution_timestamp);
}

#[test]
fn warns_when_tuning_options_lack_their_enabling_flag() {
    let mut facts = minimal_facts();
    facts.cache_dir = Some(std::path::PathBuf::from("cache"));
    facts.memory_budget_mb = Some(64);
    facts.parallel_threads = Some(4);
    facts.streaming_chunk_rows = Some(4096);
    facts.streaming_threshold_mb = Some(8);

    let plan = plan_execution_options(facts).expect("facts are valid");

    assert_eq!(
        plan.warnings,
        vec![
            CACHE_DIR_WITHOUT_CACHE_WARNING.to_string(),
            MEMORY_BUDGET_WITHOUT_BUDGET_WARNING.to_string(),
            PARALLEL_THREADS_WITHOUT_PARALLEL_WARNING.to_string(),
            STREAMING_CHUNK_WITHOUT_STREAMING_WARNING.to_string(),
            STREAMING_THRESHOLD_WITHOUT_STREAMING_WARNING.to_string(),
        ],
        "each tuning option whose enabling flag is absent adds one warning"
    );
}

#[test]
fn stays_quiet_when_tuning_options_have_their_enabling_flag() {
    let mut facts = minimal_facts();
    facts.enable_cache = true;
    facts.cache_dir = Some(std::path::PathBuf::from("cache"));
    facts.enable_memory_budget = true;
    facts.memory_budget_mb = Some(64);
    facts.enable_parallel = true;
    facts.parallel_threads = Some(4);
    facts.enable_streaming = true;
    facts.streaming_chunk_rows = Some(4096);
    facts.streaming_threshold_mb = Some(8);

    let plan = plan_execution_options(facts).expect("facts are valid");

    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
}

#[test]
fn rejects_data_preview_for_dry_runs() {
    let mut facts = minimal_facts();
    facts.requires_data_preview = true;
    facts.dry_run = true;

    let error = plan_execution_options(facts).expect_err("a dry run has no executed rows");

    assert_eq!(error, CommandPlanError::DataPreviewUnavailableForDryRun);
}

#[test]
fn accepts_data_preview_for_real_runs() {
    let mut facts = minimal_facts();
    facts.requires_data_preview = true;

    let plan = plan_execution_options(facts).expect("real runs may request a preview");
    assert!(!plan.dry_run);
}

#[test]
fn rejects_audit_receipt_for_dry_runs() {
    let mut facts = minimal_facts();
    facts.requires_replayable_audit_receipt = true;
    facts.explicit_execution_timestamp = Some(timestamp(VALID_EXPLICIT_TIMESTAMP));
    facts.dry_run = true;

    let error = plan_execution_options(facts).expect_err("dry runs write no execution receipt");

    assert_eq!(
        error,
        CommandPlanError::AuditReceiptUnavailableForDryRun
    );
}

#[test]
fn rejects_audit_receipt_without_explicit_timestamp() {
    let mut facts = minimal_facts();
    facts.requires_replayable_audit_receipt = true;

    let error = plan_execution_options(facts).expect_err("audit needs explicit timestamp");

    assert_eq!(
        error,
        CommandPlanError::AuditReceiptRequiresExplicitTimestamp
    );
}

#[test]
fn rejects_missing_timestamp_facts_without_shell_effects() {
    let mut facts = minimal_facts();
    facts.shell_execution_timestamp = None;

    let error = plan_execution_options(facts).expect_err("timestamp fact is required");

    assert_eq!(error, CommandPlanError::MissingShellExecutionTimestamp);
}
