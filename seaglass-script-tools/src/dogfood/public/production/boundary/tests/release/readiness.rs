use super::super::super::*;
use super::super::fixtures::*;

#[test]
fn accepts_complete_criteria_evidence() {
    let evidence: serde_json::Value =
        serde_json::from_str(&release_criteria_evidence_json(PASSING_STATE))
            .expect("release criteria fixture");

    crate::dogfood_public_production_boundary::families::checks::validate_release_criteria_evidence(
        &evidence,
        crate::dogfood_public_production_boundary::families::model::READY_PASSING,
    )
    .expect("complete release criteria evidence");
}

#[test]
fn rejects_missing_criteria_artifact() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let mut evidence: serde_json::Value =
        serde_json::from_str(&release_criteria_evidence_json(PASSING_STATE))
            .expect("release criteria fixture");
    evidence
        .get_mut("release_artifacts")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("go_no_go_criteria");

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_release_criteria_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("missing release criteria artifact");

    assert!(error
        .to_string()
        .contains("release criteria evidence mismatch: go_no_go_criteria"));
}

#[test]
fn rejects_criteria_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&release_criteria_evidence_json(PASSING_STATE))
            .expect("release criteria fixture");
    evidence["release_artifacts"]["go_no_go_criteria"] =
        serde_json::Value::String("evidence/final/dogfood-release.md#go-no-go".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_release_criteria_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("dogfood release criteria substitution");

    assert!(error
        .to_string()
        .contains("release criteria evidence mismatch: go_no_go_criteria"));
}

#[test]
fn rejects_sensitive_criteria_material() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&release_criteria_evidence_json(PASSING_STATE))
            .expect("release criteria fixture");
    evidence["redaction_boundary"] =
        serde_json::Value::String("RAW_SIGNOFF=do-not-store".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_release_criteria_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("sensitive release criteria material");

    assert!(error
        .to_string()
        .contains("release criteria evidence mismatch: sensitive_release_criteria_material"));
}

#[test]
fn accepts_complete_customer_support_handoff_evidence() {
    let evidence: serde_json::Value =
        serde_json::from_str(&customer_support_handoff_evidence_json(PASSING_STATE))
            .expect("customer support handoff fixture");

    crate::dogfood_public_production_boundary::families::checks::validate_customer_support_handoff_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect("complete customer support handoff evidence");
}

#[test]
fn rejects_missing_customer_support_handoff_artifact() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&customer_support_handoff_evidence_json(PASSING_STATE))
            .expect("customer support handoff fixture");
    evidence
        .get_mut("customer_support_handoff_artifacts")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("support_routing");

    let error = crate::dogfood_public_production_boundary::families::checks::validate_customer_support_handoff_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("missing customer support handoff artifact");

    assert!(error
        .to_string()
        .contains("customer support handoff evidence mismatch: support_routing"));
}

#[test]
fn rejects_support_bundle_customer_support_handoff_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&customer_support_handoff_evidence_json(PASSING_STATE))
            .expect("customer support handoff fixture");
    evidence["customer_support_handoff_artifacts"]["handoff_materials"] = serde_json::Value::String(
        "evidence/support-bundles/customer-handoff.md#materials".to_string(),
    );

    let error = crate::dogfood_public_production_boundary::families::checks::validate_customer_support_handoff_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("support bundle customer support handoff substitution");

    assert!(error
        .to_string()
        .contains("customer support handoff evidence mismatch: handoff_materials"));
}

#[test]
fn rejects_sensitive_customer_support_handoff_material() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&customer_support_handoff_evidence_json(PASSING_STATE))
            .expect("customer support handoff fixture");
    evidence["redaction_boundary"] =
        serde_json::Value::String("PRIVATE_SUPPORT_CONTACT=do-not-store".to_string());

    let error = crate::dogfood_public_production_boundary::families::checks::validate_customer_support_handoff_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("sensitive customer support handoff material");

    assert!(error.to_string().contains(
        "customer support handoff evidence mismatch: sensitive_customer_support_handoff_material"
    ));
}

#[test]
fn rejects_missing_non_promotion_context() {
    let temp = fixture_repo();
    for path in [RELEASE_READINESS_DOC, SUPPORTED_SURFACE_DOC, CHECKLIST_DOC] {
        let path = temp.path().join(path);
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace(" synthetic", "");
        std::fs::write(path, text).unwrap();
    }

    let error = check(temp.path()).expect_err("missing non-promotion");

    assert!(error
        .to_string()
        .contains("non-promotion context for synthetic"));
}

#[test]
fn rejects_rail_without_scope_guard() {
    let temp = fixture_repo();
    std::fs::write(
        temp.path().join(RELEASE_RAIL_SOURCE),
        "const SUMMARY_SCOPE: &str = \"internal dogfood readiness only\"; public production unsupported-fail-closed\n",
    )
    .unwrap();

    let error = check(temp.path()).expect_err("scope guard");

    assert!(error
        .to_string()
        .contains("summary scope must not imply production"));
}

#[test]
fn accepts_connector_support_scope_markers() {
    readiness::release_scope(release_connector_support_scope_doc())
        .expect("release connector support scope markers");
}

#[test]
fn rejects_missing_connector_support_scope_doc() {
    let temp = fixture_repo();
    std::fs::remove_file(temp.path().join(RELEASE_CONNECTOR_SUPPORT_SCOPE_DOC)).unwrap();

    let error = check(temp.path()).expect_err("missing connector scope doc");

    assert!(error
        .to_string()
        .contains("missing release connector support scope doc"));
}

#[test]
fn rejects_connector_support_scope_overclaim() {
    let overclaimed = format!(
        "{}\npublic production ready default live access enabled\n",
        release_connector_support_scope_doc()
    );

    let error = readiness::release_scope(&overclaimed)
        .expect_err("release connector support scope overclaim");

    assert!(error
        .to_string()
        .contains("contains forbidden marker: public production ready"));
}

#[test]
fn accepts_plan_markers() {
    readiness::plan(&readiness_plan_doc()).expect("public-production readiness plan markers");
}
