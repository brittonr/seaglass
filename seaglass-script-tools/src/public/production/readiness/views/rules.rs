use super::*;

pub(super) fn canonical(plan: &Plan) -> Result<()> {
    debug_assert!(!PUBLIC_PRODUCTION_PROFILE.is_empty());
    debug_assert!(!REQUIRED_NON_SUBSTITUTION_INPUTS.is_empty());

    if plan.profile != PUBLIC_PRODUCTION_PROFILE {
        return Err(Error::CanonicalField { field: "profile" });
    }
    if plan.profile_guard.public_production_status != UNSUPPORTED_FAIL_CLOSED {
        return Err(Error::CanonicalField {
            field: "profile_guard.public_production_status",
        });
    }
    if plan.profile_guard.required_by_default {
        return Err(Error::CanonicalField {
            field: "profile_guard.required_by_default",
        });
    }
    if plan.profile_guard.gate != NULL_GATE_MARKER {
        return Err(Error::CanonicalField {
            field: "profile_guard.gate",
        });
    }
    if !plan.profile_guard.marker.contains(UNSUPPORTED_FAIL_CLOSED)
        || !plan.profile_guard.marker.contains(NULL_GATE_MARKER)
    {
        return Err(Error::CanonicalField {
            field: "profile_guard.marker",
        });
    }
    if !plan.profile_guard.promotion_change_required {
        return Err(Error::CanonicalField {
            field: "profile_guard.promotion_change_required",
        });
    }
    if plan.evidence_families.is_empty() {
        return Err(Error::CanonicalField {
            field: "evidence_families",
        });
    }
    for required in REQUIRED_NON_SUBSTITUTION_INPUTS {
        if !plan
            .non_substitution_inputs
            .iter()
            .any(|input| input == required)
        {
            return Err(Error::CanonicalField {
                field: "non_substitution_inputs",
            });
        }
    }
    for family in &plan.evidence_families {
        check_family(family)?;
    }
    Ok(())
}

fn check_family(family: &EvidenceFamily) -> Result<()> {
    debug_assert!(!READY_STATUS.is_empty());
    debug_assert!(!NOT_READY_STATUS.is_empty());

    if family.id.is_empty() {
        return Err(Error::CanonicalField {
            field: "evidence_families.id",
        });
    }
    if family.artifact_paths.is_empty() {
        return Err(Error::CanonicalField {
            field: "evidence_families.artifact_paths",
        });
    }
    if family.non_substitution.is_empty() {
        return Err(Error::CanonicalField {
            field: "evidence_families.non_substitution",
        });
    }
    if !matches!(family.current_status.as_str(), "not-ready" | "ready" | "ready-but-recheck-required") {
        return Err(Error::CanonicalField {
            field: "evidence_families.current_status",
        });
    }
    Ok(())
}
