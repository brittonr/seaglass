pub(super) fn validate(evidence: &serde_json::Value) -> super::super::Result<()> {
    debug_assert!(evidence.is_object());
    debug_assert!(!super::super::SUPPORT_POLICY_FAMILY_ID.is_empty());

    for (field, expected) in [
        ("profile", "public-production"),
        ("family_id", super::super::SUPPORT_POLICY_FAMILY_ID),
        ("family_status", "ready"),
        ("status", "passing"),
        ("environment", "public-production"),
    ] {
        if evidence.get(field).and_then(serde_json::Value::as_str) != Some(expected) {
            return Err(super::super::Error::SupportPolicyEvidenceField { field });
        }
    }

    for field in ["revision", "owner", "rollback_context", "captured_at"] {
        if evidence
            .get(field)
            .and_then(serde_json::Value::as_str)
            .is_none_or(str::is_empty)
        {
            return Err(super::super::Error::SupportPolicyEvidenceField { field });
        }
    }

    if !evidence
        .get("captured_at")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|value| value.starts_with("2026-"))
    {
        return Err(super::super::Error::SupportPolicyEvidenceField {
            field: "captured_at",
        });
    }
    if evidence
        .get("necessary_but_not_sufficient")
        .and_then(serde_json::Value::as_bool)
        != Some(true)
    {
        return Err(super::super::Error::SupportPolicyEvidenceField {
            field: "necessary_but_not_sufficient",
        });
    }
    if super::super::string_set(evidence.get("artifact_paths"))
        != super::super::expected_set(super::super::SUPPORT_POLICY_REQUIRED_ARTIFACTS)
    {
        return Err(super::super::Error::SupportPolicyEvidenceField {
            field: "artifact_paths",
        });
    }

    let Some(components) = evidence.get("policy_artifacts") else {
        return Err(super::super::Error::SupportPolicyEvidenceField {
            field: "policy_artifacts",
        });
    };
    for component in super::super::SUPPORT_POLICY_REQUIRED_COMPONENTS {
        if components
            .get(component)
            .and_then(serde_json::Value::as_str)
            .is_none_or(str::is_empty)
        {
            return Err(super::super::Error::SupportPolicyEvidenceField { field: component });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_complete_evidence() {
        let evidence = fixture();

        validate(&evidence).expect("support policy valid");
    }

    #[test]
    fn rejects_missing_component() {
        let mut evidence = fixture();
        evidence["policy_artifacts"]["support_hours"] = serde_json::json!("");

        let error = validate(&evidence).expect_err("missing component");

        assert!(matches!(
            error,
            super::super::super::Error::SupportPolicyEvidenceField {
                field: "support_hours"
            }
        ));
    }

    fn fixture() -> serde_json::Value {
        serde_json::json!({
            "profile": "public-production",
            "family_id": super::super::super::SUPPORT_POLICY_FAMILY_ID,
            "family_status": "ready",
            "status": "passing",
            "environment": "public-production",
            "revision": "rev-redacted",
            "owner": "owner-redacted",
            "rollback_context": "rollback-redacted",
            "captured_at": "2026-06-06T00:00:00Z",
            "necessary_but_not_sufficient": true,
            "artifact_paths": super::super::super::SUPPORT_POLICY_REQUIRED_ARTIFACTS,
            "policy_artifacts": {
                "support_sla_policy": "hash:b3:support",
                "support_hours": "hash:b3:hours",
                "escalation_ownership": "hash:b3:escalation",
                "customer_release_criteria": "hash:b3:release",
                "customer_support_handoff": "hash:b3:handoff"
            }
        })
    }
}
