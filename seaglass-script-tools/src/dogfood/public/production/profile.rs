use super::*;

pub(super) fn validate(public: &serde_json::Value, checklist: &serde_json::Value) -> Result<usize> {
    guard(public)?;
    validate_checklist(checklist)
}

fn guard(public: &serde_json::Value) -> Result<()> {
    debug_assert!(public.is_object());
    debug_assert!(!THIS_GATE.is_empty());

    if public.get("status").and_then(serde_json::Value::as_str) != Some("unsupported-fail-closed") {
        return Err(Error::ProfileStatus);
    }
    if public
        .get("required_by_default")
        .and_then(serde_json::Value::as_bool)
        != Some(false)
    {
        return Err(Error::ProfileRequiredByDefault);
    }
    if !public.get("gate").is_some_and(serde_json::Value::is_null) {
        return Err(Error::ProfileGate);
    }
    if public
        .get("blocker_gate")
        .and_then(serde_json::Value::as_str)
        != Some(THIS_GATE)
    {
        return Err(Error::ProfileBlockerGate);
    }
    let blocker_artifacts = string_set(public.get("blocker_artifacts"));
    if blocker_artifacts != expected_set(REQUIRED_PROFILE_BLOCKER_ARTIFACTS) {
        return Err(Error::ProfileBlockerArtifacts {
            actual: blocker_artifacts.into_iter().collect(),
        });
    }

    Ok(())
}

fn validate_checklist(checklist: &serde_json::Value) -> Result<usize> {
    debug_assert!(checklist.is_object());
    debug_assert!(!REQUIRED_RECEIPT_REQUIREMENTS.is_empty());

    validate_checklist_header(checklist)?;
    validate_checklist_requirements(checklist)?;
    let families = checklist_families(checklist)?;
    validate_checklist_family_ids(families)?;
    validate_checklist_family_items(families)?;
    Ok(families.len())
}

fn validate_checklist_header(checklist: &serde_json::Value) -> Result<()> {
    debug_assert!(checklist.is_object());
    debug_assert!(!REQUIRED_EVIDENCE_FAMILY_IDS.is_empty());

    if checklist.get("profile").and_then(serde_json::Value::as_str) != Some("public-production") {
        return Err(Error::ChecklistProfile);
    }
    if checklist.get("status").and_then(serde_json::Value::as_str)
        != Some("unsupported-fail-closed")
    {
        return Err(Error::ChecklistStatus);
    }
    if checklist
        .get("non_promoting")
        .and_then(serde_json::Value::as_bool)
        != Some(true)
    {
        return Err(Error::ChecklistNonPromoting);
    }
    if checklist
        .get("required_evidence_status")
        .and_then(serde_json::Value::as_str)
        != Some("not-ready")
    {
        return Err(Error::ChecklistEvidenceStatus);
    }
    Ok(())
}

fn validate_checklist_requirements(checklist: &serde_json::Value) -> Result<()> {
    debug_assert!(checklist.is_object());
    debug_assert!(!REQUIRED_RECEIPT_REQUIREMENTS.is_empty());

    let receipt_requirements = string_set(checklist.get("receipt_requirements"));
    if receipt_requirements != expected_set(REQUIRED_RECEIPT_REQUIREMENTS) {
        return Err(Error::ReceiptRequirements {
            actual: receipt_requirements.into_iter().collect(),
        });
    }
    let required_artifact_fields = string_set(checklist.get("required_artifact_fields"));
    if required_artifact_fields != expected_set(REQUIRED_ARTIFACT_FIELDS) {
        return Err(Error::RequiredArtifactFields {
            actual: required_artifact_fields.into_iter().collect(),
        });
    }
    Ok(())
}

fn checklist_families(checklist: &serde_json::Value) -> Result<&[serde_json::Value]> {
    debug_assert!(checklist.is_object());
    debug_assert!(!REQUIRED_EVIDENCE_FAMILY_IDS.is_empty());

    checklist
        .get("evidence_families")
        .and_then(serde_json::Value::as_array)
        .map(Vec::as_slice)
        .ok_or(Error::EvidenceFamiliesType)
}

fn validate_checklist_family_ids(families: &[serde_json::Value]) -> Result<()> {
    debug_assert!(!families.is_empty());
    debug_assert!(!REQUIRED_EVIDENCE_FAMILY_IDS.is_empty());

    let ids = family_id_set(families);
    if ids != expected_set(REQUIRED_EVIDENCE_FAMILY_IDS) {
        return Err(Error::EvidenceFamilyIds {
            actual: ids.into_iter().collect(),
        });
    }
    Ok(())
}

fn family_id_set(families: &[serde_json::Value]) -> std::collections::BTreeSet<String> {
    debug_assert!(!families.is_empty());
    debug_assert!(!REQUIRED_EVIDENCE_FAMILY_IDS.is_empty());

    families
        .iter()
        .filter_map(|item| item.get("id").and_then(serde_json::Value::as_str))
        .map(str::to_string)
        .collect()
}

fn validate_checklist_family_items(families: &[serde_json::Value]) -> Result<()> {
    debug_assert!(!families.is_empty());
    debug_assert!(!REQUIRED_ARTIFACT_FIELDS.is_empty());

    let expected_artifact_fields = expected_set(REQUIRED_ARTIFACT_FIELDS);
    for item in families {
        validate_checklist_family_item(item, &expected_artifact_fields)?;
    }
    Ok(())
}

fn validate_checklist_family_item(
    item: &serde_json::Value,
    expected_artifact_fields: &std::collections::BTreeSet<String>,
) -> Result<()> {
    debug_assert!(item.is_object());
    debug_assert!(!expected_artifact_fields.is_empty());

    let id = checklist_family_id(item);
    let expected_status = checklist_family_expected_status(&id);
    if item.get("status").and_then(serde_json::Value::as_str) != Some(expected_status) {
        return Err(Error::EvidenceFamilyStatus { id });
    }
    if item
        .get("description")
        .and_then(serde_json::Value::as_str)
        .is_none_or(str::is_empty)
    {
        return Err(Error::EvidenceFamilyDescription { id });
    }
    if string_set(item.get("required_artifact_fields")) != *expected_artifact_fields {
        return Err(Error::EvidenceFamilyArtifactFields { id });
    }
    Ok(())
}

fn checklist_family_id(item: &serde_json::Value) -> String {
    debug_assert!(item.is_object());
    debug_assert!(!SUPPORT_POLICY_FAMILY_ID.is_empty());

    item.get("id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("<missing-id>")
        .to_string()
}

fn checklist_family_expected_status(id: &str) -> &'static str {
    debug_assert!(!id.is_empty());
    debug_assert!(!SUPPORT_POLICY_FAMILY_ID.is_empty());

    if id == SUPPORT_POLICY_FAMILY_ID {
        "ready"
    } else {
        "not-ready"
    }
}
