use super::super::*;
use super::model::*;

const READY_FAMILY_STATUS: &str = "ready";
const PASSING_STATUS: &str = "passing";
const PROMOTION_PLACEHOLDER_MARKER: &str = "required-before-promotion";

pub(super) fn validate_standard_evidence(
    evidence: &serde_json::Value,
    expected: Expectation,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected.family_status.is_empty());
    debug_assert!(!spec.family_id.is_empty());

    validate_standard_evidence_base(evidence, expected, spec)?;
    validate_standard_components(evidence, spec)
}

pub(super) fn validate_standard_evidence_base(
    evidence: &serde_json::Value,
    expected: Expectation,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected.family_status.is_empty());
    debug_assert!(!spec.family_id.is_empty());

    reject_sensitive_evidence(evidence, spec)?;
    validate_standard_identity_fields(evidence, expected, spec)?;
    validate_standard_text_fields(evidence, spec)?;
    validate_no_ready_placeholder_markers(evidence, expected, spec)?;
    validate_standard_gate_fields(evidence, spec)?;
    validate_standard_artifact_paths(evidence, spec)
}

pub(super) fn reject_sensitive_evidence(
    evidence: &serde_json::Value,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!spec.sensitive_sentinels.is_empty());
    debug_assert!(!spec.sensitive_field.is_empty());

    let evidence_json = serde_json::to_string(evidence).unwrap_or_default();
    for sentinel in spec.sensitive_sentinels {
        if evidence_json.contains(sentinel) {
            return Err((spec.field_error)(spec.sensitive_field));
        }
    }
    Ok(())
}

pub(super) fn validate_standard_identity_fields(
    evidence: &serde_json::Value,
    expected_status: Expectation,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!expected_status.status.is_empty());
    debug_assert!(!spec.family_id.is_empty());

    for (field, expected) in [
        ("profile", "public-production"),
        ("family_id", spec.family_id),
        ("family_status", expected_status.family_status),
        ("status", expected_status.status),
        ("environment", "public-production"),
    ] {
        if evidence.get(field).and_then(serde_json::Value::as_str) != Some(expected) {
            return Err((spec.field_error)(field));
        }
    }
    Ok(())
}

pub(super) fn validate_standard_text_fields(
    evidence: &serde_json::Value,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!spec.family_id.is_empty());
    debug_assert!(!spec.artifacts_field.is_empty());

    for field in super::specs::STANDARD_EVIDENCE_TEXT_FIELDS {
        require_standard_text_field(evidence, field, spec)?;
    }
    for field in spec.extra_text_fields {
        require_standard_text_field(evidence, field, spec)?;
    }
    Ok(())
}

pub(super) fn require_standard_text_field(
    evidence: &serde_json::Value,
    field: &'static str,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!field.is_empty());
    debug_assert!(!spec.family_id.is_empty());

    if evidence
        .get(field)
        .and_then(serde_json::Value::as_str)
        .is_none_or(str::is_empty)
    {
        return Err((spec.field_error)(field));
    }
    Ok(())
}

pub(super) fn validate_no_ready_placeholder_markers(
    evidence: &serde_json::Value,
    expected: Expectation,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!spec.family_id.is_empty());

    if expected.family_status != READY_FAMILY_STATUS || expected.status != PASSING_STATUS {
        return Ok(());
    }
    for field in super::specs::STANDARD_EVIDENCE_TEXT_FIELDS {
        reject_placeholder_text_field(evidence, field, spec)?;
    }
    for field in spec.extra_text_fields {
        reject_placeholder_text_field(evidence, field, spec)?;
    }
    Ok(())
}

pub(super) fn reject_placeholder_text_field(
    evidence: &serde_json::Value,
    field: &'static str,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!field.is_empty());

    if evidence
        .get(field)
        .and_then(serde_json::Value::as_str)
        .is_some_and(|value| value.contains(PROMOTION_PLACEHOLDER_MARKER))
    {
        return Err((spec.field_error)(field));
    }
    Ok(())
}

pub(super) fn validate_standard_gate_fields(
    evidence: &serde_json::Value,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!spec.family_id.is_empty());
    debug_assert!(!spec.sensitive_field.is_empty());

    if !evidence
        .get("captured_at")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|value| value.starts_with("2026-"))
    {
        return Err((spec.field_error)("captured_at"));
    }
    validate_standard_promotion_flags(evidence, spec)
}

pub(super) fn validate_standard_promotion_flags(
    evidence: &serde_json::Value,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!spec.family_id.is_empty());
    debug_assert!(!spec.sensitive_field.is_empty());

    let is_necessary = evidence
        .get("necessary_but_not_sufficient")
        .and_then(serde_json::Value::as_bool)
        == Some(true);
    let is_non_promoting = evidence
        .get("non_promoting")
        .and_then(serde_json::Value::as_bool)
        == Some(true);
    if spec.has_non_promoting_requirement && (!is_necessary || !is_non_promoting) {
        return Err((spec.field_error)("non_promoting"));
    }
    if !spec.has_non_promoting_requirement && !is_necessary {
        return Err((spec.field_error)("necessary_but_not_sufficient"));
    }
    Ok(())
}

pub(super) fn validate_standard_artifact_paths(
    evidence: &serde_json::Value,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!spec.artifact_paths.is_empty());
    debug_assert!(!spec.family_id.is_empty());

    if string_set(evidence.get("artifact_paths")) != expected_set(spec.artifact_paths) {
        return Err((spec.field_error)("artifact_paths"));
    }
    Ok(())
}

pub(super) fn validate_standard_components(
    evidence: &serde_json::Value,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!spec.artifact_components.is_empty());
    debug_assert!(!spec.link_prefix.is_empty());

    let Some(components) = evidence.get(spec.artifacts_field) else {
        return Err((spec.field_error)(spec.artifacts_field));
    };
    for component in spec.artifact_components {
        validate_standard_component_path(components, component, spec)?;
    }
    Ok(())
}

pub(super) fn validate_standard_component_path(
    components: &serde_json::Value,
    component: &'static str,
    spec: &StandardEvidenceSpec,
) -> Result<()> {
    debug_assert!(components.is_object());
    debug_assert!(!component.is_empty());
    debug_assert!(!spec.link_prefix.is_empty());

    let Some(path) = components
        .get(component)
        .and_then(serde_json::Value::as_str)
    else {
        return Err((spec.field_error)(component));
    };
    if !path.starts_with(spec.link_prefix) {
        return Err((spec.field_error)(component));
    }
    Ok(())
}

pub(super) fn validate_owner_intake_paths(
    evidence: &serde_json::Value,
    spec: &OwnerIntakeSpec,
) -> Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!spec.artifacts_field.is_empty());
    debug_assert!(!spec.components.is_empty());

    let Some(intake) = evidence.get(spec.artifacts_field) else {
        return Err((spec.field_error)(spec.artifacts_field));
    };
    for component in spec.components {
        validate_owner_intake_path(intake, component, spec)?;
    }
    Ok(())
}

pub(super) fn validate_owner_intake_path(
    intake: &serde_json::Value,
    component: &'static str,
    spec: &OwnerIntakeSpec,
) -> Result<()> {
    debug_assert!(intake.is_object());
    debug_assert!(!component.is_empty());
    debug_assert!(!spec.handoff_path.is_empty());

    let Some(path) = intake.get(component).and_then(serde_json::Value::as_str) else {
        return Err((spec.field_error)(component));
    };
    if path != expected_owner_intake_path(component, spec) {
        return Err((spec.field_error)(component));
    }
    Ok(())
}

pub(super) fn expected_owner_intake_path(component: &str, spec: &OwnerIntakeSpec) -> &'static str {
    debug_assert!(!component.is_empty());
    debug_assert!(!spec.contract_path.is_empty());

    match component {
        "handoff" => spec.handoff_path,
        "contract" => spec.contract_path,
        _ => "",
    }
}
