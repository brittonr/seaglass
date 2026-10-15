use super::super::fixtures::*;

#[test]
fn accepts_complete_incident_fixture_without_promoting_profile() {
    let evidence: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/fixtures/public-production/complete-incident-ownership-evidence.json"
    )))
    .expect("incident ownership fixture");

    crate::dogfood_public_production_boundary::families::checks::validate_incident_ownership_evidence(
        &evidence,
        crate::dogfood_public_production_boundary::families::model::READY_PASSING,
    )
    .expect("complete incident ownership evidence");
}

#[test]
fn rejects_incident_missing_required_fields() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let mut evidence: serde_json::Value =
        serde_json::from_str(&incident_ownership_evidence_json(PASSING_STATE))
            .expect("incident ownership fixture");
    evidence
        .get_mut("incident_ownership_artifacts")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("incident_playbooks");

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_incident_ownership_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("missing incident ownership field");

    assert!(error
        .to_string()
        .contains("incident ownership evidence mismatch: incident_playbooks"));
}

#[test]
fn rejects_stale_incident_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&incident_ownership_evidence_json(PASSING_STATE))
            .expect("incident ownership fixture");
    evidence["captured_at"] = serde_json::Value::String("2000-01-01T00:00:00Z".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_incident_ownership_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("stale incident ownership evidence");

    assert!(error
        .to_string()
        .contains("incident ownership evidence mismatch: captured_at"));
}

#[test]
fn rejects_non_incident_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&incident_ownership_evidence_json(PASSING_STATE))
            .expect("incident ownership fixture");
    evidence["environment"] = serde_json::Value::String("default-local".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_incident_ownership_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("non-public incident ownership evidence");

    assert!(error
        .to_string()
        .contains("incident ownership evidence mismatch: environment"));
}

#[test]
fn rejects_incident_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&incident_ownership_evidence_json(PASSING_STATE))
            .expect("incident ownership fixture");
    evidence["incident_ownership_artifacts"]["on_call_routing"] =
        serde_json::Value::String("evidence/final/dogfood-incident.md#on-call-routing".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_incident_ownership_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("dogfood incident ownership substitution");

    assert!(error
        .to_string()
        .contains("incident ownership evidence mismatch: on_call_routing"));
}

#[test]
fn rejects_private_incident_material() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&incident_ownership_evidence_json(PASSING_STATE))
            .expect("incident ownership fixture");
    evidence["redaction_boundary"] =
        serde_json::Value::String("RAW_PAGER_ROTATION=do-not-store".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_incident_ownership_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("private incident ownership material");

    assert!(error
        .to_string()
        .contains("incident ownership evidence mismatch: private_incident_material"));
}

#[test]
fn accepts_complete_backup_restore_dr_fixture_without_promoting_profile() {
    let evidence: serde_json::Value = serde_json::from_str(include_str!(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/public-production/complete-backup-restore-disaster-recovery-evidence.json")
    ))
    .expect("backup restore dr fixture");

    crate::dogfood_public_production_boundary::families::checks::validate_backup_restore_dr_evidence(
        &evidence,
        crate::dogfood_public_production_boundary::families::model::READY_PASSING,
    )
    .expect("complete backup restore dr evidence");
}

#[test]
fn rejects_backup_restore_dr_missing_required_fields() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let mut evidence: serde_json::Value =
        serde_json::from_str(&backup_restore_dr_evidence_json(PASSING_STATE))
            .expect("backup restore dr fixture");
    evidence
        .get_mut("backup_restore_disaster_recovery_artifacts")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("restore_drills");

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_backup_restore_dr_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("missing backup restore dr field");

    assert!(error
        .to_string()
        .contains("backup/restore/DR evidence mismatch: restore_drills"));
}

#[test]
fn rejects_stale_backup_restore_dr_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&backup_restore_dr_evidence_json(PASSING_STATE))
            .expect("backup restore dr fixture");
    evidence["captured_at"] = serde_json::Value::String("2000-01-01T00:00:00Z".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_backup_restore_dr_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("stale backup restore dr evidence");

    assert!(error
        .to_string()
        .contains("backup/restore/DR evidence mismatch: captured_at"));
}

#[test]
fn rejects_non_backup_restore_dr_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&backup_restore_dr_evidence_json(PASSING_STATE))
            .expect("backup restore dr fixture");
    evidence["environment"] = serde_json::Value::String("default-local".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_backup_restore_dr_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("non-public backup restore dr evidence");

    assert!(error
        .to_string()
        .contains("backup/restore/DR evidence mismatch: environment"));
}

#[test]
fn rejects_backup_restore_dr_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&backup_restore_dr_evidence_json(PASSING_STATE))
            .expect("backup restore dr fixture");
    evidence["backup_restore_disaster_recovery_artifacts"]["backup_scope"] =
        serde_json::Value::String("evidence/final/dogfood-backup.md#backup-scope".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_backup_restore_dr_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("dogfood backup restore dr substitution");

    assert!(error
        .to_string()
        .contains("backup/restore/DR evidence mismatch: backup_scope"));
}

#[test]
fn rejects_sensitive_backup_restore_dr_material() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&backup_restore_dr_evidence_json(PASSING_STATE))
            .expect("backup restore dr fixture");
    evidence["redaction_boundary"] =
        serde_json::Value::String("RAW_BACKUP_LOCATION=do-not-store".to_string());

    let error =
        crate::dogfood_public_production_boundary::families::checks::validate_backup_restore_dr_evidence(
            &evidence,
            crate::dogfood_public_production_boundary::families::model::READY_PASSING,
        )
        .expect_err("sensitive backup restore dr material");

    assert!(error
        .to_string()
        .contains("backup/restore/DR evidence mismatch: sensitive_backup_restore_dr_material"));
}
