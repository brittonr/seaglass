use super::*;

pub(super) fn existing_view_markers(repo_root: &std::path::Path, source: &Source) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!source.connectors.is_empty());

    let matrix = crate::checked_view::read_to_string(repo_root, CONNECTOR_MATRIX_DOC_PATH)?;
    let public_plan =
        crate::checked_view::read_to_string(repo_root, PUBLIC_PRODUCTION_PLAN_DOC_PATH)?;
    rules::doc_markers(
        rules::DocText {
            path: CONNECTOR_MATRIX_DOC_PATH,
            text: &matrix,
        },
        source,
    )?;
    rules::doc_markers(
        rules::DocText {
            path: PUBLIC_PRODUCTION_PLAN_DOC_PATH,
            text: &public_plan,
        },
        source,
    )?;
    Ok(())
}

pub(super) fn validate_contract(repo_root: &std::path::Path, source: &Source) -> Result<()> {
    let contract = crate::readiness_boundary_contracts::load_contract(repo_root)?;
    crate::readiness_boundary_contracts::validate_release(&contract, &facts(source))?;
    Ok(())
}

fn facts(source: &Source) -> crate::readiness_boundary_contracts::ReleaseFacts {
    crate::readiness_boundary_contracts::ReleaseFacts {
        profile_guard: crate::readiness_boundary_contracts::SharedProfileGuard {
            public_production_status: source.public_production_boundary.status.clone(),
            required_by_default: source.public_production_boundary.required_by_default,
            gate: source.public_production_boundary.gate.clone(),
        },
        redaction_policy: source.redaction_policy.clone(),
        non_substitution_inputs: source
            .public_production_boundary
            .non_substitution_inputs
            .clone(),
    }
}

pub(super) fn export_source(repo_root: &std::path::Path) -> Result<Source> {
    crate::checked_view::export_nickel_json(repo_root, SOURCE_PATH).map_err(Error::from)
}
