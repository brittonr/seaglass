use super::super::*;
use super::common::*;
use super::model::*;
use super::specs::*;

pub(crate) fn validate_deployment_topology_evidence(
    evidence: &serde_json::Value,
    expected: Expectation,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected.family_status.is_empty());

    validate_standard_evidence_base(evidence, expected, &DEPLOYMENT_TOPOLOGY_EVIDENCE_SPEC)?;
    validate_owner_intake_paths(evidence, &DEPLOYMENT_TOPOLOGY_OWNER_INTAKE_SPEC)?;
    validate_standard_components(evidence, &DEPLOYMENT_TOPOLOGY_EVIDENCE_SPEC)
}

pub(crate) fn validate_deployment_topology_intake(text: &str) -> Result<()> {
    debug_assert!(text.is_char_boundary(text.len()));
    debug_assert!(!DEPLOYMENT_TOPOLOGY_INTAKE_MARKERS.is_empty());

    let lowered = text.to_lowercase();
    for marker in DEPLOYMENT_TOPOLOGY_INTAKE_MARKERS {
        if !lowered.contains(marker) {
            return Err(Error::MissingDeploymentTopologyIntakeMarker { marker });
        }
    }
    for sentinel in SENSITIVE_DEPLOYMENT_TOPOLOGY_SENTINELS {
        if text.contains(sentinel) {
            return Err(Error::ForbiddenDeploymentTopologyIntakeMarker { marker: sentinel });
        }
    }
    Ok(())
}

pub(crate) fn validate_trust_boundaries_evidence(
    evidence: &serde_json::Value,
    expected: Expectation,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected.family_status.is_empty());

    validate_standard_evidence_base(evidence, expected, &TRUST_BOUNDARIES_EVIDENCE_SPEC)?;
    validate_owner_intake_paths(evidence, &TRUST_BOUNDARIES_OWNER_INTAKE_SPEC)?;
    validate_standard_components(evidence, &TRUST_BOUNDARIES_EVIDENCE_SPEC)
}

pub(crate) fn validate_trust_boundaries_intake(text: &str) -> Result<()> {
    debug_assert!(text.is_char_boundary(text.len()));
    debug_assert!(!TRUST_BOUNDARIES_INTAKE_MARKERS.is_empty());

    let lowered = text.to_lowercase();
    for marker in TRUST_BOUNDARIES_INTAKE_MARKERS {
        if !lowered.contains(marker) {
            return Err(Error::MissingTrustBoundariesIntakeMarker { marker });
        }
    }
    for sentinel in SENSITIVE_TRUST_BOUNDARIES_SENTINELS {
        if text.contains(sentinel) {
            return Err(Error::ForbiddenTrustBoundariesIntakeMarker { marker: sentinel });
        }
    }
    Ok(())
}

pub(crate) fn validate_security_privacy_evidence(
    evidence: &serde_json::Value,
    expected: Expectation,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected.family_status.is_empty());

    validate_standard_evidence(evidence, expected, &SECURITY_PRIVACY_EVIDENCE_SPEC)
}

pub(crate) fn validate_observability_evidence(
    evidence: &serde_json::Value,
    expected: Expectation,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected.family_status.is_empty());

    validate_standard_evidence(evidence, expected, &OBSERVABILITY_EVIDENCE_SPEC)
}

pub(crate) fn validate_incident_ownership_evidence(
    evidence: &serde_json::Value,
    expected: Expectation,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected.family_status.is_empty());

    validate_standard_evidence(evidence, expected, &INCIDENT_OWNERSHIP_EVIDENCE_SPEC)
}

pub(crate) fn validate_backup_restore_dr_evidence(
    evidence: &serde_json::Value,
    expected: Expectation,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected.family_status.is_empty());

    validate_standard_evidence(evidence, expected, &BACKUP_RESTORE_DR_EVIDENCE_SPEC)
}

pub(crate) fn validate_rollback_upgrade_migrations_evidence(
    evidence: &serde_json::Value,
    expected: Expectation,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected.family_status.is_empty());

    validate_standard_evidence(
        evidence,
        expected,
        &ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_SPEC,
    )
}

pub(crate) fn validate_capacity_performance_load_evidence(
    evidence: &serde_json::Value,
    expected: Expectation,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected.family_status.is_empty());

    validate_standard_evidence(evidence, expected, &CAPACITY_PERFORMANCE_LOAD_EVIDENCE_SPEC)
}

pub(crate) fn validate_release_criteria_evidence(
    evidence: &serde_json::Value,
    expected: Expectation,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected.family_status.is_empty());

    validate_standard_evidence(evidence, expected, &RELEASE_CRITERIA_EVIDENCE_SPEC)
}

pub(crate) fn validate_customer_support_handoff_evidence(
    evidence: &serde_json::Value,
    expected: Expectation,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected.family_status.is_empty());

    validate_standard_evidence(evidence, expected, &CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_SPEC)
}
