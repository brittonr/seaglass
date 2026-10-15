#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, LocalResult, TimeZone, Utc};
use seaglass_validation::advanced::{
    AdvancedValidationRule, ExecutionContext, RuleCategory, Severity,
};
use seaglass_validation::rule_export::{
    ExportFormat, ExportOptions, ExportService, ImportOptions, ImportResult, ImportService,
    MergeStrategy,
};
use std::fmt::Debug;

fn fixed_timestamp() -> DateTime<Utc> {
    let timestamp = Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5);
    let is_single_timestamp = matches!(timestamp, LocalResult::Single(_));
    assert!(is_single_timestamp);
    if let LocalResult::Single(value) = timestamp {
        value
    } else {
        DateTime::UNIX_EPOCH
    }
}

fn ok_or_fallback<T, E: Debug>(result: Result<T, E>, fallback: T) -> T {
    assert!(result.is_ok());
    if let Ok(value) = result {
        value
    } else {
        fallback
    }
}

fn json_export_options() -> ExportOptions {
    ExportOptions {
        format: ExportFormat::Json,
        include_metadata: true,
        include_dependencies: true,
        include_collections: true,
        pretty_print: true,
        compress: false,
        description: None,
        tags: Vec::new(),
        author: None,
        source: None,
    }
}

fn import_options_with_backup() -> ImportOptions {
    ImportOptions {
        merge_strategy: MergeStrategy::Merge,
        validate_compatibility: true,
        skip_invalid: false,
        preserve_ids: true,
        update_existing: true,
        create_backup: true,
    }
}

fn import_result_fallback() -> ImportResult {
    ImportResult {
        success: false,
        imported_count: 0,
        updated_count: 0,
        skipped_count: 0,
        failed_count: 0,
        errors: Vec::new(),
        warnings: Vec::new(),
        backup_path: None,
    }
}

fn make_rule(id: &str) -> AdvancedValidationRule {
    debug_assert!(!id.is_empty());
    debug_assert_eq!(id.trim(), id);

    let now = fixed_timestamp();
    AdvancedValidationRule {
        id: id.to_string(),
        name: format!("Rule {id}"),
        description: format!("Description {id}"),
        rule_type: RuleCategory::Custom,
        severity: Severity::Warning,
        enabled: true,
        created_at: now,
        updated_at: now,
        author: Some("tester".to_string()),
        tags: vec!["export".to_string()],
        custom_expression: None,
        data_quality_rule: None,
        cross_pipeline_rule: None,
        applies_to_nodes: vec![],
        applies_to_columns: vec![],
        execution_context: ExecutionContext::PostNode,
    }
}

#[test]
fn export_format_from_json_extension() {
    let fmt = ok_or_fallback(ExportFormat::from_extension("json"), ExportFormat::Json);
    assert_eq!(fmt.to_extension(), "json");
}

#[test]
fn export_format_from_yaml_extension() {
    let fmt = ok_or_fallback(ExportFormat::from_extension("yaml"), ExportFormat::Yaml);
    assert_eq!(fmt.to_extension(), "yaml");
}

#[test]
fn export_format_from_md_extension() {
    let fmt = ok_or_fallback(ExportFormat::from_extension("md"), ExportFormat::Markdown);
    assert_eq!(fmt.to_extension(), "md");
}

#[test]
fn export_format_unknown_extension_fails() {
    assert!(ExportFormat::from_extension("xyz").is_err());
}

#[test]
fn export_format_content_types() {
    let json = ok_or_fallback(ExportFormat::from_extension("json"), ExportFormat::Json);
    assert!(json.content_type().contains("json"));

    let yaml = ok_or_fallback(ExportFormat::from_extension("yaml"), ExportFormat::Yaml);
    assert!(!yaml.content_type().is_empty());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn import_rules_at_uses_explicit_backup_timestamp() {
    let writer = ExportService::new();
    let reader = ImportService::new();
    let opts = json_export_options();
    let load = import_options_with_backup();
    let ts = ok_or_fallback(
        Utc.with_ymd_and_hms(2024, 6, 7, 8, 9, 10)
            .single()
            .ok_or("invalid exported_at timestamp"),
        DateTime::UNIX_EPOCH,
    );
    let backup_at = ok_or_fallback(
        Utc.with_ymd_and_hms(2024, 12, 11, 10, 9, 8)
            .single()
            .ok_or("invalid backup_at timestamp"),
        DateTime::UNIX_EPOCH,
    );
    let expected_prefix = std::env::temp_dir().join("validation_rules_backup_20241211_100908");

    let data = ok_or_fallback(
        writer.export_rules_at(&[make_rule("imported")], &opts, ts),
        String::new(),
    );
    let existing_rules = vec![make_rule("existing")];

    let result = ok_or_fallback(
        reader.import_rules_at(&data, ExportFormat::Json, &load, &existing_rules, backup_at),
        import_result_fallback(),
    );

    let backup_path = std::path::PathBuf::from(result.backup_path.clone().unwrap_or_default());
    let backup_path_text = backup_path.to_string_lossy();
    assert!(backup_path_text.starts_with(expected_prefix.to_string_lossy().as_ref()));
    assert!(backup_path_text.ends_with(".json"));
    assert!(backup_path.exists());

    let backup_content = ok_or_fallback(std::fs::read_to_string(&backup_path), String::new());
    assert!(backup_content.contains("\"id\": \"existing\""));
    assert!(backup_content.contains("\"name\": \"Rule existing\""));

    let remove_result = std::fs::remove_file(&backup_path);
    assert!(remove_result.is_ok());
}
