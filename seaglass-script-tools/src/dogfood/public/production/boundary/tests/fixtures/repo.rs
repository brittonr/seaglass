use super::super::super::*;
use super::*;

const CHECKLIST_DOC_TEXT: &str = "public production unsupported-fail-closed release-connector-support-scope.md public-production-readiness-plan.md public-production-readiness-plan.ncl vm-app-matrix browser-matrix optional-expensive p2p-networking synthetic necessary but not sufficient\n";
const SUPPORT_POLICY_DOC_TEXT: &str = "public production unsupported-fail-closed support hours escalation ownership customer release criteria customer-support handoff necessary but not sufficient\n";
const DEPLOYMENT_DOC_TEXT: &str = "public production unsupported-fail-closed deployment topology domains TLS certificate renewal environment separation deployment ownership rollback context necessary but not sufficient\n";
const TRUST_DOC_TEXT: &str = "public production unsupported-fail-closed data-flow boundaries authority boundaries identity authorization third-party service assumptions rollback context necessary but not sufficient\n";
const SECURITY_DOC_TEXT: &str = "public production unsupported-fail-closed threat model secret handling data retention privacy dependency advisory vulnerability response redaction boundary necessary but not sufficient\n";
const OBSERVABILITY_DOC_TEXT: &str = "public production unsupported-fail-closed log coverage metric coverage trace coverage alert thresholds dashboard ownership customer-impact reporting redaction boundary necessary but not sufficient\n";
const INCIDENT_DOC_TEXT: &str = "public production unsupported-fail-closed on-call routing incident playbooks escalation ownership severity definitions response drills redaction boundary necessary but not sufficient\n";
const BACKUP_DOC_TEXT: &str = "public production unsupported-fail-closed backup scope restore drills recovery-point objectives recovery-time objectives disaster-recovery ownership redaction boundary necessary but not sufficient\n";
const ROLLBACK_DOC_TEXT: &str = "public production unsupported-fail-closed rollback plans upgrade compatibility migration rehearsal evidence failure-mode coverage redaction boundary necessary but not sufficient\n";
const CAPACITY_DOC_TEXT: &str = "public production unsupported-fail-closed capacity model load performance targets saturation behavior resource cost limits failure criteria redaction boundary necessary but not sufficient\n";
const RELEASE_CRITERIA_DOC_TEXT: &str = "public production unsupported-fail-closed release checklist go/no-go criteria acceptance signoff monitoring window redaction boundary rollback context necessary but not sufficient\n";
const HANDOFF_DOC_TEXT: &str = "public production unsupported-fail-closed known issues support routing escalation contacts handoff materials redaction boundary rollback context necessary but not sufficient\n";
const READINESS_DOC_TEXT: &str = "public production not public production readiness docs/dogfood-public-production-readiness.md dogfood-public-production-readiness.json release-connector-support-scope.md public-production-readiness-plan.md public-production-readiness-plan.ncl public-production` profile remains `unsupported-fail-closed` vm-app-matrix browser-matrix optional-expensive p2p-networking synthetic\n";
const SUPPORTED_SURFACE_DOC_TEXT: &str = "public production unsupported-fail-closed docs/dogfood-public-production-readiness.md dogfood-public-production-readiness.json release-connector-support-scope.md public-production-readiness-plan.md public-production-readiness-plan.ncl public-production` profile remains `unsupported-fail-closed` vm-app-matrix browser-matrix optional-expensive p2p-networking synthetic\n";
const LAUNCHER_TEXT: &str =
    "#!/usr/bin/env bash\n# compatibility launcher for public production boundary\n";
const RAIL_SOURCE_TEXT: &str = "const SUMMARY_SCOPE: &str = \"internal dogfood readiness only; not public production readiness\";\n";

pub(crate) fn fixture_repo() -> tempfile::TempDir {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();

    write_profile_files(root);
    write_evidence_group_a(root);
    write_evidence_group_b(root);
    write_release_files(root);

    temp
}

fn write_profile_files(root: &std::path::Path) {
    debug_assert!(!root.as_os_str().is_empty());
    write_file(root, PROFILE_MANIFEST, profile_manifest());
    write_file(root, CHECKLIST_JSON, checklist_json());
    write_file(root, CHECKLIST_DOC, CHECKLIST_DOC_TEXT);
}

fn write_evidence_group_a(root: &std::path::Path) {
    debug_assert!(!root.as_os_str().is_empty());
    write_file(root, SUPPORT_POLICY_EVIDENCE_DOC, SUPPORT_POLICY_DOC_TEXT);
    write_file(
        root,
        SUPPORT_POLICY_EVIDENCE_JSON,
        support_policy_evidence_json(),
    );
    write_file(root, DEPLOYMENT_TOPOLOGY_EVIDENCE_DOC, DEPLOYMENT_DOC_TEXT);
    write_file(
        root,
        DEPLOYMENT_TOPOLOGY_EVIDENCE_JSON,
        deployment_topology_evidence_json(PARTIAL_STATE),
    );
    write_file(
        root,
        DEPLOYMENT_TOPOLOGY_INTAKE_DOC,
        deployment_topology_intake_doc(),
    );
    write_file(
        root,
        DEPLOYMENT_TOPOLOGY_INTAKE_NICKEL,
        deployment_topology_intake_doc(),
    );
    write_file(root, TRUST_BOUNDARIES_EVIDENCE_DOC, TRUST_DOC_TEXT);
    write_file(
        root,
        TRUST_BOUNDARIES_EVIDENCE_JSON,
        trust_boundaries_evidence_json(PARTIAL_STATE),
    );
    write_file(
        root,
        TRUST_BOUNDARIES_INTAKE_DOC,
        trust_boundaries_intake_doc(),
    );
    write_file(
        root,
        TRUST_BOUNDARIES_INTAKE_NICKEL,
        trust_boundaries_intake_doc(),
    );
}

fn write_evidence_group_b(root: &std::path::Path) {
    debug_assert!(!root.as_os_str().is_empty());
    write_file(root, SECURITY_PRIVACY_EVIDENCE_DOC, SECURITY_DOC_TEXT);
    write_file(
        root,
        SECURITY_PRIVACY_EVIDENCE_JSON,
        security_privacy_evidence_json(PARTIAL_STATE),
    );
    write_file(root, OBSERVABILITY_EVIDENCE_DOC, OBSERVABILITY_DOC_TEXT);
    write_file(
        root,
        OBSERVABILITY_EVIDENCE_JSON,
        observability_evidence_json(PARTIAL_STATE),
    );
    write_file(root, INCIDENT_OWNERSHIP_EVIDENCE_DOC, INCIDENT_DOC_TEXT);
    write_file(
        root,
        INCIDENT_OWNERSHIP_EVIDENCE_JSON,
        incident_ownership_evidence_json(PARTIAL_STATE),
    );
    write_file(root, BACKUP_RESTORE_DR_EVIDENCE_DOC, BACKUP_DOC_TEXT);
    write_file(
        root,
        BACKUP_RESTORE_DR_EVIDENCE_JSON,
        backup_restore_dr_evidence_json(PARTIAL_STATE),
    );
    write_file(
        root,
        ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_DOC,
        ROLLBACK_DOC_TEXT,
    );
    write_file(
        root,
        ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_JSON,
        rollback_upgrade_migrations_evidence_json(PARTIAL_STATE),
    );
}

fn write_release_files(root: &std::path::Path) {
    debug_assert!(!root.as_os_str().is_empty());
    write_file(
        root,
        CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC,
        CAPACITY_DOC_TEXT,
    );
    write_file(
        root,
        CAPACITY_PERFORMANCE_LOAD_EVIDENCE_JSON,
        capacity_performance_load_evidence_json(PARTIAL_STATE),
    );
    write_file(
        root,
        RELEASE_CRITERIA_EVIDENCE_DOC,
        RELEASE_CRITERIA_DOC_TEXT,
    );
    write_file(
        root,
        RELEASE_CRITERIA_EVIDENCE_JSON,
        release_criteria_evidence_json(PARTIAL_STATE),
    );
    write_file(
        root,
        CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_DOC,
        HANDOFF_DOC_TEXT,
    );
    write_file(
        root,
        CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_JSON,
        customer_support_handoff_evidence_json(PARTIAL_STATE),
    );
    write_file(root, RELEASE_READINESS_DOC, READINESS_DOC_TEXT);
    write_file(root, SUPPORTED_SURFACE_DOC, SUPPORTED_SURFACE_DOC_TEXT);
    write_file(
        root,
        RELEASE_CONNECTOR_SUPPORT_SCOPE_DOC,
        release_connector_support_scope_doc(),
    );
    write_file(
        root,
        PUBLIC_PRODUCTION_READINESS_PLAN_DOC,
        readiness_plan_doc(),
    );
    write_file(
        root,
        PUBLIC_PRODUCTION_READINESS_PLAN_NICKEL,
        readiness_plan_nickel(),
    );
    write_file(root, RELEASE_RAIL_LAUNCHER, LAUNCHER_TEXT);
    write_file(root, RELEASE_RAIL_SOURCE, RAIL_SOURCE_TEXT);
}
