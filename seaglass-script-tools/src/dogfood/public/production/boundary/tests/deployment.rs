use super::super::*;
use super::fixtures::*;

const PLACEHOLDER_DEPLOYMENT_OWNER: &str = "required-before-promotion:deployment-topology-owner";
const CONNECTOR_TOPOLOGY_SUBSTITUTION: &str =
    "docs/connector-readiness-matrix.md#deployment-topology";
const OPTIONAL_EXPENSIVE_TOPOLOGY_SUBSTITUTION: &str =
    "evidence/final/optional-expensive-topology.md#production-topology";
const STAGING_ENVIRONMENT: &str = "staging";

#[test]
fn accepts_complete_topology_fixture_without_promoting_profile() {
    let evidence: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/fixtures/public-production/complete-deployment-topology-evidence.json"
    )))
    .expect("deployment topology fixture");

    crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
        &evidence,
        crate::dogfood_public_production_boundary::families::model::READY_PASSING,
    )
    .expect("complete deployment topology evidence");
}

#[test]
fn rejects_topology_missing_required_fields() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence
        .get_mut("topology_artifacts")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("production_domains");

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("missing deployment topology field");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: production_domains"));
}

#[test]
fn rejects_stale_topology_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence["captured_at"] = serde_json::Value::String("2000-01-01T00:00:00Z".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("stale deployment topology evidence");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: captured_at"));
}

#[test]
fn rejects_ready_topology_missing_review_status() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence.as_object_mut().unwrap().remove("review_status");

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("missing deployment topology review status");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: review_status"));
}

#[test]
fn rejects_ready_topology_placeholder_review_status() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence["review_status"] = serde_json::Value::String(
        "required-before-promotion: missing reviewed topology signoff".to_string(),
    );

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("placeholder deployment topology review status");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: review_status"));
}

#[test]
fn rejects_ready_topology_missing_reviewed_artifact_hashes() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence
        .as_object_mut()
        .unwrap()
        .remove("reviewed_artifact_hashes");

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("missing deployment topology reviewed artifact hashes");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: reviewed_artifact_hashes"));
}

#[test]
fn rejects_ready_topology_placeholder_target_revision_freshness() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence["target_revision_freshness"] = serde_json::Value::String(
        "required-before-promotion: missing target revision freshness review".to_string(),
    );

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("placeholder deployment topology target revision freshness");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: target_revision_freshness"));
}

#[test]
fn rejects_placeholder_topology_ready_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence["owner"] = serde_json::Value::String(PLACEHOLDER_DEPLOYMENT_OWNER.to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("placeholder-bound deployment topology evidence");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: owner"));
}

#[test]
fn rejects_staging_topology_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence["environment"] = serde_json::Value::String(STAGING_ENVIRONMENT.to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("staging deployment topology evidence");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: environment"));
}

#[test]
fn rejects_non_topology_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence["environment"] = serde_json::Value::String("default-local".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("non-public deployment topology evidence");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: environment"));
}

#[test]
fn rejects_topology_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence["topology_artifacts"]["production_topology"] = serde_json::Value::String(
        "evidence/final/dogfood-topology.md#production-topology".to_string(),
    );

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("dogfood topology substitution");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: production_topology"));
}

#[test]
fn rejects_connector_topology_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence["topology_artifacts"]["production_topology"] =
        serde_json::Value::String(CONNECTOR_TOPOLOGY_SUBSTITUTION.to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("connector topology substitution");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: production_topology"));
}

#[test]
fn rejects_optional_expensive_topology_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence["topology_artifacts"]["production_topology"] =
        serde_json::Value::String(OPTIONAL_EXPENSIVE_TOPOLOGY_SUBSTITUTION.to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("optional-expensive topology substitution");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: production_topology"));
}

#[test]
fn accepts_topology_owner_intake_markers() {
    crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_intake(
        deployment_topology_intake_doc(),
    )
    .expect("deployment topology owner intake markers");
}

#[test]
fn rejects_missing_topology_owner_intake_artifact() {
    let temp = fixture_repo();
    std::fs::remove_file(temp.path().join(DEPLOYMENT_TOPOLOGY_INTAKE_DOC)).unwrap();

    let error = check(temp.path()).expect_err("missing deployment topology owner intake artifact");

    assert!(error
        .to_string()
        .contains("missing public-production deployment topology intake artifact"));
}

#[test]
fn rejects_sensitive_topology_material() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&deployment_topology_evidence_json(PASSING_STATE))
            .expect("deployment topology fixture");
    evidence["redaction_boundary"] =
        serde_json::Value::String("RAW_TOPOLOGY=do-not-store".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("sensitive deployment topology material");

    assert!(error
        .to_string()
        .contains("deployment topology evidence mismatch: sensitive_deployment_topology_material"));
}

#[test]
fn rejects_sensitive_topology_owner_intake_material() {
    let sensitive = format!("{}\nBEGIN PRIVATE KEY\n", deployment_topology_intake_doc());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_deployment_topology_intake(
            &sensitive,
        )
        .expect_err("sensitive deployment topology owner intake material");

    assert!(error
        .to_string()
        .contains("deployment topology intake contains forbidden marker"));
}
