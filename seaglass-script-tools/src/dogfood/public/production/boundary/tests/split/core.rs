use super::super::super::*;
use super::super::fixtures::*;

#[test]
fn accepts_profile_and_checklist() {
    let manifest: serde_json::Value =
        serde_json::from_str(&profile_manifest()).expect("profile manifest");
    let checklist: serde_json::Value = serde_json::from_str(&checklist_json()).expect("checklist");
    let public = &manifest["profiles"]["public-production"];

    let family_count =
        profile::validate(public, &checklist).expect("split profile/checklist validation");

    assert_eq!(family_count, REQUIRED_EVIDENCE_FAMILY_IDS.len());
}

#[test]
fn rejects_profile_and_checklist_overclaim() {
    let mut manifest: serde_json::Value =
        serde_json::from_str(&profile_manifest()).expect("profile manifest");
    let checklist: serde_json::Value = serde_json::from_str(&checklist_json()).expect("checklist");
    manifest["profiles"]["public-production"]["required_by_default"] =
        serde_json::Value::Bool(true);

    let error = profile::validate(&manifest["profiles"]["public-production"], &checklist)
        .expect_err("profile overclaim");

    assert!(matches!(error, Error::ProfileRequiredByDefault));
}

#[test]
fn accepts_release_view() {
    let checklist = serde_json::from_str(&checklist_json()).expect("checklist");
    let release_contract =
        "internal dogfood readiness only; not public production readiness".to_string();

    readiness::validate(&loaded::ViewInputs {
        readiness: "public production not public production readiness docs/dogfood-public-production-readiness.md dogfood-public-production-readiness.json release-connector-support-scope.md public-production-readiness-plan.md public-production-readiness-plan.ncl public-production` profile remains `unsupported-fail-closed` vm-app-matrix browser-matrix optional-expensive p2p-networking synthetic",
        support: "public production unsupported-fail-closed docs/dogfood-public-production-readiness.md dogfood-public-production-readiness.json release-connector-support-scope.md public-production-readiness-plan.md public-production-readiness-plan.ncl public-production` profile remains `unsupported-fail-closed` vm-app-matrix browser-matrix optional-expensive p2p-networking synthetic",
        release_connector_scope: release_connector_support_scope_doc(),
        readiness_plan_doc: &readiness_plan_doc(),
        readiness_plan_nickel: &readiness_plan_nickel(),
        release_contract: &release_contract,
        checklist_doc: "public production unsupported-fail-closed release-connector-support-scope.md public-production-readiness-plan.md public-production-readiness-plan.ncl vm-app-matrix browser-matrix optional-expensive p2p-networking synthetic necessary but not sufficient",
        checklist: &checklist,
    })
    .expect("split release-view validation");
}

#[test]
fn release_view_sources_build_typed_inputs_without_filesystem() {
    let checklist = serde_json::from_str(&checklist_json()).expect("checklist");
    let sources = valid_release_view_sources(
        "internal dogfood readiness only; not public production readiness".to_string(),
    );

    readiness::validate(&sources.as_inputs(&checklist))
        .expect("typed release-view sources validate");
}

#[test]
fn release_view_sources_reject_scope_overclaim_without_filesystem() {
    let checklist = serde_json::from_str(&checklist_json()).expect("checklist");
    let sources = valid_release_view_sources(
        "public production unsupported-fail-closed support ready".to_string(),
    );

    let error = readiness::validate(&sources.as_inputs(&checklist))
        .expect_err("typed release-view sources reject overclaim");

    assert!(matches!(error, Error::ReleaseRailScope));
}

#[test]
fn evidence_family_sources_build_typed_inputs_without_filesystem() {
    let sources = loaded::FamilySources {
        support_policy: serde_json::json!({"family_id": SUPPORT_POLICY_FAMILY_ID}),
        deployment_topology: serde_json::json!({"family_id": DEPLOYMENT_TOPOLOGY_FAMILY_ID}),
        deployment_topology_intake: "deployment intake".to_string(),
        trust_boundaries: serde_json::json!({"family_id": TRUST_BOUNDARIES_FAMILY_ID}),
        trust_boundaries_intake: "trust intake".to_string(),
        security_privacy: serde_json::json!({"family_id": SECURITY_PRIVACY_FAMILY_ID}),
        observability: serde_json::json!({"family_id": OBSERVABILITY_FAMILY_ID}),
        incident_ownership: serde_json::json!({"family_id": INCIDENT_OWNERSHIP_FAMILY_ID}),
        backup_restore_dr: serde_json::json!({"family_id": BACKUP_RESTORE_DR_FAMILY_ID}),
        rollback_upgrade_migrations: serde_json::json!({"family_id": ROLLBACK_UPGRADE_MIGRATIONS_FAMILY_ID}),
        capacity_performance_load: serde_json::json!({"family_id": CAPACITY_PERFORMANCE_LOAD_FAMILY_ID}),
        release_criteria: serde_json::json!({"family_id": RELEASE_CRITERIA_FAMILY_ID}),
        customer_support_handoff: serde_json::json!({"family_id": CUSTOMER_SUPPORT_HANDOFF_FAMILY_ID}),
    };

    let inputs = sources.as_inputs();

    assert_eq!(
        inputs.support_policy["family_id"].as_str(),
        Some(SUPPORT_POLICY_FAMILY_ID)
    );
    assert_eq!(inputs.deployment_topology_intake, "deployment intake");
    assert_eq!(inputs.trust_boundaries_intake, "trust intake");
}

#[test]
fn rejects_release_view_scope_overclaim() {
    let checklist = serde_json::from_str(&checklist_json()).expect("checklist");
    let release_contract = "public production unsupported-fail-closed support ready".to_string();

    let error = readiness::validate(&loaded::ViewInputs {
        readiness: "public production not public production readiness docs/dogfood-public-production-readiness.md dogfood-public-production-readiness.json release-connector-support-scope.md public-production-readiness-plan.md public-production-readiness-plan.ncl public-production` profile remains `unsupported-fail-closed` vm-app-matrix browser-matrix optional-expensive p2p-networking synthetic",
        support: "public production unsupported-fail-closed docs/dogfood-public-production-readiness.md dogfood-public-production-readiness.json release-connector-support-scope.md public-production-readiness-plan.md public-production-readiness-plan.ncl public-production` profile remains `unsupported-fail-closed` vm-app-matrix browser-matrix optional-expensive p2p-networking synthetic",
        release_connector_scope: release_connector_support_scope_doc(),
        readiness_plan_doc: &readiness_plan_doc(),
        readiness_plan_nickel: &readiness_plan_nickel(),
        release_contract: &release_contract,
        checklist_doc: "public production unsupported-fail-closed release-connector-support-scope.md public-production-readiness-plan.md public-production-readiness-plan.ncl vm-app-matrix browser-matrix optional-expensive p2p-networking synthetic necessary but not sufficient",
        checklist: &checklist,
    })
    .expect_err("release scope overclaim");

    assert!(matches!(error, Error::ReleaseRailScope));
}

#[test]
fn accepts_evidence_family() {
    let policy_payload = json_value(support_policy_evidence_json());
    let deployment_topology = json_value(deployment_topology_evidence_json(PARTIAL_STATE));
    let trust_boundaries = json_value(trust_boundaries_evidence_json(PARTIAL_STATE));
    let security_privacy = json_value(security_privacy_evidence_json(PARTIAL_STATE));
    let observability = json_value(observability_evidence_json(PARTIAL_STATE));
    let incident_ownership = json_value(incident_ownership_evidence_json(PARTIAL_STATE));
    let backup_restore_dr = json_value(backup_restore_dr_evidence_json(PARTIAL_STATE));
    let rollback_upgrade_migrations =
        json_value(rollback_upgrade_migrations_evidence_json(PARTIAL_STATE));
    let performance_payload = json_value(capacity_performance_load_evidence_json(PARTIAL_STATE));
    let release_criteria = json_value(release_criteria_evidence_json(PARTIAL_STATE));
    let handoff_payload = json_value(customer_support_handoff_evidence_json(PARTIAL_STATE));

    families::validate(&loaded::FamilyInputs {
        support_policy: &policy_payload,
        deployment_topology: &deployment_topology,
        deployment_topology_intake: deployment_topology_intake_doc(),
        trust_boundaries: &trust_boundaries,
        trust_boundaries_intake: trust_boundaries_intake_doc(),
        security_privacy: &security_privacy,
        observability: &observability,
        incident_ownership: &incident_ownership,
        backup_restore_dr: &backup_restore_dr,
        rollback_upgrade_migrations: &rollback_upgrade_migrations,
        capacity_performance_load: &performance_payload,
        release_criteria: &release_criteria,
        customer_support_handoff: &handoff_payload,
    })
    .expect("split evidence-family validation");

    assert_eq!(
        policy_payload["family_id"].as_str(),
        Some(SUPPORT_POLICY_FAMILY_ID)
    );
    assert_eq!(
        release_criteria["family_status"].as_str(),
        Some("not-ready")
    );
}

#[test]
fn rejects_evidence_family_ready_overclaim() {
    let policy_payload = json_value(support_policy_evidence_json());
    let deployment_topology = json_value(deployment_topology_evidence_json(PARTIAL_STATE));
    let trust_boundaries = json_value(trust_boundaries_evidence_json(PARTIAL_STATE));
    let security_privacy = json_value(security_privacy_evidence_json(PARTIAL_STATE));
    let observability = json_value(observability_evidence_json(PARTIAL_STATE));
    let incident_ownership = json_value(incident_ownership_evidence_json(PARTIAL_STATE));
    let backup_restore_dr = json_value(backup_restore_dr_evidence_json(PARTIAL_STATE));
    let rollback_upgrade_migrations =
        json_value(rollback_upgrade_migrations_evidence_json(PARTIAL_STATE));
    let performance_payload = json_value(capacity_performance_load_evidence_json(PARTIAL_STATE));
    let release_criteria = json_value(release_criteria_evidence_json(COMPLETE_STATE));
    let handoff_payload = json_value(customer_support_handoff_evidence_json(PARTIAL_STATE));

    let error = families::validate(&loaded::FamilyInputs {
        support_policy: &policy_payload,
        deployment_topology: &deployment_topology,
        deployment_topology_intake: deployment_topology_intake_doc(),
        trust_boundaries: &trust_boundaries,
        trust_boundaries_intake: trust_boundaries_intake_doc(),
        security_privacy: &security_privacy,
        observability: &observability,
        incident_ownership: &incident_ownership,
        backup_restore_dr: &backup_restore_dr,
        rollback_upgrade_migrations: &rollback_upgrade_migrations,
        capacity_performance_load: &performance_payload,
        release_criteria: &release_criteria,
        customer_support_handoff: &handoff_payload,
    })
    .expect_err("release criteria overclaim");

    assert!(error.to_string().contains("release criteria"));
    assert!(error.to_string().contains("family_status"));
}

#[test]
fn rejects_missing_readiness_plan_artifact() {
    let temp = fixture_repo();
    std::fs::remove_file(temp.path().join(PUBLIC_PRODUCTION_READINESS_PLAN_NICKEL)).unwrap();

    let error = check(temp.path()).expect_err("missing readiness plan ncl");

    assert!(error
        .to_string()
        .contains("missing public-production readiness plan artifact"));
}

#[test]
fn rejects_readiness_plan_overclaim() {
    let overclaimed = format!("{}\nproduction_supported=true\n", readiness_plan_doc());

    let error = readiness::plan(&overclaimed).expect_err("readiness plan overclaim");

    assert!(error
        .to_string()
        .contains("contains forbidden marker: production_supported=true"));
}
