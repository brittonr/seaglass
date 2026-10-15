use super::*;

#[test]
fn accepts_complete_artifact_fixture() {
    let fixture = complete_fixture();

    validate(&fixture).expect("support fixture valid");
}

#[test]
fn rejects_missing_required_bundle() {
    let mut fixture = complete_fixture();
    fixture["bundles"] = serde_json::json!([]);

    let error = validate(&fixture).expect_err("missing required bundle");

    assert!(error.contains("missing connector support bundles"));
}

#[test]
fn rejects_promoting_bundle() {
    let mut fixture = complete_fixture();
    fixture["bundles"][0]["production_supported"] = serde_json::json!(true);

    let error = validate(&fixture).expect_err("promoting bundle");

    assert!(error.contains("production_supported=false"));
}

#[test]
fn rejects_stale_bundle_timestamp() {
    let mut fixture = complete_fixture();
    fixture["bundles"][0]["captured_at"] = serde_json::json!("2026-05-15T00:00:00Z");

    let error = validate(&fixture).expect_err("stale bundle");

    assert!(error.contains("is stale"));
}

#[test]
fn rejects_forbidden_redaction_marker() {
    let mut fixture = complete_fixture();
    fixture["bundles"][0]["diagnostics"]["next_action"] = serde_json::json!("password=raw");

    let error = validate(&fixture).expect_err("raw marker");

    assert!(error.contains("forbidden marker"));
}

#[test]
fn rejects_missing_operator_diagnostic() {
    let mut fixture = complete_fixture();
    fixture["bundles"][0]["diagnostics"]
        .as_object_mut()
        .expect("diagnostics object")
        .remove("next_action");

    let error = validate(&fixture).expect_err("operator diagnostics required");

    assert!(error.contains("diagnostics missing string next_action"));
}

fn complete_fixture() -> serde_json::Value {
    serde_json::json!({
        "schema_version": FIXTURE_SET_SCHEMA,
        "non_promoting": true,
        "freshness": {
            "policy": SUPPORT_ARTIFACT_FRESHNESS_POLICY,
            "evidence_not_before": SUPPORT_ARTIFACT_NOT_BEFORE,
            "production_promoting": false
        },
        "bundles": [
            bundle(S3_CONNECTOR_ID),
            bundle(HTTP_WEBHOOK_CONNECTOR_ID),
            bundle(POSTGRES_CONNECTOR_ID)
        ]
    })
}

fn bundle(connector_id: &str) -> serde_json::Value {
    serde_json::json!({
        "connector_id": connector_id,
        "captured_at": "2026-05-16T00:00:00Z",
        "diagnostics": {
            "message_class": "fixture",
            "redaction": "hash_only",
            "operator_denial": "deny before external state access",
            "schema_discovery": "bounded schema guidance",
            "next_action": "inspect redacted hashes before retrying"
        },
        "production_supported": false
    })
}
