use super::super::*;

pub(crate) const SECURITY_PRIVACY_REQUIRED_ARTIFACTS: &[&str] = &[
    SECURITY_PRIVACY_EVIDENCE_DOC,
    SECURITY_PRIVACY_EVIDENCE_JSON,
];
pub(crate) const SECURITY_PRIVACY_REQUIRED_COMPONENTS: &[&str] = &[
    "threat_model_scope",
    "secret_handling",
    "data_retention_privacy_review",
    "dependency_advisory_posture",
    "vulnerability_response_ownership",
    "redaction_boundary",
    "owner_environment_scope",
    "rollback_context",
];
pub(crate) const OBSERVABILITY_REQUIRED_ARTIFACTS: &[&str] =
    &[OBSERVABILITY_EVIDENCE_DOC, OBSERVABILITY_EVIDENCE_JSON];
pub(crate) const OBSERVABILITY_REQUIRED_COMPONENTS: &[&str] = &[
    "log_coverage",
    "metric_coverage",
    "trace_coverage",
    "alert_thresholds",
    "dashboard_ownership",
    "customer_impact_reporting",
    "redaction_boundary",
    "owner_environment_scope",
    "rollback_context",
];
pub(crate) const INCIDENT_OWNERSHIP_REQUIRED_ARTIFACTS: &[&str] = &[
    INCIDENT_OWNERSHIP_EVIDENCE_DOC,
    INCIDENT_OWNERSHIP_EVIDENCE_JSON,
];
pub(crate) const INCIDENT_OWNERSHIP_REQUIRED_COMPONENTS: &[&str] = &[
    "on_call_routing",
    "incident_playbooks",
    "escalation_ownership",
    "severity_definitions",
    "response_drills",
    "redaction_boundary",
    "owner_environment_scope",
    "rollback_context",
];
pub(crate) const BACKUP_RESTORE_DR_REQUIRED_ARTIFACTS: &[&str] = &[
    BACKUP_RESTORE_DR_EVIDENCE_DOC,
    BACKUP_RESTORE_DR_EVIDENCE_JSON,
];
pub(crate) const BACKUP_RESTORE_DR_REQUIRED_COMPONENTS: &[&str] = &[
    "backup_scope",
    "restore_drills",
    "recovery_point_objectives",
    "recovery_time_objectives",
    "disaster_recovery_ownership",
    "redaction_boundary",
    "owner_environment_scope",
    "rollback_context",
];
pub(crate) const ROLLBACK_UPGRADE_MIGRATIONS_REQUIRED_ARTIFACTS: &[&str] = &[
    ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_DOC,
    ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_JSON,
];
pub(crate) const ROLLBACK_UPGRADE_MIGRATIONS_REQUIRED_COMPONENTS: &[&str] = &[
    "rollback_plans",
    "upgrade_compatibility",
    "migration_rehearsal_evidence",
    "failure_mode_coverage",
    "redaction_boundary",
    "owner_environment_scope",
    "rollback_context",
];
pub(crate) const CAPACITY_PERFORMANCE_LOAD_REQUIRED_ARTIFACTS: &[&str] = &[
    CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC,
    CAPACITY_PERFORMANCE_LOAD_EVIDENCE_JSON,
];
pub(crate) const CAPACITY_PERFORMANCE_LOAD_REQUIRED_COMPONENTS: &[&str] = &[
    "capacity_model",
    "load_performance_targets",
    "saturation_behavior",
    "resource_cost_limits",
    "failure_criteria",
    "redaction_boundary",
    "owner_environment_scope",
    "rollback_context",
];
pub(crate) const RELEASE_CRITERIA_REQUIRED_ARTIFACTS: &[&str] = &[
    RELEASE_CRITERIA_EVIDENCE_DOC,
    RELEASE_CRITERIA_EVIDENCE_JSON,
];
pub(crate) const RELEASE_CRITERIA_REQUIRED_COMPONENTS: &[&str] = &[
    "target_revision",
    "go_no_go_criteria",
    "acceptance_signoff",
    "monitoring_window",
    "rollback_context",
    "freshness_metadata",
    "redaction_boundary",
];
pub(crate) const CUSTOMER_SUPPORT_HANDOFF_REQUIRED_ARTIFACTS: &[&str] = &[
    CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_DOC,
    CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_JSON,
];
pub(crate) const CUSTOMER_SUPPORT_HANDOFF_REQUIRED_COMPONENTS: &[&str] = &[
    "known_issues",
    "support_routing",
    "escalation_contacts",
    "handoff_materials",
    "redaction_boundary",
    "owner_environment_scope",
    "rollback_context",
];
