use super::super::*;
use super::fixtures::*;

#[test]
fn accepts_complete_fail_closed_fixture() {
    let temp = fixture_repo();

    let check_result = check(temp.path()).expect("boundary ok");

    assert_eq!(
        check_result.evidence_family_count,
        REQUIRED_EVIDENCE_FAMILY_IDS.len()
    );
    assert_eq!(
        check_result.non_promoting_gate_count,
        NON_PROMOTING_GATES.len()
    );
}

#[test]
fn rejects_passable() {
    let temp = fixture_repo();
    let manifest_path = temp.path().join(PROFILE_MANIFEST);
    let manifest = std::fs::read_to_string(&manifest_path)
        .unwrap()
        .replace(r#""gate": null"#, r#""gate": "scripts/pass.sh""#);
    std::fs::write(manifest_path, manifest).unwrap();

    let error = check(temp.path()).expect_err("passable gate");

    assert!(error
        .to_string()
        .contains("must not expose a passable promotion gate"));
}

#[test]
fn accepts_complete_synthetic_receipts_without_promoting_default() {
    let temp = fixture_repo();
    write_file(temp.path(), RECEIPT_FIXTURE_JSON, receipt_json());

    let check_result = check(temp.path()).expect("complete receipts ok");
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(temp.path().join(PROFILE_MANIFEST)).unwrap())
            .unwrap();
    let profile = manifest
        .get("profiles")
        .and_then(|profiles| profiles.get("public-production"))
        .expect("profile");

    assert_eq!(
        check_result.evidence_family_count,
        REQUIRED_EVIDENCE_FAMILY_IDS.len()
    );
    assert_eq!(
        profile
            .get("required_by_default")
            .and_then(serde_json::Value::as_bool),
        Some(false)
    );
    assert!(profile.get("gate").is_some_and(serde_json::Value::is_null));
}

#[test]
fn rejects_partial_receipts() {
    let temp = fixture_repo();
    write_file(temp.path(), RECEIPT_FIXTURE_JSON, receipt_json());
    let path = temp.path().join(RECEIPT_FIXTURE_JSON);
    let mut receipts: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    receipts
        .get_mut("receipts")
        .and_then(serde_json::Value::as_array_mut)
        .unwrap()
        .pop();
    std::fs::write(path, serde_json::to_string_pretty(&receipts).unwrap()).unwrap();

    let error = check(temp.path()).expect_err("partial receipts");

    assert!(error.to_string().contains("receipt family mismatch"));
}

#[test]
fn rejects_unsupported_receipts() {
    let temp = fixture_repo();
    write_file(temp.path(), RECEIPT_FIXTURE_JSON, receipt_json());
    let path = temp.path().join(RECEIPT_FIXTURE_JSON);
    let receipts = std::fs::read_to_string(&path).unwrap().replacen(
        r#""status": "passing""#,
        r#""status": "unsupported""#,
        1,
    );
    std::fs::write(path, receipts).unwrap();

    let error = check(temp.path()).expect_err("unsupported receipt");

    assert!(error.to_string().contains("receipt must be passing"));
}

#[test]
fn rejects_stale_receipts() {
    let temp = fixture_repo();
    write_file(temp.path(), RECEIPT_FIXTURE_JSON, receipt_json());
    let path = temp.path().join(RECEIPT_FIXTURE_JSON);
    let receipts = std::fs::read_to_string(&path)
        .unwrap()
        .replace("2026-05-12T02:46:11Z", "2000-01-01T00:00:00Z");
    std::fs::write(path, receipts).unwrap();

    let error = check(temp.path()).expect_err("stale receipt");

    assert!(error
        .to_string()
        .contains("stale or outside promotion window"));
}

#[test]
fn rejects_receipts_missing_required_fields() {
    let temp = fixture_repo();
    write_file(temp.path(), RECEIPT_FIXTURE_JSON, receipt_json());
    let path = temp.path().join(RECEIPT_FIXTURE_JSON);
    let mut receipts: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    receipts
        .get_mut("receipts")
        .and_then(serde_json::Value::as_array_mut)
        .unwrap()[0]
        .as_object_mut()
        .unwrap()
        .remove("artifact_paths");
    assert!(receipts["receipts"][0].get("artifact_paths").is_none());
    std::fs::write(path, serde_json::to_string_pretty(&receipts).unwrap()).unwrap();

    let error = check(temp.path()).expect_err("missing receipt field");

    assert!(error
        .to_string()
        .contains("missing required field artifact_paths"));
}

#[test]
fn rejects_ready_evidence_family_status() {
    let temp = fixture_repo();
    let checklist_path = temp.path().join(CHECKLIST_JSON);
    let checklist = std::fs::read_to_string(&checklist_path).unwrap().replacen(
        r#""status": "not-ready""#,
        r#""status": "ready""#,
        1,
    );
    std::fs::write(checklist_path, checklist).unwrap();

    let error = check(temp.path()).expect_err("ready evidence");

    assert!(error
        .to_string()
        .contains("evidence family must remain not-ready"));
}

#[test]
fn rejects_partial_support_policy_evidence() {
    let temp = fixture_repo();
    let path = temp.path().join(SUPPORT_POLICY_EVIDENCE_JSON);
    let mut evidence: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    evidence
        .get_mut("policy_artifacts")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("support_hours");
    std::fs::write(path, serde_json::to_string_pretty(&evidence).unwrap()).unwrap();

    let error = check(temp.path()).expect_err("partial support policy");

    assert!(error
        .to_string()
        .contains("support/SLA policy evidence mismatch: support_hours"));
}

#[test]
fn rejects_non_support_policy_evidence() {
    let temp = fixture_repo();
    let path = temp.path().join(SUPPORT_POLICY_EVIDENCE_JSON);
    let evidence = std::fs::read_to_string(&path).unwrap().replace(
        r#""environment": "public-production""#,
        r#""environment": "default-local""#,
    );
    std::fs::write(path, evidence).unwrap();

    let error = check(temp.path()).expect_err("non-public support policy");

    assert!(error
        .to_string()
        .contains("support/SLA policy evidence mismatch: environment"));
}
