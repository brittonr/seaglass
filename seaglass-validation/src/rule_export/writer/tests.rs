use chrono::TimeZone;

const BULK_EXPORT_COLLECTION_COUNT: usize = 2;
#[cfg(not(target_arch = "wasm32"))]
const INVALID_NATIVE_BASE_PATH: &str = "\0";

fn fixed_time() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc
        .with_ymd_and_hms(2026, 5, 5, 12, 0, 0)
        .single()
        .expect("fixed timestamp")
}

fn rule(
    id: &str,
    category: crate::advanced::RuleCategory,
    tags: Vec<&str>,
) -> crate::advanced::AdvancedValidationRule {
    crate::advanced::AdvancedValidationRule {
        id: id.to_string(),
        name: format!("Rule {id}"),
        description: format!("Description for {id}"),
        rule_type: category,
        severity: seaglass_ui_model::Severity::Warning,
        enabled: true,
        created_at: fixed_time(),
        updated_at: fixed_time(),
        author: None,
        tags: tags.into_iter().map(str::to_string).collect(),
        custom_expression: None,
        data_quality_rule: None,
        cross_pipeline_rule: None,
        applies_to_nodes: vec![format!("node_{id}")],
        applies_to_columns: vec![format!("column_{id}")],
        execution_context: crate::advanced::ExecutionContext::PostNode,
    }
}

#[test]
fn export_json_maps_use_canonical_key_order() {
    let service = super::ValidationRuleExportService::new();
    let options = crate::rule_export::ExportOptions {
        format: crate::rule_export::ExportFormat::Json,
        pretty_print: true,
        ..crate::rule_export::ExportOptions::default()
    };
    let rules = vec![
        rule(
            "rule-z",
            crate::advanced::RuleCategory::DataQuality,
            vec!["zeta", "alpha"],
        ),
        rule(
            "rule-a",
            crate::advanced::RuleCategory::BusinessLogic,
            vec!["beta"],
        ),
    ];

    let json = service
        .export_rules_at(&rules, &options, fixed_time())
        .expect("export json");

    assert!(
        json.contains(
            "\"rule_types\": {\n      \"BusinessLogic\": 1,\n      \"DataQuality\": 1\n    }"
        ),
        "rule type keys should be lexical in JSON: {json}"
    );
    assert!(
            json.contains(
                "\"collections\": {\n    \"alpha\": [\n      \"rule-z\"\n    ],\n    \"beta\": [\n      \"rule-a\"\n    ],\n    \"zeta\": [\n      \"rule-z\"\n    ]\n  }"
            ),
            "collection keys should be lexical in JSON: {json}"
        );
    assert!(
            json.contains(
                "\"dependencies\": {\n    \"rule-a\": [\n      \"column:column_rule-a\",\n      \"node:node_rule-a\"\n    ],\n    \"rule-z\": [\n      \"column:column_rule-z\",\n      \"node:node_rule-z\"\n    ]\n  }"
            ),
            "dependency keys should be lexical in JSON: {json}"
        );
}

#[cfg(not(target_arch = "wasm32"))]
type RuleCollectionMap =
    std::collections::HashMap<String, Vec<crate::advanced::AdvancedValidationRule>>;

#[cfg(not(target_arch = "wasm32"))]
fn bulk_collections_fixture() -> RuleCollectionMap {
    let mut collections = std::collections::HashMap::new();
    collections.insert(
        "zeta".to_string(),
        vec![rule(
            "rule-z",
            crate::advanced::RuleCategory::DataQuality,
            vec!["zeta"],
        )],
    );
    collections.insert(
        "alpha".to_string(),
        vec![rule(
            "rule-a",
            crate::advanced::RuleCategory::BusinessLogic,
            vec!["alpha"],
        )],
    );
    collections
}

#[cfg(not(target_arch = "wasm32"))]
fn remove_file_if_present(path: &str) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("failed to remove {path}: {error}"),
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn bulk_export_plan_records_order_without_file_effects() {
    let service = super::ValidationRuleExportService::new();
    let options = crate::rule_export::ExportOptions {
        format: crate::rule_export::ExportFormat::Json,
        pretty_print: true,
        ..crate::rule_export::ExportOptions::default()
    };
    let collections = bulk_collections_fixture();
    let base_path = std::env::temp_dir()
        .join("seaglass-validation-export-plan")
        .to_string_lossy()
        .into_owned();
    let alpha_path = format!("{base_path}_alpha.json");
    let zeta_path = format!("{base_path}_zeta.json");
    remove_file_if_present(&alpha_path);
    remove_file_if_present(&zeta_path);

    let plan = service.plan_bulk_export(&collections, &base_path, &options);

    assert_eq!(plan.entries.len(), BULK_EXPORT_COLLECTION_COUNT);
    assert_eq!(
        plan.written_file_paths(),
        vec![alpha_path.clone(), zeta_path]
    );
    let alpha_entry = plan.entries.first().expect("alpha entry should be first");
    assert_eq!(alpha_entry.collection_name, "alpha");
    assert_eq!(
        alpha_entry.options.description.as_deref(),
        Some("Rules for alpha")
    );
    assert!(alpha_entry.options.tags.iter().any(|tag| tag == "alpha"));
    assert!(!std::path::Path::new(&alpha_path).exists());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn bulk_export_returns_collection_paths_in_canonical_order() {
    let service = super::ValidationRuleExportService::new();
    let options = crate::rule_export::ExportOptions {
        format: crate::rule_export::ExportFormat::Json,
        pretty_print: true,
        ..crate::rule_export::ExportOptions::default()
    };
    let collections = bulk_collections_fixture();
    let base_path = std::env::temp_dir()
        .join("seaglass-validation-export-order")
        .to_string_lossy()
        .into_owned();
    let alpha_path = format!("{base_path}_alpha.json");
    let zeta_path = format!("{base_path}_zeta.json");
    remove_file_if_present(&alpha_path);
    remove_file_if_present(&zeta_path);

    let paths = service
        .bulk_export_at(&collections, &base_path, &options, fixed_time())
        .expect("bulk export");

    assert_eq!(paths, vec![alpha_path.clone(), zeta_path.clone()]);
    assert!(std::path::Path::new(&alpha_path).exists());
    assert!(std::path::Path::new(&zeta_path).exists());
    remove_file_if_present(&alpha_path);
    remove_file_if_present(&zeta_path);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn bulk_export_unsupported_format_returns_format_error() {
    let service = super::ValidationRuleExportService::new();
    let options = crate::rule_export::ExportOptions {
        format: crate::rule_export::ExportFormat::Yaml,
        pretty_print: true,
        ..crate::rule_export::ExportOptions::default()
    };
    let collections = bulk_collections_fixture();
    let base_path = std::env::temp_dir()
        .join("seaglass-validation-export-unsupported")
        .to_string_lossy()
        .into_owned();
    let alpha_path = format!("{base_path}_alpha.yaml");
    remove_file_if_present(&alpha_path);

    let error = service
        .bulk_export_at(&collections, &base_path, &options, fixed_time())
        .expect_err("YAML bulk export should fail before file write");

    assert!(matches!(
        error,
        crate::rule_export::ValidationRuleExportError::UnsupportedFormat(_)
    ));
    assert!(!std::path::Path::new(&alpha_path).exists());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn bulk_export_file_shell_error_is_explicit() {
    let service = super::ValidationRuleExportService::new();
    let options = crate::rule_export::ExportOptions {
        format: crate::rule_export::ExportFormat::Json,
        pretty_print: true,
        ..crate::rule_export::ExportOptions::default()
    };
    let collections = bulk_collections_fixture();

    let error = service
        .bulk_export_at(
            &collections,
            INVALID_NATIVE_BASE_PATH,
            &options,
            fixed_time(),
        )
        .expect_err("invalid native path should surface file shell failure");

    assert!(matches!(
        error,
        crate::rule_export::ValidationRuleExportError::FileOperation(_)
    ));
}
