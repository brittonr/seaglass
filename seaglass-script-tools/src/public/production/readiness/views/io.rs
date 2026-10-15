use super::*;

pub(super) fn export_plan(repo_root: &std::path::Path) -> Result<Plan> {
    crate::checked_view::export_nickel_json(repo_root, CANONICAL_SOURCE_PATH).map_err(Error::from)
}

pub(super) fn validate_contract(repo_root: &std::path::Path, plan: &Plan) -> Result<()> {
    let contract = crate::readiness_boundary_contracts::load_contract(repo_root)?;
    crate::readiness_boundary_contracts::validate_public(&contract, &facts(plan))?;
    Ok(())
}

fn facts(plan: &Plan) -> crate::readiness_boundary_contracts::PublicFacts {
    crate::readiness_boundary_contracts::PublicFacts {
        profile_guard: crate::readiness_boundary_contracts::SharedProfileGuard {
            public_production_status: plan.profile_guard.public_production_status.clone(),
            required_by_default: plan.profile_guard.required_by_default,
            gate: plan.profile_guard.gate.clone(),
        },
        redaction_policy: crate::readiness_boundary_contracts::SharedRedactionPolicy {
            repo_owned_evidence: plan.redaction_policy.repo_owned_evidence.clone(),
            forbidden_repo_material: plan.redaction_policy.forbidden_repo_material.clone(),
        },
        non_substitution_inputs: plan.non_substitution_inputs.clone(),
    }
}
