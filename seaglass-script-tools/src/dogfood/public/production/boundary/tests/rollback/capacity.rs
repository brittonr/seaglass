use super::super::fixtures::*;

#[test]
fn accepts_complete_upgrade_migrations_fixture_without_promoting_profile() {
    let evidence: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/fixtures/public-production/complete-rollback-upgrade-migrations-evidence.json"
    )))
    .expect("rollback upgrade migrations fixture");

    crate::dogfood_public_production_boundary::families::checks::validate_rollback_upgrade_migrations_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect("complete rollback upgrade migrations evidence");
}

#[test]
fn rejects_upgrade_migrations_missing_required_fields() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&rollback_upgrade_migrations_evidence_json(PASSING_STATE))
            .expect("rollback upgrade migrations fixture");
    evidence
        .get_mut("rollback_upgrade_migrations_artifacts")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("migration_rehearsal_evidence");

    let error = crate::dogfood_public_production_boundary::families::checks::validate_rollback_upgrade_migrations_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("missing rollback upgrade migrations field");

    assert!(error
        .to_string()
        .contains("rollback/upgrade/migration evidence mismatch: migration_rehearsal_evidence"));
}

#[test]
fn rejects_stale_upgrade_migrations_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&rollback_upgrade_migrations_evidence_json(PASSING_STATE))
            .expect("rollback upgrade migrations fixture");
    evidence["captured_at"] = serde_json::Value::String("2000-01-01T00:00:00Z".to_string());

    let error = crate::dogfood_public_production_boundary::families::checks::validate_rollback_upgrade_migrations_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("stale rollback upgrade migrations evidence");

    assert!(error
        .to_string()
        .contains("rollback/upgrade/migration evidence mismatch: captured_at"));
}

#[test]
fn rejects_non_upgrade_migrations_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&rollback_upgrade_migrations_evidence_json(PASSING_STATE))
            .expect("rollback upgrade migrations fixture");
    evidence["environment"] = serde_json::Value::String("default-local".to_string());

    let error = crate::dogfood_public_production_boundary::families::checks::validate_rollback_upgrade_migrations_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("non-public rollback upgrade migrations evidence");

    assert!(error
        .to_string()
        .contains("rollback/upgrade/migration evidence mismatch: environment"));
}

#[test]
fn rejects_upgrade_migrations_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&rollback_upgrade_migrations_evidence_json(PASSING_STATE))
            .expect("rollback upgrade migrations fixture");
    evidence["rollback_upgrade_migrations_artifacts"]["rollback_plans"] =
        serde_json::Value::String("evidence/final/dogfood-migration.md#rollback-plans".to_string());

    let error = crate::dogfood_public_production_boundary::families::checks::validate_rollback_upgrade_migrations_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("dogfood rollback upgrade migrations substitution");

    assert!(error
        .to_string()
        .contains("rollback/upgrade/migration evidence mismatch: rollback_plans"));
}

#[test]
fn rejects_sensitive_upgrade_migrations_material() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&rollback_upgrade_migrations_evidence_json(PASSING_STATE))
            .expect("rollback upgrade migrations fixture");
    evidence["redaction_boundary"] =
        serde_json::Value::String("RAW_MIGRATION_LOG=do-not-store".to_string());

    let error = crate::dogfood_public_production_boundary::families::checks::validate_rollback_upgrade_migrations_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("sensitive rollback upgrade migrations material");

    assert!(error.to_string().contains(
        "rollback/upgrade/migration evidence mismatch: sensitive_rollback_upgrade_migration_material"
    ));
}

#[test]
fn accepts_complete_performance_load_fixture_without_promoting_profile() {
    let evidence: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/fixtures/public-production/complete-capacity-performance-load-evidence.json"
    )))
    .expect("capacity performance load fixture");

    crate::dogfood_public_production_boundary::families::checks::validate_capacity_performance_load_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect("complete capacity performance load evidence");
}

#[test]
fn rejects_performance_load_missing_required_fields() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&capacity_performance_load_evidence_json(PASSING_STATE))
            .expect("capacity performance load fixture");
    evidence
        .get_mut("capacity_performance_load_artifacts")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap()
        .remove("saturation_behavior");

    let error = crate::dogfood_public_production_boundary::families::checks::validate_capacity_performance_load_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("missing capacity performance load field");

    assert!(error
        .to_string()
        .contains("capacity/performance/load evidence mismatch: saturation_behavior"));
}

#[test]
fn rejects_stale_performance_load_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&capacity_performance_load_evidence_json(PASSING_STATE))
            .expect("capacity performance load fixture");
    evidence["captured_at"] = serde_json::Value::String("2000-01-01T00:00:00Z".to_string());

    let error = crate::dogfood_public_production_boundary::families::checks::validate_capacity_performance_load_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("stale capacity performance load evidence");

    assert!(error
        .to_string()
        .contains("capacity/performance/load evidence mismatch: captured_at"));
}

#[test]
fn rejects_non_performance_load_evidence() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&capacity_performance_load_evidence_json(PASSING_STATE))
            .expect("capacity performance load fixture");
    evidence["environment"] = serde_json::Value::String("default-local".to_string());

    let error = crate::dogfood_public_production_boundary::families::checks::validate_capacity_performance_load_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("non-public capacity performance load evidence");

    assert!(error
        .to_string()
        .contains("capacity/performance/load evidence mismatch: environment"));
}

#[test]
fn rejects_performance_load_substitution() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&capacity_performance_load_evidence_json(PASSING_STATE))
            .expect("capacity performance load fixture");
    evidence["capacity_performance_load_artifacts"]["capacity_model"] =
        serde_json::Value::String("evidence/final/dogfood-load.md#capacity-model".to_string());

    let error = crate::dogfood_public_production_boundary::families::checks::validate_capacity_performance_load_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("dogfood capacity performance load substitution");

    assert!(error
        .to_string()
        .contains("capacity/performance/load evidence mismatch: capacity_model"));
}

#[test]
fn rejects_sensitive_performance_load_material() {
    let mut evidence: serde_json::Value =
        serde_json::from_str(&capacity_performance_load_evidence_json(PASSING_STATE))
            .expect("capacity performance load fixture");
    evidence["redaction_boundary"] =
        serde_json::Value::String("RAW_LOAD_LOG=do-not-store".to_string());

    let error = crate::dogfood_public_production_boundary::families::checks::validate_capacity_performance_load_evidence(&evidence, crate::dogfood_public_production_boundary::families::model::READY_PASSING)
        .expect_err("sensitive capacity performance load material");

    assert!(error.to_string().contains(
        "capacity/performance/load evidence mismatch: sensitive_capacity_performance_load_material"
    ));
}
