#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, LocalResult, TimeZone, Utc};
use seaglass_validation::advanced::{
    AdvancedValidationRule, ExecutionContext, RuleCategory, Severity,
};
use seaglass_validation::bulk_operations::{CollectionManager, CreateManagerRequest};
use seaglass_validation::rule_collection::document_backed::{
    CreateCollectionParams, DocumentBackedRuleService,
};
use seaglass_validation::rule_collection::{
    BatchImportRequest, BatchResult, CollectionVisibility, CreateRequest, CreateWithRulesRequest,
    RuleCollection, RuleCollectionService,
};
use seaglass_validation::rule_export::{
    ExportFormat, ExportOptions, ImportOptions, ImportResult, ValidationRuleExportService,
};
use std::fmt::Debug;
use std::path::{Path, PathBuf};

fn document_created_at() -> DateTime<Utc> {
    let timestamp = Utc.with_ymd_and_hms(2025, 2, 3, 4, 5, 6);
    let is_single_timestamp = matches!(timestamp, LocalResult::Single(_));
    assert!(is_single_timestamp);
    if let LocalResult::Single(value) = timestamp {
        value
    } else {
        DateTime::UNIX_EPOCH
    }
}

fn collection_now() -> DateTime<Utc> {
    let timestamp = Utc.with_ymd_and_hms(2025, 6, 7, 8, 9, 10);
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

fn some_or_fallback<T>(value: Option<T>, fallback: T) -> T {
    assert!(value.is_some());
    if let Some(value) = value {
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

fn default_import_options() -> ImportOptions {
    ImportOptions {
        merge_strategy: seaglass_validation::rule_export::MergeStrategy::Merge,
        validate_compatibility: true,
        skip_invalid: false,
        preserve_ids: true,
        update_existing: true,
        create_backup: true,
    }
}

fn empty_import_result() -> ImportResult {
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

fn empty_batch_result(operation_id: &str) -> BatchResult {
    BatchResult {
        operation_id: operation_id.to_string(),
        success: false,
        processed_count: 0,
        failed_count: 0,
        errors: Vec::new(),
        warnings: Vec::new(),
        results: Vec::new(),
    }
}

fn empty_rule_collection(id: &str, now: DateTime<Utc>) -> RuleCollection {
    RuleCollection {
        id: id.to_string(),
        name: String::new(),
        description: None,
        tags: Vec::new(),
        rules: Vec::new(),
        created_at: now,
        updated_at: now,
        created_by: None,
        visibility: CollectionVisibility::Private,
        share_url: None,
        rule_order: Vec::new(),
        subcollections: Vec::new(),
        version: String::new(),
        checksum: None,
        contributors: Vec::new(),
    }
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn remove_file_if_exists(path: &Path) {
    if path.exists() {
        let remove_result = std::fs::remove_file(path);
        assert!(remove_result.is_ok());
    }
}

fn remove_file_ok(path: &Path) {
    let remove_result = std::fs::remove_file(path);
    assert!(remove_result.is_ok());
}

fn make_rule(id: &str, now: DateTime<Utc>) -> AdvancedValidationRule {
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
        tags: vec!["bulk".to_string()],
        custom_expression: None,
        data_quality_rule: None,
        cross_pipeline_rule: None,
        applies_to_nodes: vec![],
        applies_to_columns: vec![],
        execution_context: ExecutionContext::PostNode,
    }
}

struct TempPathSpec<'a> {
    prefix: &'a str,
    extension: &'a str,
}

fn temp_test_path(spec: TempPathSpec<'_>) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "seaglass_{}_{}_{}.{}",
        spec.prefix,
        std::process::id(),
        std::thread::current().name().unwrap_or("unnamed"),
        spec.extension
    ));
    remove_file_if_exists(&path);
    path
}

#[test]
fn document_backed_create_collection_at_uses_explicit_timestamp() {
    let mut service = DocumentBackedRuleService::new();
    let created_at = document_created_at();
    let tags = vec!["team".to_string(), "quality".to_string()];

    let collection_id = ok_or_fallback(
        service.create_collection_at(&CreateCollectionParams {
            collection_id: "collection-quality-rules",
            name: "Quality Rules",
            description: Some("Rules for shared validation"),
            tags: &tags,
            visibility: "public",
            created_at,
        }),
        String::new(),
    );

    let materialized = ok_or_fallback(service.materialize().cloned(), serde_json::json!({}));
    let collection = &materialized["collections"][&collection_id];
    let expected_timestamp = created_at.to_rfc3339();

    assert_eq!(collection["name"].as_str(), Some("Quality Rules"));
    assert_eq!(
        collection["description"].as_str(),
        Some("Rules for shared validation")
    );
    assert_eq!(
        collection["created_at"].as_str(),
        Some(expected_timestamp.as_str())
    );
    assert_eq!(
        collection["updated_at"].as_str(),
        Some(expected_timestamp.as_str())
    );
}

#[test]
fn document_backed_create_collection_at_preserves_explicit_collection_id() {
    let mut service = DocumentBackedRuleService::new();
    let created_at = document_created_at();
    let tags_explicit = vec!["team".to_string()];
    let collection_id = ok_or_fallback(
        service.create_collection_at(&CreateCollectionParams {
            collection_id: "collection-explicit-id",
            name: "Quality Rules",
            description: Some("Rules for shared validation"),
            tags: &tags_explicit,
            visibility: "public",
            created_at,
        }),
        String::new(),
    );

    let materialized = ok_or_fallback(service.materialize().cloned(), serde_json::json!({}));
    let collection = &materialized["collections"][&collection_id];

    assert_eq!(collection_id, "collection-explicit-id");
    assert_eq!(collection["id"].as_str(), Some("collection-explicit-id"));
}

#[test]
fn document_backed_collection_count_returns_exact_usize_count() {
    let mut service = DocumentBackedRuleService::new();
    let created_at = document_created_at();

    for (collection_id, name) in [
        ("collection-1", "Quality Rules"),
        ("collection-2", "Mapping Rules"),
    ] {
        let labels = vec!["team".to_string()];
        let create_result = service.create_collection_at(&CreateCollectionParams {
            collection_id,
            name,
            description: Some("Rules for shared validation"),
            tags: &labels,
            visibility: "public",
            created_at,
        });
        assert!(create_result.is_ok());
    }

    assert_eq!(ok_or_fallback(service.collection_count(), 0), 2);
}

#[test]
fn create_collection_at_preserves_explicit_id() {
    let now = collection_now();
    let mut service = RuleCollectionService::new_at(now);

    let collection_id = ok_or_fallback(
        service.create_collection_at(CreateRequest {
            name: "Shared Rules".to_string(),
            description: Some("Created from test".to_string()),
            tags: vec!["team".to_string()],
            created_by: Some("tester".to_string()),
            collection_id: "collection-shared-rules".to_string(),
            now,
        }),
        String::new(),
    );

    let created = ok_or_fallback(
        service.get_collection(&collection_id).cloned(),
        empty_rule_collection(&collection_id, now),
    );

    assert_eq!(collection_id, "collection-shared-rules");
    assert_eq!(created.id, "collection-shared-rules");
    assert_eq!(created.created_at, now);
    assert_eq!(created.updated_at, now);
}

#[test]
fn create_collection_with_rules_at_uses_explicit_timestamp() {
    let now = collection_now();
    let mut service = RuleCollectionService::new_at(now);

    let result = ok_or_fallback(
        service.create_collection_with_rules_at(CreateWithRulesRequest {
            collection_id: "collection-shared-rules".to_string(),
            name: "Shared Rules".to_string(),
            description: Some("Created from test".to_string()),
            tags: vec!["team".to_string()],
            rules: vec![make_rule("r1", now), make_rule("r2", now)],
            now,
        }),
        seaglass_validation::rule_collection::CreateCollectionResult {
            collection_id: String::new(),
            collections: Vec::new(),
            stats: seaglass_validation::rule_collection::LibraryStats {
                total_collections: 0,
                total_rules: 0,
                total_tags: 0,
                tag_usage: std::collections::HashMap::new(),
                recent_collections: Vec::new(),
            },
            message: String::new(),
        },
    );

    let created = ok_or_fallback(
        service.get_collection(&result.collection_id).cloned(),
        empty_rule_collection(&result.collection_id, now),
    );

    assert_eq!(created.id, "collection-shared-rules");
    assert_eq!(created.created_at, now);
    assert_eq!(created.updated_at, now);
    assert_eq!(created.rules.len(), 2);
    assert_eq!(created.rule_order, vec!["r1".to_string(), "r2".to_string()]);
    assert_eq!(result.stats.total_collections, 1);
    assert_eq!(result.stats.total_rules, 2);
}

#[test]
fn batch_export_at_preserves_explicit_operation_id() {
    let now = collection_now();
    let mut service = RuleCollectionService::new_at(now);
    let collection_id = "collection-export-rules".to_string();
    let create_result = service.create_collection_at(CreateRequest {
        name: "Export Rules".to_string(),
        description: Some("Rules for export".to_string()),
        tags: vec!["team".to_string()],
        created_by: Some("tester".to_string()),
        collection_id: collection_id.clone(),
        now,
    });
    assert!(create_result.is_ok());
    let add_rules_result =
        service.add_rules_to_collection_at(&collection_id, vec![make_rule("r1", now)], now);
    assert!(add_rules_result.is_ok());

    let base_path = temp_test_path(TempPathSpec {
        prefix: "batch_export",
        extension: "json",
    });
    let base_path_str = base_path.with_extension("");
    let base_path_string = path_string(&base_path_str);
    let result = ok_or_fallback(
        service.batch_export_at(
            "export-op-1".to_string(),
            vec![collection_id.clone()],
            &base_path_string,
            &json_export_options(),
            now,
        ),
        empty_batch_result("export-op-1"),
    );

    let expected_file = PathBuf::from(format!("{}_export_rules.json", base_path_string));
    assert_eq!(result.operation_id, "export-op-1");
    assert_eq!(result.results.len(), 1);
    assert_eq!(result.results[0].collection_id, collection_id);
    assert_eq!(result.results[0].collection_name, "Export Rules");
    assert_eq!(
        result.results[0].output_path.as_deref(),
        Some(path_string(&expected_file).as_str())
    );
    assert!(expected_file.exists());
    let content = ok_or_fallback(std::fs::read_to_string(&expected_file), String::new());
    assert!(content.contains("\"id\": \"r1\""));
    remove_file_ok(&expected_file);
}

#[test]
fn batch_import_at_preserves_explicit_collection_and_rule_ids() {
    let now = collection_now();
    let rule = make_rule("import-rule-1", now);
    let file = temp_test_path(TempPathSpec {
        prefix: "batch_import",
        extension: "json",
    });
    let file_path = path_string(&file);
    let result = ValidationRuleExportService::new().export_to_file_at(
        &[rule],
        &file_path,
        &json_export_options(),
        now,
    );
    assert!(result.is_ok());

    let mut service = RuleCollectionService::new_at(now);
    let file_paths = vec![path_string(&file)];
    let created_collection_ids = vec!["collection-import-rules".to_string()];
    let import_options = default_import_options();
    let result = ok_or_fallback(
        service.batch_import_at(BatchImportRequest {
            operation_id: "import-op-1",
            file_paths: &file_paths,
            created_collection_ids: &created_collection_ids,
            import_options: &import_options,
            create_collections: true,
            imported_at: now,
        }),
        empty_batch_result("import-op-1"),
    );

    let collection = ok_or_fallback(
        service.get_collection("collection-import-rules").cloned(),
        empty_rule_collection("collection-import-rules", now),
    );
    let loaded = some_or_fallback(
        result.results[0].import_result.clone(),
        empty_import_result(),
    );
    assert_eq!(result.operation_id, "import-op-1");
    assert!(result.success);
    assert_eq!(result.results.len(), 1);
    assert_eq!(result.results[0].collection_id, "collection-import-rules");
    assert_eq!(loaded.imported_count, 1);
    assert_eq!(collection.id, "collection-import-rules");
    assert_eq!(collection.rules.len(), 1);
    assert_eq!(collection.rule_order, vec!["import-rule-1".to_string()]);
    assert_eq!(collection.rules[0].id, "import-rule-1");
    remove_file_ok(&file);
}

#[test]
fn batch_import_at_does_not_create_collection_when_import_file_fails() {
    let now = collection_now();
    let invalid_path = temp_test_path(TempPathSpec {
        prefix: "batch_import_invalid",
        extension: "txt",
    });
    let write_result = std::fs::write(&invalid_path, "not-a-supported-import");
    assert!(write_result.is_ok());

    let mut service = RuleCollectionService::new_at(now);
    let invalid_paths = vec![path_string(&invalid_path)];
    let invalid_collection_ids = vec!["collection-import-invalid".to_string()];
    let import_options = default_import_options();
    let result = ok_or_fallback(
        service.batch_import_at(BatchImportRequest {
            operation_id: "import-op-invalid",
            file_paths: &invalid_paths,
            created_collection_ids: &invalid_collection_ids,
            import_options: &import_options,
            create_collections: true,
            imported_at: now,
        }),
        empty_batch_result("import-op-invalid"),
    );

    assert!(!result.success);
    assert_eq!(result.failed_count, 1);
    assert!(result.errors[0].contains("Unsupported file extension: txt"));
    assert!(service.get_collection("collection-import-invalid").is_err());
    remove_file_ok(&invalid_path);
}

#[test]
fn collection_manager_create_collection_at_uses_explicit_id() {
    let now = collection_now();
    let mut manager = CollectionManager::new_at(now);

    let id = ok_or_fallback(
        manager.create_collection_at(CreateManagerRequest {
            name: "Managed Rules".to_string(),
            description: "Created by manager".to_string(),
            tags: vec!["ops".to_string()],
            rules: vec![],
            collection_id: "manager-collection-1".to_string(),
            created_at: now,
        }),
        String::new(),
    );

    let collection = ok_or_fallback(manager.get_collection(&id), empty_rule_collection(&id, now));
    assert_eq!(id, "manager-collection-1");
    assert_eq!(collection.id, "manager-collection-1");
    assert_eq!(
        collection.description.as_deref(),
        Some("Created by manager")
    );
    assert_eq!(collection.tags, vec!["ops".to_string()]);
    assert_eq!(collection.created_at, now);
    assert_eq!(collection.updated_at, now);
}

#[test]
fn collection_queries_return_stable_name_then_id_order() {
    let now = collection_now();
    let mut service = RuleCollectionService::new_at(now);

    for (name, id) in [
        ("Beta Rules", "collection-2"),
        ("Alpha Rules", "collection-1"),
        ("Gamma Rules", "collection-3"),
    ] {
        let create_result = service.create_collection_at(CreateRequest {
            name: name.to_string(),
            description: Some("Shared tag search".to_string()),
            tags: vec!["team".to_string()],
            created_by: None,
            collection_id: id.to_string(),
            now,
        });
        assert!(create_result.is_ok());
    }

    let list_ids: Vec<_> = service
        .get_collections()
        .into_iter()
        .map(|collection| collection.id.as_str())
        .collect();
    let search_ids: Vec<_> = service
        .search_collections("team")
        .into_iter()
        .map(|collection| collection.id.as_str())
        .collect();
    let filter_ids: Vec<_> = service
        .filter_by_tags(vec!["team".to_string()])
        .into_iter()
        .map(|collection| collection.id.as_str())
        .collect();

    assert_eq!(
        list_ids,
        vec!["collection-1", "collection-2", "collection-3"]
    );
    assert_eq!(search_ids, list_ids);
    assert_eq!(filter_ids, list_ids);
}
