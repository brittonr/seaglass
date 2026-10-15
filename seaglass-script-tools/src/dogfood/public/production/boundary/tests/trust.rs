use super::super::*;
use super::fixtures::*;

const PLACEHOLDER_TRUST_OWNER: &str = "required-before-promotion:trust-boundaries-owner";
const CONNECTOR_TRUST_SUBSTITUTION: &str = "docs/connector-readiness-matrix.md#trust-boundaries";
const OPTIONAL_EXPENSIVE_TRUST_SUBSTITUTION: &str =
    "evidence/final/optional-expensive-trust.md#data-flow-boundaries";

#[test]
fn accepts_complete_boundaries_fixture_without_promoting_profile() {
    let evidence: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/fixtures/public-production/complete-trust-boundaries-evidence.json"
    )))
    .expect("trust boundaries fixture");

    crate::dogfood_public_production_boundary::families::checks::validate_trust_boundaries_evidence(
        &evidence,
        crate::dogfood_public_production_boundary::families::model::READY_PASSING,
    )
    .expect("complete trust boundaries evidence");
}

#[test]
fn rejects_boundaries_missing_required_fields() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let mut evidence: serde_json::Value =
        serde_json::from_str(&trust_boundaries_evidence_json(PASSING_STATE))
            .expect("trust boundaries fixture");
    evidence
        .get_mut("trust_artifacts")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("authority_boundaries");

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_trust_boundaries_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("missing trust boundaries field");

    assert!(error
        .to_string()
        .contains("trust boundaries evidence mismatch: authority_boundaries"));
}

#[test]
fn rejects_stale_boundaries_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&trust_boundaries_evidence_json(PASSING_STATE))
            .expect("trust boundaries fixture");
    evidence["captured_at"] = serde_json::Value::String("2000-01-01T00:00:00Z".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_trust_boundaries_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("stale trust boundaries evidence");

    assert!(error
        .to_string()
        .contains("trust boundaries evidence mismatch: captured_at"));
}

#[test]
fn rejects_placeholder_boundaries_ready_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&trust_boundaries_evidence_json(PASSING_STATE))
            .expect("trust boundaries fixture");
    evidence["owner"] = serde_json::Value::String(PLACEHOLDER_TRUST_OWNER.to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_trust_boundaries_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("placeholder-bound trust boundaries evidence");

    assert!(error
        .to_string()
        .contains("trust boundaries evidence mismatch: owner"));
}

#[test]
fn rejects_non_boundaries_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&trust_boundaries_evidence_json(PASSING_STATE))
            .expect("trust boundaries fixture");
    evidence["environment"] = serde_json::Value::String("default-local".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_trust_boundaries_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("non-public trust boundaries evidence");

    assert!(error
        .to_string()
        .contains("trust boundaries evidence mismatch: environment"));
}

#[test]
fn rejects_boundaries_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&trust_boundaries_evidence_json(PASSING_STATE))
            .expect("trust boundaries fixture");
    evidence["trust_artifacts"]["data_flow_boundaries"] = serde_json::Value::String(
        "evidence/final/dogfood-trust.md#data-flow-boundaries".to_string(),
    );

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_trust_boundaries_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("dogfood trust boundaries substitution");

    assert!(error
        .to_string()
        .contains("trust boundaries evidence mismatch: data_flow_boundaries"));
}

#[test]
fn rejects_connector_boundaries_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&trust_boundaries_evidence_json(PASSING_STATE))
            .expect("trust boundaries fixture");
    evidence["trust_artifacts"]["data_flow_boundaries"] =
        serde_json::Value::String(CONNECTOR_TRUST_SUBSTITUTION.to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_trust_boundaries_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("connector trust boundaries substitution");

    assert!(error
        .to_string()
        .contains("trust boundaries evidence mismatch: data_flow_boundaries"));
}

#[test]
fn rejects_optional_expensive_boundaries_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&trust_boundaries_evidence_json(PASSING_STATE))
            .expect("trust boundaries fixture");
    evidence["trust_artifacts"]["data_flow_boundaries"] =
        serde_json::Value::String(OPTIONAL_EXPENSIVE_TRUST_SUBSTITUTION.to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_trust_boundaries_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("optional-expensive trust boundaries substitution");

    assert!(error
        .to_string()
        .contains("trust boundaries evidence mismatch: data_flow_boundaries"));
}

#[test]
fn accepts_boundaries_owner_intake_markers() {
    crate::dogfood_public_production_boundary::families::checks::validate_trust_boundaries_intake(
        trust_boundaries_intake_doc(),
    )
    .expect("trust boundaries owner intake markers");
}

#[test]
fn rejects_missing_boundaries_owner_intake_artifact() {
    let temp = fixture_repo();
    std::fs::remove_file(temp.path().join(TRUST_BOUNDARIES_INTAKE_DOC)).unwrap();

    let error = check(temp.path()).expect_err("missing trust boundaries owner intake artifact");

    assert!(error
        .to_string()
        .contains("missing public-production trust boundaries intake artifact"));
}

#[test]
fn rejects_sensitive_boundaries_material() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&trust_boundaries_evidence_json(PASSING_STATE))
            .expect("trust boundaries fixture");
    evidence["redaction_boundary"] =
        serde_json::Value::String("RAW_AUTHORITY_EXPORT=do-not-store".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_trust_boundaries_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("sensitive trust boundaries material");

    assert!(error
        .to_string()
        .contains("trust boundaries evidence mismatch: sensitive_trust_boundary_material"));
}

#[test]
fn rejects_sensitive_boundaries_owner_intake_material() {
    let sensitive = format!("{}\nRAW_IDP_CONFIG\n", trust_boundaries_intake_doc());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_trust_boundaries_intake(
            &sensitive,
        )
        .expect_err("sensitive trust boundaries owner intake material");

    assert!(error
        .to_string()
        .contains("trust boundaries intake contains forbidden marker"));
}
