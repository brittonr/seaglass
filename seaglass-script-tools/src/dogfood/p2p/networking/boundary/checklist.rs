use super::*;

pub(super) fn validate(checklist: &serde_json::Value) -> Result<Report> {
    debug_assert!(checklist.is_object());
    debug_assert!(!REQUIRED_EVIDENCE_FAMILY_IDS.is_empty());

    header(checklist)?;
    blockers(checklist)?;
    let families = families(checklist)?;
    family_ids(families)?;
    family_items(families)?;
    Ok(Report {
        evidence_family_count: families.len(),
        blocker_count: REQUIRED_BLOCKERS.len(),
    })
}

fn header(checklist: &serde_json::Value) -> Result<()> {
    debug_assert!(checklist.is_object());
    debug_assert!(!TARGET_BOUNDARY.is_empty());

    if checklist.get("profile").and_then(serde_json::Value::as_str) != Some("p2p-networking") {
        return Err(Error::ChecklistProfile);
    }
    if checklist.get("status").and_then(serde_json::Value::as_str) != Some("supported-bounded") {
        return Err(Error::ChecklistStatus);
    }
    if checklist
        .get("supported_target_boundary")
        .and_then(serde_json::Value::as_str)
        != Some(TARGET_BOUNDARY)
    {
        return Err(Error::ChecklistTarget);
    }
    if checklist
        .get("required_by_default")
        .and_then(serde_json::Value::as_bool)
        != Some(false)
    {
        return Err(Error::ChecklistRequiredByDefault);
    }
    if checklist
        .get("required_evidence_status")
        .and_then(serde_json::Value::as_str)
        != Some("ready")
    {
        return Err(Error::ChecklistEvidenceStatus);
    }
    Ok(())
}

fn blockers(checklist: &serde_json::Value) -> Result<()> {
    debug_assert!(checklist.is_object());
    debug_assert!(!REQUIRED_BLOCKERS.is_empty());

    let blockers = string_set(checklist.get("not_satisfied_by"));
    if blockers != expected_set(REQUIRED_BLOCKERS) {
        return Err(Error::ChecklistBlockers {
            actual: blockers.into_iter().collect(),
        });
    }
    Ok(())
}

fn families(checklist: &serde_json::Value) -> Result<&[serde_json::Value]> {
    debug_assert!(checklist.is_object());
    debug_assert!(!REQUIRED_EVIDENCE_FAMILY_IDS.is_empty());

    checklist
        .get("required_evidence_families")
        .and_then(serde_json::Value::as_array)
        .map(Vec::as_slice)
        .ok_or(Error::EvidenceFamiliesType)
}

fn family_ids(families: &[serde_json::Value]) -> Result<()> {
    debug_assert!(!families.is_empty());
    debug_assert!(!REQUIRED_EVIDENCE_FAMILY_IDS.is_empty());

    let ids = families
        .iter()
        .filter_map(|item| item.get("id").and_then(serde_json::Value::as_str))
        .map(str::to_string)
        .collect::<std::collections::BTreeSet<_>>();
    if ids != expected_set(REQUIRED_EVIDENCE_FAMILY_IDS) {
        return Err(Error::EvidenceFamilyIds {
            actual: ids.into_iter().collect(),
        });
    }
    Ok(())
}

fn family_items(families: &[serde_json::Value]) -> Result<()> {
    debug_assert!(!families.is_empty());
    debug_assert!(!REQUIRED_EVIDENCE_FAMILY_IDS.is_empty());

    for item in families {
        family_item(item)?;
    }
    Ok(())
}

fn family_item(item: &serde_json::Value) -> Result<()> {
    debug_assert!(item.is_object());
    debug_assert!(!REQUIRED_EVIDENCE_FAMILY_IDS.is_empty());

    let id = item
        .get("id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("<missing-id>")
        .to_string();
    if item.get("status").and_then(serde_json::Value::as_str) != Some("ready") {
        return Err(Error::EvidenceFamilyStatus { id });
    }
    if item
        .get("description")
        .and_then(serde_json::Value::as_str)
        .is_none_or(str::is_empty)
    {
        return Err(Error::EvidenceFamilyDescription { id });
    }
    Ok(())
}
fn string_set(value: Option<&serde_json::Value>) -> std::collections::BTreeSet<String> {
    value
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_string)
        .collect()
}

fn expected_set(values: &[&str]) -> std::collections::BTreeSet<String> {
    values.iter().copied().map(str::to_string).collect()
}
