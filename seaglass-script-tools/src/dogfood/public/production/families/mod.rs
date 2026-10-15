pub(crate) mod checks;
mod common;
mod errors;
pub(crate) mod model;
mod specs;
#[path = "support/policy.rs"]
mod support_policy;

pub(super) fn validate(inputs: &super::loaded::FamilyInputs<'_>) -> super::Result<()> {
    debug_assert!(inputs.support_policy.is_object());
    debug_assert!(inputs.deployment_topology.is_object());

    support_policy::validate(inputs.support_policy)?;
    checks::validate_deployment_topology_evidence(
        inputs.deployment_topology,
        model::NOT_READY_PARTIAL,
    )?;
    checks::validate_deployment_topology_intake(inputs.deployment_topology_intake)?;
    checks::validate_trust_boundaries_evidence(inputs.trust_boundaries, model::NOT_READY_PARTIAL)?;
    checks::validate_trust_boundaries_intake(inputs.trust_boundaries_intake)?;
    checks::validate_security_privacy_evidence(inputs.security_privacy, model::NOT_READY_PARTIAL)?;
    checks::validate_observability_evidence(inputs.observability, model::NOT_READY_PARTIAL)?;
    checks::validate_incident_ownership_evidence(
        inputs.incident_ownership,
        model::NOT_READY_PARTIAL,
    )?;
    checks::validate_backup_restore_dr_evidence(
        inputs.backup_restore_dr,
        model::NOT_READY_PARTIAL,
    )?;
    checks::validate_rollback_upgrade_migrations_evidence(
        inputs.rollback_upgrade_migrations,
        model::NOT_READY_PARTIAL,
    )?;
    checks::validate_capacity_performance_load_evidence(
        inputs.capacity_performance_load,
        model::NOT_READY_PARTIAL,
    )?;
    checks::validate_release_criteria_evidence(inputs.release_criteria, model::NOT_READY_PARTIAL)?;
    checks::validate_customer_support_handoff_evidence(
        inputs.customer_support_handoff,
        model::NOT_READY_PARTIAL,
    )?;
    Ok(())
}
