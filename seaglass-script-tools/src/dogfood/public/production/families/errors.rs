pub(super) fn deployment_topology_evidence_error(field: &'static str) -> super::super::Error {
    super::super::Error::DeploymentTopologyEvidenceField { field }
}

pub(super) fn trust_boundaries_evidence_error(field: &'static str) -> super::super::Error {
    super::super::Error::TrustBoundariesEvidenceField { field }
}

pub(super) fn security_privacy_evidence_error(field: &'static str) -> super::super::Error {
    super::super::Error::SecurityPrivacyEvidenceField { field }
}

pub(super) fn observability_evidence_error(field: &'static str) -> super::super::Error {
    super::super::Error::ObservabilityEvidenceField { field }
}

pub(super) fn incident_ownership_evidence_error(field: &'static str) -> super::super::Error {
    super::super::Error::IncidentOwnershipEvidenceField { field }
}

pub(super) fn backup_restore_dr_evidence_error(field: &'static str) -> super::super::Error {
    super::super::Error::BackupRestoreDrEvidenceField { field }
}

pub(super) fn rollback_upgrade_migrations_evidence_error(
    field: &'static str,
) -> super::super::Error {
    super::super::Error::RollbackUpgradeMigrationsEvidenceField { field }
}

pub(super) fn capacity_performance_load_evidence_error(field: &'static str) -> super::super::Error {
    super::super::Error::CapacityPerformanceLoadEvidenceField { field }
}

pub(super) fn release_criteria_evidence_error(field: &'static str) -> super::super::Error {
    super::super::Error::ReleaseCriteriaEvidenceField { field }
}

pub(super) fn customer_support_handoff_evidence_error(field: &'static str) -> super::super::Error {
    super::super::Error::CustomerSupportHandoffEvidenceField { field }
}
