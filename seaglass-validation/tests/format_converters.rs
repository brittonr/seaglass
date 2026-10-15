#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::DateTime;
use seaglass_validation::advanced::{
    AdvancedValidationRule, ExecutionContext, RuleCategory, Severity,
};
use seaglass_validation::rule_export::format_converters::json_converter::JsonConverter;
use seaglass_validation::rule_export::format_converters::markdown_converter::MarkdownConverter;
use seaglass_validation::rule_export::format_converters::yaml_converter::YamlConverter;
use seaglass_validation::rule_export::format_converters::FormatConverterFactory;
use seaglass_validation::rule_export::{
    ExportFormat, ExportMetadata, ValidationRuleExport, ValidationRuleExportError,
};
use std::collections::BTreeMap;

const EXPORT_VERSION: &str = "1.0.0";
const SEAGLASS_VERSION: &str = "test";
const ROUNDTRIP_RULE_ID: &str = "roundtrip-rule";
const MALFORMED_JSON: &str = "{";
const MALFORMED_YAML: &str = "metadata: [unterminated";
const MALFORMED_NICKEL: &str = "import \"/tmp/secret.ncl\"";
const MARKDOWN_DOCUMENTATION_INPUT: &str = "# Validation Rules Documentation";

// --- Factory ---

#[test]
fn factory_creates_json() {
    let _ = FormatConverterFactory::create_converter(ExportFormat::Json);
}

#[test]
fn factory_creates_yaml() {
    let _ = FormatConverterFactory::create_converter(ExportFormat::Yaml);
}

#[test]
fn factory_creates_markdown() {
    let _ = FormatConverterFactory::create_converter(ExportFormat::Markdown);
}

#[test]
fn factory_creates_nickel() {
    let _ = FormatConverterFactory::create_converter(ExportFormat::Nickel);
}

// --- Converter construction ---

#[test]
fn json_converter_new() {
    let _ = JsonConverter::new();
}

#[test]
fn yaml_converter_new() {
    let _ = YamlConverter::new();
}

#[test]
fn markdown_converter_new() {
    let _ = MarkdownConverter::new();
}

#[test]
fn json_facade_converter_roundtrips_through_canonical_behavior() {
    assert_roundtrip(ExportFormat::Json);
}

#[test]
fn yaml_facade_converter_roundtrips_through_canonical_behavior() {
    assert_roundtrip(ExportFormat::Yaml);
}

#[test]
fn nickel_facade_converter_roundtrips_through_canonical_behavior() {
    assert_roundtrip(ExportFormat::Nickel);
}

#[test]
fn markdown_facade_converter_uses_canonical_escaping_and_rejects_import() {
    let mut export = export_fixture();
    export.rules[0].name = "# injected [link](javascript:alert(1))".to_string();
    export.rules[0].description = "<script>alert(1)</script>".to_string();
    export.metadata.description = Some("metadata <script>alert(1)</script>".to_string());
    export.metadata.tags = vec!["meta [link](javascript:alert(1))".to_string()];

    let converter = FormatConverterFactory::create_converter(ExportFormat::Markdown);
    let markdown = converter
        .to_string(&export, true)
        .expect("Markdown export should succeed");
    assert!(!markdown.contains("<script>"));
    assert!(!markdown.contains("[link](javascript:alert(1))"));
    assert!(markdown.contains("\\# injected \\[link\\]\\(javascript:alert\\(1\\)\\)"));

    let error = converter
        .parse_string(MARKDOWN_DOCUMENTATION_INPUT)
        .expect_err("Markdown import remains unsupported");
    assert!(matches!(
        error,
        ValidationRuleExportError::UnsupportedFormat(_)
    ));
}

#[test]
fn malformed_json_facade_parse_fails_with_deserialization_error() {
    assert_malformed_parse(ExportFormat::Json, MALFORMED_JSON);
}

#[test]
fn malformed_yaml_facade_parse_fails_with_deserialization_error() {
    assert_malformed_parse(ExportFormat::Yaml, MALFORMED_YAML);
}

#[test]
fn nickel_facade_parse_uses_canonical_non_data_guard() {
    let converter = FormatConverterFactory::create_converter(ExportFormat::Nickel);
    let error = converter
        .parse_string(MALFORMED_NICKEL)
        .expect_err("Nickel import should reject non-data forms");
    assert!(matches!(error, ValidationRuleExportError::Validation(_)));
}

fn assert_roundtrip(format: ExportFormat) {
    let converter = FormatConverterFactory::create_converter(format);
    let export = export_fixture();
    let serialized = converter
        .to_string(&export, true)
        .expect("converter serialization should succeed");
    let parsed = converter
        .parse_string(&serialized)
        .expect("converter parse should succeed");

    assert_eq!(parsed.metadata.version, EXPORT_VERSION);
    assert_eq!(parsed.rules.len(), export.rules.len());
    assert_eq!(parsed.rules[0].id, ROUNDTRIP_RULE_ID);
}

fn assert_malformed_parse(format: ExportFormat, input: &str) {
    let converter = FormatConverterFactory::create_converter(format);
    let error = converter
        .parse_string(input)
        .expect_err("malformed input should fail closed");
    assert!(matches!(
        error,
        ValidationRuleExportError::Deserialization(_)
    ));
}

fn export_fixture() -> ValidationRuleExport {
    let mut rule_types = BTreeMap::new();
    rule_types.insert("Custom".to_string(), usize::from(true));
    ValidationRuleExport {
        metadata: ExportMetadata {
            version: EXPORT_VERSION.to_string(),
            created_at: DateTime::UNIX_EPOCH,
            seaglass_version: SEAGLASS_VERSION.to_string(),
            description: Some("converter parity".to_string()),
            tags: vec!["format".to_string()],
            source: Some("format-converter-test".to_string()),
            author: Some("test".to_string()),
            rule_count: usize::from(true),
            rule_types,
            checksum: None,
        },
        rules: vec![rule_fixture()],
        collections: BTreeMap::new(),
        dependencies: BTreeMap::new(),
    }
}

fn rule_fixture() -> AdvancedValidationRule {
    AdvancedValidationRule {
        id: ROUNDTRIP_RULE_ID.to_string(),
        name: "Roundtrip Rule".to_string(),
        description: "Roundtrip description".to_string(),
        rule_type: RuleCategory::Custom,
        severity: Severity::Warning,
        enabled: true,
        created_at: DateTime::UNIX_EPOCH,
        updated_at: DateTime::UNIX_EPOCH,
        author: Some("tester".to_string()),
        tags: vec!["roundtrip".to_string()],
        custom_expression: None,
        data_quality_rule: None,
        cross_pipeline_rule: None,
        applies_to_nodes: Vec::new(),
        applies_to_columns: Vec::new(),
        execution_context: ExecutionContext::PostNode,
    }
}
