#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, Utc};
use seaglass_validation::rule_collection::document_backed::{
    CreateCollectionParams, DocumentBackedRuleService, DocumentStorageError,
};
use seaglass_validation_document::DocumentBackedRuleService as OwnerDocumentBackedRuleService;
use serde_json::Value;

const STORE_SOURCE: &str = include_str!("../src/rule_collection/store.rs");
const COLLECTION_ID: &str = "facade_collection";
const COLLECTION_NAME: &str = "Facade Collection";
const COLLECTION_VISIBILITY: &str = "private";
const COLLECTION_CREATED_AT: &str = "2026-05-28T20:00:00Z";
const RULE_ID: &str = "facade_rule";
const RULE_NAME: &str = "Facade rule";
const RULE_KIND: &str = "required";
const FIRST_RULE_INDEX: usize = 0;
const FORBIDDEN_RULE_DOCUMENT_IMPORT: &str = "seaglass_document::rules::RuleDocument";
const FORBIDDEN_SERVICE_STRUCT: &str = "struct DocumentBackedRuleService";

#[test]
fn facade_document_backed_path_reexports_owner_service() -> Result<(), String> {
    let mut service: OwnerDocumentBackedRuleService = DocumentBackedRuleService::new();
    let tags = vec!["compat".to_string()];
    let created_at = fixed_time()?;
    let params = CreateCollectionParams {
        collection_id: COLLECTION_ID,
        name: COLLECTION_NAME,
        description: None,
        tags: &tags,
        visibility: COLLECTION_VISIBILITY,
        created_at,
    };

    let created_id = service
        .create_collection_at(&params)
        .map_err(|error| error.to_string())?;
    service
        .add_rule(COLLECTION_ID, &rule_json())
        .map_err(|error| error.to_string())?;
    let bytes = service.save();
    let mut loaded = DocumentBackedRuleService::from_bytes(&bytes)
        .map_err(|error| format!("facade load should delegate to owner: {error}"))?;

    let materialized = loaded.materialize().map_err(|error| error.to_string())?;
    let collection = materialized
        .get("collections")
        .and_then(|collections| collections.get(COLLECTION_ID))
        .ok_or_else(|| "missing facade collection".to_string())?;
    let rule = collection
        .get("rules")
        .and_then(Value::as_array)
        .and_then(|rules| rules.get(FIRST_RULE_INDEX))
        .ok_or_else(|| "missing facade rule".to_string())?;

    assert_eq!(created_id, COLLECTION_ID);
    assert_eq!(
        collection.get("name").and_then(Value::as_str),
        Some(COLLECTION_NAME)
    );
    assert_eq!(rule.get("id").and_then(Value::as_str), Some(RULE_ID));
    Ok(())
}

#[test]
fn facade_document_backed_path_reports_owner_errors() -> Result<(), String> {
    let mut service = DocumentBackedRuleService::new();
    let tags = vec![String::new()];
    let created_at = fixed_time()?;
    let params = CreateCollectionParams {
        collection_id: COLLECTION_ID,
        name: COLLECTION_NAME,
        description: None,
        tags: &tags,
        visibility: COLLECTION_VISIBILITY,
        created_at,
    };

    let error = service
        .create_collection_at(&params)
        .expect_err("facade path must return owner validation errors");

    assert!(matches!(error, DocumentStorageError::Storage(_)));
    assert!(error.to_string().contains("rule collection tag"));
    Ok(())
}

#[test]
fn facade_store_source_stays_compatibility_only() {
    assert!(!STORE_SOURCE.contains(FORBIDDEN_RULE_DOCUMENT_IMPORT));
    assert!(!STORE_SOURCE.contains(FORBIDDEN_SERVICE_STRUCT));
}

fn fixed_time() -> Result<DateTime<Utc>, String> {
    DateTime::parse_from_rfc3339(COLLECTION_CREATED_AT)
        .map(|time| time.with_timezone(&Utc))
        .map_err(|error| error.to_string())
}

fn rule_json() -> Value {
    serde_json::json!({
        "id": RULE_ID,
        "name": RULE_NAME,
        "kind": RULE_KIND,
        "enabled": true,
    })
}
