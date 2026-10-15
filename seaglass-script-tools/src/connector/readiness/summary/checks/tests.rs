use super::*;

#[test]
fn accepts_with_accepted_gates() {
    let document = document(accepted_fixture());

    validate_json(&document).expect("summary document valid");
}

#[test]
fn rejects_supported_without_accepted_gate() {
    let document = document(Fixture {
        production_supported: true,
        eligible_for_promotion: true,
        checker_status: "rejected",
        evidence_class: "missing-family",
    });

    let error = validate_json(&document).expect_err("unsupported gate");

    assert!(error.contains("before production_supported can be true"));
}

#[test]
fn rejects_eligible_without_accepted_gate() {
    let document = document(Fixture {
        production_supported: false,
        eligible_for_promotion: true,
        checker_status: "rejected",
        evidence_class: "missing-family",
    });

    let error = validate_json(&document).expect_err("not accepted");

    assert!(error.contains("before eligible_for_promotion can be true"));
}

#[test]
fn rejects_public_production_ready_state() {
    let mut document = document(accepted_fixture());
    document["connectors"][0]["state_boundaries"]["public_production_ready"] =
        serde_json::json!(true);

    let error = validate_json(&document).expect_err("public-production overclaim");

    assert!(error.contains("public-production ready"));
}

#[test]
fn rejects_full_entry_missing_operator_guidance() {
    let mut document = document(accepted_fixture());
    document["connectors"][0]
        .as_object_mut()
        .expect("connector object")
        .remove(OPERATOR_GUIDANCE_FIELD);

    let error = validate_json(&document).expect_err("operator guidance is required");

    assert!(error.contains("missing object operator_guidance"));
}

#[test]
fn rejects_raw_authority_material_in_operator_guidance() {
    let mut document = document(accepted_fixture());
    document["connectors"][0]["operator_guidance"]["status_next_actions"]["denied"] =
        serde_json::json!("inspect https://s3.example.invalid before retrying");

    let error = validate_json(&document).expect_err("raw operator guidance should fail");

    assert!(error.contains("raw authority marker"));
}

#[test]
fn rejects_operator_guidance_that_allows_external_state_before_denial() {
    let mut document = document(accepted_fixture());
    document["connectors"][0]["operator_guidance"]["denial_boundary"]["fail_before_external_state"] =
        serde_json::json!(false);

    let error = validate_json(&document).expect_err("denial must fail before external state");

    assert!(error.contains("fail_before_external_state=true"));
}

#[derive(Clone, Copy)]
struct Fixture<'a> {
    production_supported: bool,
    eligible_for_promotion: bool,
    checker_status: &'a str,
    evidence_class: &'a str,
}

fn accepted_fixture() -> Fixture<'static> {
    Fixture {
        production_supported: true,
        eligible_for_promotion: true,
        checker_status: ACCEPTED_CHECKER_STATUS,
        evidence_class: "complete-synthetic-redacted",
    }
}

fn document(fixture: Fixture<'_>) -> JsonValue {
    serde_json::json!({
        "schema_version": SUMMARY_SCHEMA_VERSION,
        "connectors": [
            payload(S3_CONNECTOR_ID, fixture, "s3_promotion_gate", "docs/fixtures/s3-production-promotion-evidence.json"),
            payload(HTTP_WEBHOOK_CONNECTOR_ID, fixture, "http_webhook_promotion_gate", "docs/fixtures/http-webhook-production-promotion-evidence.json"),
            payload(POSTGRES_CONNECTOR_ID, fixture, "postgres_promotion_gate", "docs/fixtures/postgres-database-production-promotion-evidence.json")
        ]
    })
}

fn payload(
    id: &str,
    fixture: Fixture<'_>,
    gate_field: &str,
    source_fixture: impl AsRef<str>,
) -> JsonValue {
    serde_json::json!({
        "id": id,
        "production_supported": fixture.production_supported,
        "state_boundaries": {
            "public_production_ready": false,
            "public_production_status": PUBLIC_PRODUCTION_UNSUPPORTED_STATUS
        },
        "promotion": {
            "eligible_for_promotion": fixture.eligible_for_promotion,
            gate_field: {
                "source_fixture": source_fixture.as_ref(),
                "checker_status": fixture.checker_status,
                "evidence_class": fixture.evidence_class
            }
        },
        "operator_guidance": operator_guidance()
    })
}

fn operator_guidance() -> JsonValue {
    serde_json::json!({
        "status_next_actions": {
            "accepted": "use accepted bounded request with hash-only receipt",
            "denied": "inspect denied capability hash before retrying",
            "missing_capability": "add host-owned capability policy before retrying",
            "unsupported": "open a separate promotion change",
            "default_off_live_smoke": "keep live smoke off unless explicitly opted in"
        },
        "schema_discovery": {
            "accepted_shape": "bounded schema hash metadata",
            "unsupported_boundary": "no broad external catalog scan",
            "drift_denial": "fail closed on schema drift",
            "pre_external_state": true
        },
        "denial_boundary": {
            "policy_denied": "deny before connector client calls",
            "missing_authority": "name the missing capability",
            "payload_bounds": "report the limit class only",
            "fail_before_external_state": true
        },
        "redacted_receipt_fields": ["endpoint_hash", "credential_ref_hash"],
        "forbidden_raw_material": ["raw credentials", "raw endpoints", "raw SQL"]
    })
}
