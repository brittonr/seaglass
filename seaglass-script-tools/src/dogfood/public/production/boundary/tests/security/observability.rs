use super::super::fixtures::*;

#[test]
fn accepts_complete_privacy_fixture_without_promoting_profile() {
    let evidence: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/fixtures/public-production/complete-security-privacy-review-evidence.json"
    )))
    .expect("security privacy fixture");

    crate::dogfood_public_production_boundary::families::checks::validate_security_privacy_evidence(
        &evidence,
        crate::dogfood_public_production_boundary::families::model::READY_PASSING,
    )
    .expect("complete security privacy evidence");
}

#[test]
fn rejects_privacy_missing_required_fields() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let mut evidence: serde_json::Value =
        serde_json::from_str(&security_privacy_evidence_json(PASSING_STATE))
            .expect("security privacy fixture");
    evidence
        .get_mut("security_privacy_artifacts")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("secret_handling");

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_security_privacy_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("missing security privacy field");

    assert!(error
        .to_string()
        .contains("security/privacy review evidence mismatch: secret_handling"));
}

#[test]
fn rejects_stale_privacy_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&security_privacy_evidence_json(PASSING_STATE))
            .expect("security privacy fixture");
    evidence["captured_at"] = serde_json::Value::String("2000-01-01T00:00:00Z".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_security_privacy_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("stale security privacy evidence");

    assert!(error
        .to_string()
        .contains("security/privacy review evidence mismatch: captured_at"));
}

#[test]
fn rejects_non_privacy_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&security_privacy_evidence_json(PASSING_STATE))
            .expect("security privacy fixture");
    evidence["environment"] = serde_json::Value::String("default-local".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_security_privacy_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("non-public security privacy evidence");

    assert!(error
        .to_string()
        .contains("security/privacy review evidence mismatch: environment"));
}

#[test]
fn rejects_privacy_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&security_privacy_evidence_json(PASSING_STATE))
            .expect("security privacy fixture");
    evidence["security_privacy_artifacts"]["threat_model_scope"] = serde_json::Value::String(
        "evidence/final/dogfood-security.md#threat-model-scope".to_string(),
    );

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_security_privacy_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("dogfood security privacy substitution");

    assert!(error
        .to_string()
        .contains("security/privacy review evidence mismatch: threat_model_scope"));
}

#[test]
fn rejects_raw_secret_privacy_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&security_privacy_evidence_json(PASSING_STATE))
            .expect("security privacy fixture");
    evidence["redaction_boundary"] =
        serde_json::Value::String("RAW_SECRET=do-not-preserve".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_security_privacy_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("raw secret security privacy evidence");

    assert!(error
        .to_string()
        .contains("security/privacy review evidence mismatch: raw_authority_material"));
}

#[test]
fn accepts_complete_fixture_without_promoting_profile() {
    let evidence: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/fixtures/public-production/complete-observability-evidence.json"
    )))
    .expect("observability fixture");

    crate::dogfood_public_production_boundary::families::checks::validate_observability_evidence(
        &evidence,
        crate::dogfood_public_production_boundary::families::model::READY_PASSING,
    )
    .expect("complete observability evidence");
}

#[test]
fn rejects_missing_required_fields() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let mut evidence: serde_json::Value =
        serde_json::from_str(&observability_evidence_json(PASSING_STATE))
            .expect("observability fixture");
    evidence
        .get_mut("observability_artifacts")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("metric_coverage");

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_observability_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("missing observability field");

    assert!(error
        .to_string()
        .contains("observability evidence mismatch: metric_coverage"));
}

#[test]
fn rejects_stale_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&observability_evidence_json(PASSING_STATE))
            .expect("observability fixture");
    evidence["captured_at"] = serde_json::Value::String("2000-01-01T00:00:00Z".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_observability_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("stale observability evidence");

    assert!(error
        .to_string()
        .contains("observability evidence mismatch: captured_at"));
}

#[test]
fn rejects_non_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&observability_evidence_json(PASSING_STATE))
            .expect("observability fixture");
    evidence["environment"] = serde_json::Value::String("default-local".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_observability_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("non-public observability evidence");

    assert!(error
        .to_string()
        .contains("observability evidence mismatch: environment"));
}

#[test]
fn rejects_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&observability_evidence_json(PASSING_STATE))
            .expect("observability fixture");
    evidence["observability_artifacts"]["log_coverage"] = serde_json::Value::String(
        "evidence/final/dogfood-observability.md#log-coverage".to_string(),
    );

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_observability_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("dogfood observability substitution");

    assert!(error
        .to_string()
        .contains("observability evidence mismatch: log_coverage"));
}

#[test]
fn rejects_sensitive_telemetry_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&observability_evidence_json(PASSING_STATE))
            .expect("observability fixture");
    evidence["redaction_boundary"] =
        serde_json::Value::String("RAW_PRODUCTION_LOG=do-not-store".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_observability_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("sensitive observability evidence");

    assert!(error
        .to_string()
        .contains("observability evidence mismatch: sensitive_telemetry"));
}
