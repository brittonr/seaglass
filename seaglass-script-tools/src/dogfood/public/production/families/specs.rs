use super::super::*;
use super::errors::*;
use super::model::*;

pub(super) const STANDARD_EVIDENCE_TEXT_FIELDS: &[&str] = &[
    "revision",
    "owner",
    "rollback_context",
    "captured_at",
    "redaction_boundary",
];

pub(super) const DEPLOYMENT_TOPOLOGY_EVIDENCE_SPEC: StandardEvidenceSpec = StandardEvidenceSpec {
    family_id: DEPLOYMENT_TOPOLOGY_FAMILY_ID,
    artifact_paths: DEPLOYMENT_TOPOLOGY_REQUIRED_ARTIFACTS,
    artifact_components: DEPLOYMENT_TOPOLOGY_REQUIRED_COMPONENTS,
    extra_text_fields: &[
        "review_status",
        "reviewed_artifact_hashes",
        "target_revision_freshness",
    ],
    artifacts_field: "topology_artifacts",
    link_prefix: "evidence/public-production/deployment-topology/topology.md#",
    sensitive_sentinels: SENSITIVE_DEPLOYMENT_TOPOLOGY_SENTINELS,
    sensitive_field: "sensitive_deployment_topology_material",
    has_non_promoting_requirement: false,
    field_error: deployment_topology_evidence_error,
};

pub(super) const DEPLOYMENT_TOPOLOGY_OWNER_INTAKE_SPEC: OwnerIntakeSpec = OwnerIntakeSpec {
    artifacts_field: "owner_intake_artifacts",
    components: DEPLOYMENT_TOPOLOGY_OWNER_INTAKE_COMPONENTS,
    handoff_path: DEPLOYMENT_TOPOLOGY_INTAKE_DOC,
    contract_path: DEPLOYMENT_TOPOLOGY_INTAKE_NICKEL,
    field_error: deployment_topology_evidence_error,
};

pub(super) const TRUST_BOUNDARIES_EVIDENCE_SPEC: StandardEvidenceSpec = StandardEvidenceSpec {
    family_id: TRUST_BOUNDARIES_FAMILY_ID,
    artifact_paths: TRUST_BOUNDARIES_REQUIRED_ARTIFACTS,
    artifact_components: TRUST_BOUNDARIES_REQUIRED_COMPONENTS,
    extra_text_fields: &["topology_reference_policy"],
    artifacts_field: "trust_artifacts",
    link_prefix: "evidence/public-production/trust-boundaries/trust-boundaries.md#",
    sensitive_sentinels: SENSITIVE_TRUST_BOUNDARIES_SENTINELS,
    sensitive_field: "sensitive_trust_boundary_material",
    has_non_promoting_requirement: false,
    field_error: trust_boundaries_evidence_error,
};

pub(super) const TRUST_BOUNDARIES_OWNER_INTAKE_SPEC: OwnerIntakeSpec = OwnerIntakeSpec {
    artifacts_field: "owner_intake_artifacts",
    components: TRUST_BOUNDARIES_OWNER_INTAKE_COMPONENTS,
    handoff_path: TRUST_BOUNDARIES_INTAKE_DOC,
    contract_path: TRUST_BOUNDARIES_INTAKE_NICKEL,
    field_error: trust_boundaries_evidence_error,
};

pub(super) const SECURITY_PRIVACY_EVIDENCE_SPEC: StandardEvidenceSpec = StandardEvidenceSpec {
    family_id: SECURITY_PRIVACY_FAMILY_ID,
    artifact_paths: SECURITY_PRIVACY_REQUIRED_ARTIFACTS,
    artifact_components: SECURITY_PRIVACY_REQUIRED_COMPONENTS,
    extra_text_fields: &[],
    artifacts_field: "security_privacy_artifacts",
    link_prefix: "evidence/public-production/security-privacy-review/security-privacy-review.md#",
    sensitive_sentinels: RAW_AUTHORITY_SENTINELS,
    sensitive_field: "raw_authority_material",
    has_non_promoting_requirement: false,
    field_error: security_privacy_evidence_error,
};

pub(super) const OBSERVABILITY_EVIDENCE_SPEC: StandardEvidenceSpec = StandardEvidenceSpec {
    family_id: OBSERVABILITY_FAMILY_ID,
    artifact_paths: OBSERVABILITY_REQUIRED_ARTIFACTS,
    artifact_components: OBSERVABILITY_REQUIRED_COMPONENTS,
    extra_text_fields: &[],
    artifacts_field: "observability_artifacts",
    link_prefix: "evidence/public-production/observability/observability.md#",
    sensitive_sentinels: SENSITIVE_TELEMETRY_SENTINELS,
    sensitive_field: "sensitive_telemetry",
    has_non_promoting_requirement: false,
    field_error: observability_evidence_error,
};

pub(super) const INCIDENT_OWNERSHIP_EVIDENCE_SPEC: StandardEvidenceSpec = StandardEvidenceSpec {
    family_id: INCIDENT_OWNERSHIP_FAMILY_ID,
    artifact_paths: INCIDENT_OWNERSHIP_REQUIRED_ARTIFACTS,
    artifact_components: INCIDENT_OWNERSHIP_REQUIRED_COMPONENTS,
    extra_text_fields: &[],
    artifacts_field: "incident_ownership_artifacts",
    link_prefix: "evidence/public-production/incident-ownership/incident-ownership.md#",
    sensitive_sentinels: PRIVATE_INCIDENT_SENTINELS,
    sensitive_field: "private_incident_material",
    has_non_promoting_requirement: false,
    field_error: incident_ownership_evidence_error,
};

pub(super) const BACKUP_RESTORE_DR_EVIDENCE_SPEC: StandardEvidenceSpec = StandardEvidenceSpec {
    family_id: BACKUP_RESTORE_DR_FAMILY_ID,
    artifact_paths: BACKUP_RESTORE_DR_REQUIRED_ARTIFACTS,
    artifact_components: BACKUP_RESTORE_DR_REQUIRED_COMPONENTS,
    extra_text_fields: &[],
    artifacts_field: "backup_restore_disaster_recovery_artifacts",
    link_prefix: "evidence/public-production/backup-restore-disaster-recovery/backup-restore-disaster-recovery.md#",
    sensitive_sentinels: SENSITIVE_BACKUP_RESTORE_DR_SENTINELS,
    sensitive_field: "sensitive_backup_restore_dr_material",
    has_non_promoting_requirement: false,
    field_error: backup_restore_dr_evidence_error,
};

pub(super) const ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_SPEC: StandardEvidenceSpec =
    StandardEvidenceSpec {
        family_id: ROLLBACK_UPGRADE_MIGRATIONS_FAMILY_ID,
        artifact_paths: ROLLBACK_UPGRADE_MIGRATIONS_REQUIRED_ARTIFACTS,
        artifact_components: ROLLBACK_UPGRADE_MIGRATIONS_REQUIRED_COMPONENTS,
        extra_text_fields: &[],
        artifacts_field: "rollback_upgrade_migrations_artifacts",
        link_prefix:
            "evidence/public-production/rollback-upgrade-migrations/rollback-upgrade-migrations.md#",
        sensitive_sentinels: SENSITIVE_ROLLBACK_UPGRADE_MIGRATIONS_SENTINELS,
        sensitive_field: "sensitive_rollback_upgrade_migration_material",
        has_non_promoting_requirement: false,
        field_error: rollback_upgrade_migrations_evidence_error,
    };

pub(super) const CAPACITY_PERFORMANCE_LOAD_EVIDENCE_SPEC: StandardEvidenceSpec =
    StandardEvidenceSpec {
        family_id: CAPACITY_PERFORMANCE_LOAD_FAMILY_ID,
        artifact_paths: CAPACITY_PERFORMANCE_LOAD_REQUIRED_ARTIFACTS,
        artifact_components: CAPACITY_PERFORMANCE_LOAD_REQUIRED_COMPONENTS,
        extra_text_fields: &[],
        artifacts_field: "capacity_performance_load_artifacts",
        link_prefix:
            "evidence/public-production/capacity-performance-load/capacity-performance-load.md#",
        sensitive_sentinels: SENSITIVE_CAPACITY_PERFORMANCE_LOAD_SENTINELS,
        sensitive_field: "sensitive_capacity_performance_load_material",
        has_non_promoting_requirement: false,
        field_error: capacity_performance_load_evidence_error,
    };

pub(super) const RELEASE_CRITERIA_EVIDENCE_SPEC: StandardEvidenceSpec = StandardEvidenceSpec {
    family_id: RELEASE_CRITERIA_FAMILY_ID,
    artifact_paths: RELEASE_CRITERIA_REQUIRED_ARTIFACTS,
    artifact_components: RELEASE_CRITERIA_REQUIRED_COMPONENTS,
    extra_text_fields: &[],
    artifacts_field: "release_artifacts",
    link_prefix: "evidence/public-production/release-criteria/release-criteria.md#",
    sensitive_sentinels: SENSITIVE_RELEASE_CRITERIA_SENTINELS,
    sensitive_field: "sensitive_release_criteria_material",
    has_non_promoting_requirement: true,
    field_error: release_criteria_evidence_error,
};

pub(super) const CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_SPEC: StandardEvidenceSpec =
    StandardEvidenceSpec {
        family_id: CUSTOMER_SUPPORT_HANDOFF_FAMILY_ID,
        artifact_paths: CUSTOMER_SUPPORT_HANDOFF_REQUIRED_ARTIFACTS,
        artifact_components: CUSTOMER_SUPPORT_HANDOFF_REQUIRED_COMPONENTS,
        extra_text_fields: &[],
        artifacts_field: "customer_support_handoff_artifacts",
        link_prefix:
            "evidence/public-production/customer-support-handoff/customer-support-handoff.md#",
        sensitive_sentinels: SENSITIVE_CUSTOMER_SUPPORT_HANDOFF_SENTINELS,
        sensitive_field: "sensitive_customer_support_handoff_material",
        has_non_promoting_requirement: true,
        field_error: customer_support_handoff_evidence_error,
    };
