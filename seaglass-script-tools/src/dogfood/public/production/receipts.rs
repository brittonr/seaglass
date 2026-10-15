use super::*;

pub(super) fn validate(
    checklist: &serde_json::Value,
    receipts: Option<&serde_json::Value>,
) -> Result<()> {
    if let Some(receipts) = receipts {
        fixture(checklist, receipts)?;
    }
    Ok(())
}

fn fixture(checklist: &serde_json::Value, receipts: &serde_json::Value) -> Result<()> {
    debug_assert!(checklist.is_object());
    debug_assert!(receipts.is_object());

    if receipts.get("profile").and_then(serde_json::Value::as_str) != Some("public-production") {
        return Err(Error::ReceiptProfile);
    }
    let revision = receipts
        .get("revision")
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or(Error::ReceiptRevision)?;
    let environment = receipts
        .get("environment")
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or(Error::ReceiptEnvironment)?;
    let Some(items) = receipts
        .get("receipts")
        .and_then(serde_json::Value::as_array)
    else {
        return Err(Error::ReceiptFamilyIds { actual: Vec::new() });
    };

    let ids = items
        .iter()
        .filter_map(|item| item.get("family_id").and_then(serde_json::Value::as_str))
        .map(str::to_string)
        .collect::<std::collections::BTreeSet<_>>();
    if ids != expected_set(REQUIRED_EVIDENCE_FAMILY_IDS) {
        return Err(Error::ReceiptFamilyIds {
            actual: ids.into_iter().collect(),
        });
    }

    for item in items {
        validate_receipt(ReceiptCheck {
            checklist,
            receipt: item,
            revision,
            environment,
        })?;
    }

    Ok(())
}

struct ReceiptCheck<'a> {
    checklist: &'a serde_json::Value,
    receipt: &'a serde_json::Value,
    revision: &'a str,
    environment: &'a str,
}

struct ReceiptField<'a> {
    receipt: &'a serde_json::Value,
    id: &'a str,
    field: &'static str,
}

fn validate_receipt(check: ReceiptCheck<'_>) -> Result<()> {
    debug_assert!(check.checklist.is_object());
    debug_assert!(check.receipt.is_object());

    let id = check
        .receipt
        .get("family_id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("<missing-id>")
        .to_string();
    if check
        .receipt
        .get("status")
        .and_then(serde_json::Value::as_str)
        != Some("passing")
    {
        return Err(Error::ReceiptStatus { id });
    }
    for field in REQUIRED_ARTIFACT_FIELDS {
        require_receipt_field(ReceiptField {
            receipt: check.receipt,
            id: &id,
            field,
        })?;
    }
    if check
        .receipt
        .get("revision")
        .and_then(serde_json::Value::as_str)
        != Some(check.revision)
    {
        return Err(Error::ReceiptRevision);
    }
    if check
        .receipt
        .get("environment")
        .and_then(serde_json::Value::as_str)
        != Some(check.environment)
    {
        return Err(Error::ReceiptEnvironment);
    }
    if !check
        .receipt
        .get("captured_at")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|value| value.starts_with("2026-"))
    {
        return Err(Error::ReceiptFreshness { id });
    }
    validate_receipt_matches_checklist(check.checklist, check.receipt)
}

fn require_receipt_field(check: ReceiptField<'_>) -> Result<()> {
    debug_assert!(check.receipt.is_object());
    debug_assert!(!check.field.is_empty());

    let is_field_present = match check.field {
        "artifact_paths" => check
            .receipt
            .get(check.field)
            .and_then(serde_json::Value::as_array)
            .is_some_and(|values| !values.is_empty()),
        _ => check
            .receipt
            .get(check.field)
            .and_then(serde_json::Value::as_str)
            .is_some_and(|value| !value.is_empty()),
    };
    if is_field_present {
        Ok(())
    } else {
        Err(Error::ReceiptField {
            id: check.id.to_string(),
            field: check.field,
        })
    }
}

fn validate_receipt_matches_checklist(
    checklist: &serde_json::Value,
    receipt: &serde_json::Value,
) -> Result<()> {
    debug_assert!(checklist.is_object());
    debug_assert!(receipt.is_object());

    let id = receipt
        .get("family_id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("<missing-id>");
    let family = checklist
        .get("evidence_families")
        .and_then(serde_json::Value::as_array)
        .and_then(|families| {
            families
                .iter()
                .find(|family| family.get("id").and_then(serde_json::Value::as_str) == Some(id))
        })
        .ok_or_else(|| Error::ReceiptFamilyIds {
            actual: vec![id.to_string()],
        })?;
    for field in ["owner", "environment", "rollback_context"] {
        if family
            .get(field)
            .and_then(serde_json::Value::as_str)
            .is_none_or(str::is_empty)
        {
            return Err(Error::ReceiptField {
                id: id.to_string(),
                field,
            });
        }
    }
    if family
        .get("artifact_paths")
        .and_then(serde_json::Value::as_array)
        .is_none_or(|values| values.is_empty())
    {
        return Err(Error::ReceiptField {
            id: id.to_string(),
            field: "artifact_paths",
        });
    }
    if family
        .get("freshness_policy")
        .and_then(serde_json::Value::as_str)
        .is_none_or(str::is_empty)
    {
        return Err(Error::ReceiptField {
            id: id.to_string(),
            field: "freshness_policy",
        });
    }
    Ok(())
}
