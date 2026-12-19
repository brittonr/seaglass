use super::super::super::*;
use super::*;

pub(crate) fn profile_manifest() -> String {
    format!(
        r#"{{
  "profiles": {{
"public-production": {{
  "status": "unsupported-fail-closed",
  "required_by_default": false,
  "gate": null,
  "blocker_gate": "{THIS_GATE}",
  "blocker_artifacts": {artifacts}
}}
  }}
}}"#,
        artifacts = super::evidence_b::json_array(REQUIRED_PROFILE_BLOCKER_ARTIFACTS),
    )
}

pub(crate) fn checklist_json() -> String {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let families = REQUIRED_EVIDENCE_FAMILY_IDS
        .iter()
        .map(|id| {
            let status = if *id == SUPPORT_POLICY_FAMILY_ID {
                "ready"
            } else {
                "not-ready"
            };
            let artifacts = public_production_artifacts_for_family(id);
            format!(
                r#"{{
  "id": "{id}",
  "status": "{status}",
  "description": "required evidence family",
  "owner": "required-before-promotion",
  "environment": "public-production",
  "artifact_paths": {artifacts},
  "rollback_context": "required-before-promotion",
  "freshness_policy": "Receipt captured_at must be within the production promotion window and reviewed for the target revision before promotion.",
  "required_artifact_fields": {fields}
}}"#,
                artifacts = super::evidence_b::json_array(&artifacts),
                fields = super::evidence_b::json_array(REQUIRED_ARTIFACT_FIELDS)
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    format!(
        r#"{{
  "profile": "public-production",
  "status": "unsupported-fail-closed",
  "non_promoting": true,
  "required_evidence_status": "not-ready",
  "receipt_requirements": {receipt},
  "evidence_families": [
{families}
  ],
  "required_artifact_fields": {fields}
}}"#,
        receipt = super::evidence_b::json_array(REQUIRED_RECEIPT_REQUIREMENTS),
        fields = super::evidence_b::json_array(REQUIRED_ARTIFACT_FIELDS),
    )
}

pub(crate) fn receipt_json() -> String {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let receipts = REQUIRED_EVIDENCE_FAMILY_IDS
        .iter()
        .map(|id| {
            format!(
                r#"{{
  "family_id": "{id}",
  "status": "passing",
  "revision": "synthetic-public-production-revision",
  "environment": "synthetic-production-fixture",
  "owner": "synthetic-owner-{id}",
  "artifact_paths": ["evidence/synthetic-public-production/{id}.md"],
  "rollback_context": "synthetic rollback context for {id}",
  "captured_at": "2026-05-12T02:46:11Z"
}}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    format!(
        r#"{{
  "profile": "public-production",
  "revision": "synthetic-public-production-revision",
  "environment": "synthetic-production-fixture",
  "generated_at": "2026-05-12T02:46:11Z",
  "receipts": [
{receipts}
  ]
}}"#
    )
}

pub(crate) fn support_policy_evidence_json() -> String {
    format!(
        r#"{{
  "profile": "public-production",
  "family_id": "{SUPPORT_POLICY_FAMILY_ID}",
  "family_status": "ready",
  "status": "passing",
  "revision": "synthetic-public-production-revision",
  "environment": "public-production",
  "owner": "synthetic-support-policy-owner",
  "artifact_paths": {artifacts},
  "rollback_context": "keep public-production unsupported-fail-closed until every family is ready",
  "captured_at": "2026-05-18T17:28:56Z",
  "necessary_but_not_sufficient": true,
  "policy_artifacts": {{
"support_sla_policy": "{SUPPORT_POLICY_EVIDENCE_DOC}#supportsla-policy",
"support_hours": "{SUPPORT_POLICY_EVIDENCE_DOC}#support-hours",
"escalation_ownership": "{SUPPORT_POLICY_EVIDENCE_DOC}#escalation-ownership",
"customer_release_criteria": "{SUPPORT_POLICY_EVIDENCE_DOC}#customer-release-criteria",
"customer_support_handoff": "{SUPPORT_POLICY_EVIDENCE_DOC}#customer-support-handoff"
  }}
}}"#,
        artifacts = super::evidence_b::json_array(SUPPORT_POLICY_REQUIRED_ARTIFACTS),
    )
}
