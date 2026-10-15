#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, Utc};
use seaglass_validation_core::advanced::{
    AdvancedValidationRule, ExecutionContext, RuleCategory, Severity,
};
use seaglass_validation_document::{
    CreateCollectionParams, DocumentBackedRuleService, DocumentStorageError,
};
use serde_json::{json, Value};

const COLLECTION_ALPHA: &str = "collection_alpha";
const COLLECTION_BETA: &str = "collection_beta";
const COLLECTION_NAME_ALPHA: &str = "Alpha Rules";
const COLLECTION_NAME_BETA: &str = "Beta Rules";
const COLLECTION_DESCRIPTION: &str = "Rules used by document-backed service tests";
const COLLECTION_VISIBILITY: &str = "private";
const COLLECTION_CREATED_AT: &str = "2026-05-28T20:00:00Z";
const TAG_FINANCE: &str = "finance";
const TAG_IMPORT: &str = "ingest";
const RULE_ID_PRESENT: &str = "rule_present";
const RULE_ID_TYPED: &str = "rule_typed";
const RULE_NAME_PRESENT: &str = "Present value";
const RULE_NAME_TYPED: &str = "Typed rule";
const RULE_DESCRIPTION_TYPED: &str = "Typed rule for document-backed service tests";
const RULE_AUTHOR: &str = "owner-test";
const RULE_KIND_REQUIRED: &str = "required";
const FIRST_RULE_INDEX: usize = 0;
const EXPECTED_COLLECTION_COUNT_AFTER_ONE: u32 = 1;
const EXPECTED_COLLECTION_COUNT_AFTER_TWO: u32 = 2;
const MALFORMED_RULE_INDEX: usize = 0;
const CORRUPT_DOCUMENT_BYTES: &[u8] = b"not an automerge rule document";

#[test]
fn document_backed_rules_round_trip_through_bytes() -> Result<(), String> {
    let mut service = DocumentBackedRuleService::new();
    let tags = vec![TAG_FINANCE.to_string(), TAG_IMPORT.to_string()];
    let created_at = fixed_time()?;
    let params = collection_params(
        COLLECTION_ALPHA,
        COLLECTION_NAME_ALPHA,
        Some(COLLECTION_DESCRIPTION),
        &tags,
        created_at,
    );

    let created_id = service
        .create_collection_at(&params)
        .map_err(|error| error.to_string())?;
    assert_eq!(created_id, COLLECTION_ALPHA);
    assert_eq!(
        service
            .collection_count()
            .map_err(|error| error.to_string())?,
        EXPECTED_COLLECTION_COUNT_AFTER_ONE
    );

    let rule = rule_json(RULE_ID_PRESENT, RULE_NAME_PRESENT, RULE_KIND_REQUIRED);
    service
        .add_rule(COLLECTION_ALPHA, &rule)
        .map_err(|error| error.to_string())?;

    let bytes = service.save();
    assert!(!bytes.is_empty());

    let mut loaded =
        DocumentBackedRuleService::from_bytes(&bytes).map_err(|error| error.to_string())?;
    let materialized = loaded.materialize().map_err(|error| error.to_string())?;
    assert_collection_materialized(materialized, COLLECTION_ALPHA, COLLECTION_NAME_ALPHA)?;
    assert_rule_materialized(
        materialized,
        COLLECTION_ALPHA,
        RULE_ID_PRESENT,
        RULE_NAME_PRESENT,
    )?;
    Ok(())
}

#[test]
fn document_backed_typed_rule_remove_and_merge_paths() -> Result<(), String> {
    let mut service = DocumentBackedRuleService::new();
    let tags = Vec::new();
    let created_at = fixed_time()?;
    let alpha_params = collection_params(
        COLLECTION_ALPHA,
        COLLECTION_NAME_ALPHA,
        None,
        &tags,
        created_at,
    );
    service
        .create_collection_at(&alpha_params)
        .map_err(|error| error.to_string())?;

    let typed_rule = advanced_rule(RULE_ID_TYPED, RULE_NAME_TYPED, created_at);
    service
        .add_typed_rule(COLLECTION_ALPHA, &typed_rule)
        .map_err(|error| error.to_string())?;
    let materialized = service.materialize().map_err(|error| error.to_string())?;
    assert_rule_materialized(
        materialized,
        COLLECTION_ALPHA,
        RULE_ID_TYPED,
        RULE_NAME_TYPED,
    )?;

    service
        .remove_rule(COLLECTION_ALPHA, RULE_ID_TYPED)
        .map_err(|error| error.to_string())?;
    let materialized = service.materialize().map_err(|error| error.to_string())?;
    assert_collection_rules_empty(materialized, COLLECTION_ALPHA)?;

    let mut other = DocumentBackedRuleService::new();
    let beta_params = collection_params(
        COLLECTION_BETA,
        COLLECTION_NAME_BETA,
        None,
        &tags,
        created_at,
    );
    other
        .create_collection_at(&beta_params)
        .map_err(|error| error.to_string())?;
    service
        .merge(other.document_mut())
        .map_err(|error| error.to_string())?;

    assert!(service
        .collection_ids()
        .map_err(|error| error.to_string())?
        .contains(&COLLECTION_ALPHA.to_string()));
    Ok(())
}

#[test]
fn document_backed_collection_ids_are_sorted() -> Result<(), String> {
    let mut service = DocumentBackedRuleService::new();
    let tags = Vec::new();
    let created_at = fixed_time()?;
    let beta_params = collection_params(
        COLLECTION_BETA,
        COLLECTION_NAME_BETA,
        None,
        &tags,
        created_at,
    );
    let alpha_params = collection_params(
        COLLECTION_ALPHA,
        COLLECTION_NAME_ALPHA,
        None,
        &tags,
        created_at,
    );

    service
        .create_collection_at(&beta_params)
        .map_err(|error| error.to_string())?;
    service
        .create_collection_at(&alpha_params)
        .map_err(|error| error.to_string())?;

    assert_eq!(
        service
            .collection_count()
            .map_err(|error| error.to_string())?,
        EXPECTED_COLLECTION_COUNT_AFTER_TWO
    );
    assert_eq!(
        service
            .collection_ids()
            .map_err(|error| error.to_string())?,
        vec![COLLECTION_ALPHA.to_string(), COLLECTION_BETA.to_string()]
    );
    Ok(())
}

#[test]
fn document_backed_service_rejects_invalid_collection_and_rule_inputs() -> Result<(), String> {
    let mut service = DocumentBackedRuleService::new();
    let tags = Vec::new();
    let created_at = fixed_time()?;
    let empty_id_collection = collection_params("", COLLECTION_NAME_ALPHA, None, &tags, created_at);
    let empty_id_error = service
        .create_collection_at(&empty_id_collection)
        .expect_err("empty collection id must fail");
    assert!(matches!(empty_id_error, DocumentStorageError::Storage(_)));

    let invalid_collection = collection_params(COLLECTION_ALPHA, "", None, &tags, created_at);
    let collection_error = service
        .create_collection_at(&invalid_collection)
        .expect_err("empty collection name must fail");
    assert!(matches!(collection_error, DocumentStorageError::Storage(_)));

    let empty_visibility_collection = CreateCollectionParams {
        collection_id: COLLECTION_ALPHA,
        name: COLLECTION_NAME_ALPHA,
        description: None,
        tags: &tags,
        visibility: "",
        created_at,
    };
    let empty_visibility_error = service
        .create_collection_at(&empty_visibility_collection)
        .expect_err("empty collection visibility must fail");
    assert!(matches!(
        empty_visibility_error,
        DocumentStorageError::Storage(_)
    ));

    let tags_with_empty_value = vec![String::new()];
    let empty_tag_collection = collection_params(
        COLLECTION_ALPHA,
        COLLECTION_NAME_ALPHA,
        None,
        &tags_with_empty_value,
        created_at,
    );
    let empty_tag_error = service
        .create_collection_at(&empty_tag_collection)
        .expect_err("empty collection tag must fail");
    assert!(matches!(empty_tag_error, DocumentStorageError::Storage(_)));

    let valid_collection = collection_params(
        COLLECTION_ALPHA,
        COLLECTION_NAME_ALPHA,
        None,
        &tags,
        created_at,
    );
    service
        .create_collection_at(&valid_collection)
        .map_err(|error| error.to_string())?;

    let duplicate_id_collection = collection_params(
        COLLECTION_ALPHA,
        COLLECTION_NAME_BETA,
        None,
        &tags,
        created_at,
    );
    let duplicate_id_error = service
        .create_collection_at(&duplicate_id_collection)
        .expect_err("duplicate collection id must fail");
    assert!(matches!(
        duplicate_id_error,
        DocumentStorageError::Storage(_)
    ));

    let duplicate_name_collection = collection_params(
        COLLECTION_BETA,
        COLLECTION_NAME_ALPHA,
        None,
        &tags,
        created_at,
    );
    let duplicate_name_error = service
        .create_collection_at(&duplicate_name_collection)
        .expect_err("duplicate collection name with different id must fail");
    assert!(matches!(
        duplicate_name_error,
        DocumentStorageError::Storage(_)
    ));

    let invalid_rule = json!({ "name": RULE_NAME_PRESENT });
    let invalid_rule_error = service
        .add_rule(COLLECTION_ALPHA, &invalid_rule)
        .expect_err("rule without id must fail");
    assert!(matches!(
        invalid_rule_error,
        DocumentStorageError::Storage(_)
    ));

    let missing_collection_error = service
        .add_rule(
            COLLECTION_BETA,
            &rule_json(RULE_ID_PRESENT, RULE_NAME_PRESENT, RULE_KIND_REQUIRED),
        )
        .expect_err("missing collection must fail");
    assert!(matches!(
        missing_collection_error,
        DocumentStorageError::CollectionNotFound(_)
    ));
    assert_eq!(
        service
            .collection_count()
            .map_err(|error| error.to_string())?,
        EXPECTED_COLLECTION_COUNT_AFTER_ONE
    );
    let materialized = service.materialize().map_err(|error| error.to_string())?;
    assert_collection_materialized(materialized, COLLECTION_ALPHA, COLLECTION_NAME_ALPHA)?;
    assert_collection_absent(materialized, COLLECTION_BETA)?;
    assert_collection_rules_empty(materialized, COLLECTION_ALPHA)?;
    Ok(())
}

#[test]
fn document_backed_from_bytes_rejects_corrupt_bytes() -> Result<(), String> {
    let error = match DocumentBackedRuleService::from_bytes(CORRUPT_DOCUMENT_BYTES) {
        Ok(_) => return Err("corrupt bytes must fail before service use".to_string()),
        Err(error) => error,
    };

    assert!(matches!(error, DocumentStorageError::Storage(_)));
    assert!(error.to_string().contains("Failed to load .sgr"));
    Ok(())
}

#[test]
fn document_backed_import_rejects_malformed_stored_document() -> Result<(), String> {
    let malformed_document = json!({
        "collections": {
            COLLECTION_ALPHA: {
                "rules": [
                    {
                        "id": MALFORMED_RULE_INDEX,
                        "name": RULE_NAME_PRESENT,
                    }
                ]
            }
        }
    });

    let error = match DocumentBackedRuleService::from_json(&malformed_document) {
        Ok(_) => return Err("malformed stored document must fail before service use".to_string()),
        Err(error) => error,
    };

    assert!(matches!(error, DocumentStorageError::Storage(_)));
    assert!(error.to_string().contains("rule 0 id"));
    Ok(())
}

#[test]
fn document_backed_remove_rule_reports_missing_rule() -> Result<(), String> {
    let mut service = DocumentBackedRuleService::new();
    let tags = Vec::new();
    let created_at = fixed_time()?;
    let params = collection_params(
        COLLECTION_ALPHA,
        COLLECTION_NAME_ALPHA,
        None,
        &tags,
        created_at,
    );
    service
        .create_collection_at(&params)
        .map_err(|error| error.to_string())?;

    let missing_collection_error = service
        .delete_collection(COLLECTION_BETA)
        .expect_err("missing collection deletion must fail");
    assert!(matches!(
        missing_collection_error,
        DocumentStorageError::CollectionNotFound(_)
    ));

    let missing_error = service
        .remove_rule(COLLECTION_ALPHA, RULE_ID_PRESENT)
        .expect_err("missing rule removal must fail");
    assert!(matches!(
        missing_error,
        DocumentStorageError::RuleNotFound { .. }
    ));
    Ok(())
}

fn fixed_time() -> Result<DateTime<Utc>, String> {
    DateTime::parse_from_rfc3339(COLLECTION_CREATED_AT)
        .map(|time| time.with_timezone(&Utc))
        .map_err(|error| error.to_string())
}

fn collection_params<'a>(
    collection_id: &'a str,
    name: &'a str,
    description: Option<&'a str>,
    tags: &'a [String],
    created_at: DateTime<Utc>,
) -> CreateCollectionParams<'a> {
    CreateCollectionParams {
        collection_id,
        name,
        description,
        tags,
        visibility: COLLECTION_VISIBILITY,
        created_at,
    }
}

fn rule_json(rule_id: &str, name: &str, kind: &str) -> Value {
    json!({
        "id": rule_id,
        "name": name,
        "kind": kind,
        "enabled": true,
    })
}

fn advanced_rule(rule_id: &str, name: &str, timestamp: DateTime<Utc>) -> AdvancedValidationRule {
    AdvancedValidationRule {
        id: rule_id.to_string(),
        name: name.to_string(),
        description: RULE_DESCRIPTION_TYPED.to_string(),
        rule_type: RuleCategory::Custom,
        severity: Severity::Warning,
        enabled: true,
        created_at: timestamp,
        updated_at: timestamp,
        author: Some(RULE_AUTHOR.to_string()),
        tags: vec![TAG_IMPORT.to_string()],
        custom_expression: None,
        data_quality_rule: None,
        cross_pipeline_rule: None,
        applies_to_nodes: Vec::new(),
        applies_to_columns: Vec::new(),
        execution_context: ExecutionContext::PostNode,
    }
}

fn assert_collection_materialized(
    materialized: &Value,
    collection_id: &str,
    expected_name: &str,
) -> Result<(), String> {
    let collection = materialized
        .get("collections")
        .and_then(|collections| collections.get(collection_id))
        .ok_or_else(|| format!("missing collection {collection_id}"))?;
    assert_eq!(
        collection.get("id").and_then(Value::as_str),
        Some(collection_id)
    );
    assert_eq!(
        collection.get("name").and_then(Value::as_str),
        Some(expected_name)
    );
    assert_eq!(
        collection.get("visibility").and_then(Value::as_str),
        Some(COLLECTION_VISIBILITY)
    );
    Ok(())
}

fn assert_collection_absent(materialized: &Value, collection_id: &str) -> Result<(), String> {
    let exists = materialized
        .get("collections")
        .and_then(|collections| collections.get(collection_id))
        .is_some();
    if exists {
        return Err(format!("unexpected collection {collection_id}"));
    }
    Ok(())
}

fn assert_collection_rules_empty(materialized: &Value, collection_id: &str) -> Result<(), String> {
    let rules = materialized
        .get("collections")
        .and_then(|collections| collections.get(collection_id))
        .and_then(|collection| collection.get("rules"))
        .and_then(Value::as_array)
        .ok_or_else(|| format!("missing rules for collection {collection_id}"))?;
    if !rules.is_empty() {
        return Err(format!("expected no rules for collection {collection_id}"));
    }
    Ok(())
}

fn assert_rule_materialized(
    materialized: &Value,
    collection_id: &str,
    expected_rule_id: &str,
    expected_rule_name: &str,
) -> Result<(), String> {
    let rules = materialized
        .get("collections")
        .and_then(|collections| collections.get(collection_id))
        .and_then(|collection| collection.get("rules"))
        .and_then(Value::as_array)
        .ok_or_else(|| format!("missing rules for collection {collection_id}"))?;
    let rule = rules
        .get(FIRST_RULE_INDEX)
        .ok_or_else(|| format!("missing first rule for collection {collection_id}"))?;
    assert_eq!(
        rule.get("id").and_then(Value::as_str),
        Some(expected_rule_id)
    );
    assert_eq!(
        rule.get("name").and_then(Value::as_str),
        Some(expected_rule_name)
    );
    Ok(())
}
