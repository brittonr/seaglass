pub(crate) const PROFILE_MANIFEST: &str = "docs/dogfood-readiness-profiles.json";
pub(crate) const CHECKLIST_JSON: &str = "docs/dogfood-public-production-readiness.json";
pub(crate) const CHECKLIST_DOC: &str = "docs/dogfood-public-production-readiness.md";
pub(crate) const PUBLIC_PRODUCTION_READINESS_PLAN_DOC: &str =
    "docs/public-production-readiness-plan.md";
pub(crate) const PUBLIC_PRODUCTION_READINESS_PLAN_NICKEL: &str =
    "docs/public-production-readiness-plan.ncl";
pub(crate) const RECEIPT_FIXTURE_JSON: &str =
    "docs/fixtures/public-production/complete-receipts.json";
pub(crate) const SUPPORT_POLICY_EVIDENCE_JSON: &str =
    "evidence/public-production/sla-support-policy/evidence.json";
pub(crate) const SUPPORT_POLICY_EVIDENCE_DOC: &str =
    "evidence/public-production/sla-support-policy/support-policy.md";
pub(crate) const DEPLOYMENT_TOPOLOGY_EVIDENCE_JSON: &str =
    "evidence/public-production/deployment-topology/evidence.json";
pub(crate) const DEPLOYMENT_TOPOLOGY_EVIDENCE_DOC: &str =
    "evidence/public-production/deployment-topology/topology.md";
pub(crate) const DEPLOYMENT_TOPOLOGY_INTAKE_DOC: &str =
    "evidence/public-production/deployment-topology/owner-intake.md";
pub(crate) const DEPLOYMENT_TOPOLOGY_INTAKE_NICKEL: &str =
    "evidence/public-production/deployment-topology/owner-intake.ncl";
pub(crate) const TRUST_BOUNDARIES_EVIDENCE_JSON: &str =
    "evidence/public-production/trust-boundaries/evidence.json";
pub(crate) const TRUST_BOUNDARIES_EVIDENCE_DOC: &str =
    "evidence/public-production/trust-boundaries/trust-boundaries.md";
pub(crate) const TRUST_BOUNDARIES_INTAKE_DOC: &str =
    "evidence/public-production/trust-boundaries/owner-intake.md";
pub(crate) const TRUST_BOUNDARIES_INTAKE_NICKEL: &str =
    "evidence/public-production/trust-boundaries/owner-intake.ncl";
pub(crate) const SECURITY_PRIVACY_EVIDENCE_JSON: &str =
    "evidence/public-production/security-privacy-review/evidence.json";
pub(crate) const SECURITY_PRIVACY_EVIDENCE_DOC: &str =
    "evidence/public-production/security-privacy-review/security-privacy-review.md";
pub(crate) const OBSERVABILITY_EVIDENCE_JSON: &str =
    "evidence/public-production/observability/evidence.json";
pub(crate) const OBSERVABILITY_EVIDENCE_DOC: &str =
    "evidence/public-production/observability/observability.md";
pub(crate) const INCIDENT_OWNERSHIP_EVIDENCE_JSON: &str =
    "evidence/public-production/incident-ownership/evidence.json";
pub(crate) const INCIDENT_OWNERSHIP_EVIDENCE_DOC: &str =
    "evidence/public-production/incident-ownership/incident-ownership.md";
pub(crate) const BACKUP_RESTORE_DR_EVIDENCE_JSON: &str =
    "evidence/public-production/backup-restore-disaster-recovery/evidence.json";
pub(crate) const BACKUP_RESTORE_DR_EVIDENCE_DOC: &str = "evidence/public-production/backup-restore-disaster-recovery/backup-restore-disaster-recovery.md";
pub(crate) const ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_JSON: &str =
    "evidence/public-production/rollback-upgrade-migrations/evidence.json";
pub(crate) const ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_DOC: &str =
    "evidence/public-production/rollback-upgrade-migrations/rollback-upgrade-migrations.md";
pub(crate) const CAPACITY_PERFORMANCE_LOAD_EVIDENCE_JSON: &str =
    "evidence/public-production/capacity-performance-load/evidence.json";
pub(crate) const CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC: &str =
    "evidence/public-production/capacity-performance-load/capacity-performance-load.md";
pub(crate) const RELEASE_CRITERIA_EVIDENCE_JSON: &str =
    "evidence/public-production/release-criteria/evidence.json";
pub(crate) const RELEASE_CRITERIA_EVIDENCE_DOC: &str =
    "evidence/public-production/release-criteria/release-criteria.md";
pub(crate) const CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_JSON: &str =
    "evidence/public-production/customer-support-handoff/evidence.json";
pub(crate) const CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_DOC: &str =
    "evidence/public-production/customer-support-handoff/customer-support-handoff.md";
pub(crate) const RELEASE_READINESS_DOC: &str = "docs/dogfood-release-readiness.md";
pub(crate) const SUPPORTED_SURFACE_DOC: &str = "docs/dogfood-supported-surface.md";
pub(crate) const RELEASE_CONNECTOR_SUPPORT_SCOPE_DOC: &str =
    "docs/release-connector-support-scope.md";
pub(crate) const RELEASE_RAIL_LAUNCHER: &str = "scripts/dogfood-release-readiness.sh";
pub(crate) const RELEASE_RAIL_SOURCE: &str =
    "seaglass-script-tools/src/dogfood/release/readiness.rs";
pub(crate) const THIS_GATE: &str = "scripts/check-dogfood-public-production-boundary.sh";
pub(crate) const SUCCESS_MESSAGE: &str =
    "dogfood public-production boundary ok: unsupported-fail-closed checklist";

pub(crate) const CHECKED_PATHS: &[&str] = &[
    PROFILE_MANIFEST,
    CHECKLIST_JSON,
    CHECKLIST_DOC,
    PUBLIC_PRODUCTION_READINESS_PLAN_DOC,
    PUBLIC_PRODUCTION_READINESS_PLAN_NICKEL,
    RECEIPT_FIXTURE_JSON,
    SUPPORT_POLICY_EVIDENCE_JSON,
    SUPPORT_POLICY_EVIDENCE_DOC,
    DEPLOYMENT_TOPOLOGY_EVIDENCE_JSON,
    DEPLOYMENT_TOPOLOGY_EVIDENCE_DOC,
    DEPLOYMENT_TOPOLOGY_INTAKE_DOC,
    DEPLOYMENT_TOPOLOGY_INTAKE_NICKEL,
    TRUST_BOUNDARIES_EVIDENCE_JSON,
    TRUST_BOUNDARIES_EVIDENCE_DOC,
    TRUST_BOUNDARIES_INTAKE_DOC,
    TRUST_BOUNDARIES_INTAKE_NICKEL,
    SECURITY_PRIVACY_EVIDENCE_JSON,
    SECURITY_PRIVACY_EVIDENCE_DOC,
    OBSERVABILITY_EVIDENCE_JSON,
    OBSERVABILITY_EVIDENCE_DOC,
    INCIDENT_OWNERSHIP_EVIDENCE_JSON,
    INCIDENT_OWNERSHIP_EVIDENCE_DOC,
    BACKUP_RESTORE_DR_EVIDENCE_JSON,
    BACKUP_RESTORE_DR_EVIDENCE_DOC,
    ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_JSON,
    ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_DOC,
    CAPACITY_PERFORMANCE_LOAD_EVIDENCE_JSON,
    CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC,
    RELEASE_CRITERIA_EVIDENCE_JSON,
    RELEASE_CRITERIA_EVIDENCE_DOC,
    CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_JSON,
    CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_DOC,
    RELEASE_READINESS_DOC,
    SUPPORTED_SURFACE_DOC,
    RELEASE_CONNECTOR_SUPPORT_SCOPE_DOC,
    RELEASE_RAIL_LAUNCHER,
    RELEASE_RAIL_SOURCE,
    THIS_GATE,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_include_sources() {
        assert!(CHECKED_PATHS.contains(&CHECKLIST_JSON));
        assert!(CHECKED_PATHS.contains(&PUBLIC_PRODUCTION_READINESS_PLAN_NICKEL));
        assert!(CHECKED_PATHS.contains(&THIS_GATE));
    }

    #[test]
    fn checked_are_repo_relative() {
        for path in CHECKED_PATHS {
            assert!(!path.starts_with('/'), "path must be repo-relative: {path}");
        }
    }
}
