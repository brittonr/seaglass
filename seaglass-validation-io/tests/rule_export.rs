#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, LocalResult, TimeZone, Utc};
use seaglass_validation_core::advanced::{
    AdvancedValidationRule, ExecutionContext, RuleCategory, Severity,
};
use seaglass_validation_io::rule_export::{
    ExportFormat, ExportMetadata, ExportOptions, ExportService, FormatConverter, ImportOptions,
    ImportResult, ImportService, MarkdownConverter, MergeStrategy, ValidationRuleExport,
};
use std::collections::BTreeMap;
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

fn yaml_export_options() -> ExportOptions {
    ExportOptions {
        format: ExportFormat::Yaml,
        include_metadata: true,
        include_dependencies: true,
        include_collections: true,
        pretty_print: true,
        compress: false,
        description: Some("yaml roundtrip".to_string()),
        tags: vec!["yaml".to_string()],
        author: Some("tester".to_string()),
        source: Some("validation-rule-export-test".to_string()),
    }
}

fn import_options_without_backup() -> ImportOptions {
    ImportOptions {
        merge_strategy: MergeStrategy::Merge,
        validate_compatibility: true,
        skip_invalid: false,
        preserve_ids: true,
        update_existing: true,
        create_backup: false,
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
    debug_assert!(!id.is_empty(), "rule id must not be empty");
    debug_assert!(
        id.chars().all(|character| !character.is_whitespace()),
        "rule id must not contain whitespace"
    );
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

fn markdown_export_options() -> ExportOptions {
    ExportOptions {
        format: ExportFormat::Markdown,
        include_metadata: true,
        include_dependencies: true,
        include_collections: true,
        pretty_print: true,
        compress: false,
        description: Some("metadata <script>alert(1)</script>".to_string()),
        tags: vec!["meta [link](javascript:alert(1))".to_string()],
        author: None,
        source: None,
    }
}

#[test]
fn markdown_rule_export_escapes_user_controlled_fields() {
    let mut rule = make_rule("rule`id");
    rule.name = "# injected [link](javascript:alert(1))".to_string();
    rule.description = "<script>alert(1)</script>\n- list".to_string();
    rule.author = Some("author **bold**".to_string());
    rule.tags = vec!["tag | table".to_string()];
    rule.applies_to_nodes = vec!["node [ref](x)".to_string()];
    rule.applies_to_columns = vec!["column `code`".to_string()];

    let service = ExportService::new();
    let markdown = ok_or_fallback(
        service.export_rules_at(&[rule], &markdown_export_options(), fixed_timestamp()),
        String::new(),
    );

    assert!(!markdown.contains("<script>"));
    assert!(!markdown.contains("[link](javascript:alert(1))"));
    assert!(!markdown.contains("\n- list"));
    assert!(markdown.contains("\\# injected \\[link\\]\\(javascript:alert\\(1\\)\\)"));
    assert!(markdown.contains("&lt;script&gt;alert\\(1\\)&lt;/script&gt;<br>\\- list"));
    assert!(markdown.contains("author \\*\\*bold\\*\\*"));
    assert!(markdown.contains("tag \\| table"));
    assert!(markdown.contains("node \\[ref\\]\\(x\\)"));
    assert!(markdown.contains("column \\`code\\`"));
}

#[test]
fn markdown_converter_escapes_export_metadata_fields() {
    let metadata = ExportMetadata {
        version: "1.0.0".to_string(),
        created_at: fixed_timestamp(),
        seaglass_version: "test".to_string(),
        description: Some("metadata <script>alert(1)</script>".to_string()),
        tags: vec!["meta [link](javascript:alert(1))".to_string()],
        source: None,
        author: None,
        rule_count: 0,
        rule_types: BTreeMap::new(),
        checksum: None,
    };
    let rules_fixture = ValidationRuleExport {
        metadata,
        rules: Vec::new(),
        collections: BTreeMap::new(),
        dependencies: BTreeMap::new(),
    };

    let converter = MarkdownConverter::new();
    let markdown = ok_or_fallback(converter.to_string(&rules_fixture, true), String::new());

    assert!(!markdown.contains("<script>"));
    assert!(!markdown.contains("[link](javascript:alert(1))"));
    assert!(markdown.contains("metadata &lt;script&gt;alert\\(1\\)&lt;/script&gt;"));
    assert!(markdown.contains("meta \\[link\\]\\(javascript:alert\\(1\\)\\)"));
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

#[test]
fn yaml_rule_export_import_roundtrip_preserves_rule_and_metadata() {
    let writer_service = ExportService::new();
    let reader_service = ImportService::new();
    let mut rule = make_rule("yaml-rule");
    rule.applies_to_columns = vec!["customer_id".to_string(), "email".to_string()];
    rule.tags = vec!["yaml".to_string(), "roundtrip".to_string()];

    let yaml = ok_or_fallback(
        writer_service.export_rules_at(&[rule.clone()], &yaml_export_options(), fixed_timestamp()),
        String::new(),
    );

    assert!(yaml.contains("version: 1.0.0"));
    assert!(yaml.contains("description: yaml roundtrip"));
    assert!(yaml.contains("id: yaml-rule"));

    let (result, imported_rules) = ok_or_fallback(
        reader_service.import_rules_with_applied_output_at(
            &yaml,
            ExportFormat::Yaml,
            &import_options_without_backup(),
            &[],
            fixed_timestamp(),
        ),
        (import_result_fallback(), Vec::new()),
    );

    assert!(result.success);
    assert_eq!(result.imported_count, 1);
    assert_eq!(imported_rules.len(), 1);
    assert_eq!(imported_rules[0].id, rule.id);
    assert_eq!(imported_rules[0].name, rule.name);
    assert_eq!(
        imported_rules[0].applies_to_columns,
        rule.applies_to_columns
    );
    assert_eq!(imported_rules[0].tags, rule.tags);
}

#[test]
fn malformed_yaml_rule_import_fails_closed() {
    let reader_service = ImportService::new();
    let import_result = reader_service.import_rules_at(
        "metadata: [unterminated",
        ExportFormat::Yaml,
        &import_options_without_backup(),
        &[],
        fixed_timestamp(),
    );

    assert!(import_result.is_err());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn import_rules_at_uses_explicit_backup_timestamp() {
    let writer_service = ExportService::new();
    let reader_service = ImportService::new();
    let write_options = json_export_options();
    let read_options = import_options_with_backup();
    let rules_written_at = ok_or_fallback(
        Utc.with_ymd_and_hms(2024, 6, 7, 8, 9, 10)
            .single()
            .ok_or("invalid rules_written_at timestamp"),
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
        writer_service.export_rules_at(&[make_rule("imported")], &write_options, rules_written_at),
        String::new(),
    );
    let existing_rules = vec![make_rule("existing")];

    let result = ok_or_fallback(
        reader_service.import_rules_at(
            &data,
            ExportFormat::Json,
            &read_options,
            &existing_rules,
            backup_at,
        ),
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
