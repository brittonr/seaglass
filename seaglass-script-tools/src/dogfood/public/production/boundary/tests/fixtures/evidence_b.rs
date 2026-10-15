use super::super::super::*;

pub(crate) fn backup_restore_dr_evidence_json(state: super::EvidenceState<'_>) -> String {
    let family_status = state.family_status;
    let status = state.status;
    debug_assert!(!family_status.is_empty());
    debug_assert!(!status.is_empty());
    format!(
        r##"{{
  "profile": "public-production",
  "family_id": "{BACKUP_RESTORE_DR_FAMILY_ID}",
  "family_status": "{family_status}",
  "status": "{status}",
  "revision": "synthetic-public-production-revision",
  "environment": "public-production",
  "owner": "synthetic-backup-restore-dr-owner",
  "artifact_paths": {artifacts},
  "rollback_context": "keep public-production unsupported-fail-closed until every family is ready",
  "captured_at": "2026-05-20T23:00:28Z",
  "necessary_but_not_sufficient": true,
  "redaction_boundary": "redacted-or-hash-only; backup locations secrets keys and customer exports forbidden",
  "backup_restore_disaster_recovery_artifacts": {{
"backup_scope": "{BACKUP_RESTORE_DR_EVIDENCE_DOC}#backup-scope",
"restore_drills": "{BACKUP_RESTORE_DR_EVIDENCE_DOC}#restore-drills",
"recovery_point_objectives": "{BACKUP_RESTORE_DR_EVIDENCE_DOC}#recovery-point-objectives",
"recovery_time_objectives": "{BACKUP_RESTORE_DR_EVIDENCE_DOC}#recovery-time-objectives",
"disaster_recovery_ownership": "{BACKUP_RESTORE_DR_EVIDENCE_DOC}#disaster-recovery-ownership",
"redaction_boundary": "{BACKUP_RESTORE_DR_EVIDENCE_DOC}#redaction-boundary",
"owner_environment_scope": "{BACKUP_RESTORE_DR_EVIDENCE_DOC}#owner-and-environment-scope",
"rollback_context": "{BACKUP_RESTORE_DR_EVIDENCE_DOC}#rollback-context"
  }}
}}"##,
        artifacts = json_array(BACKUP_RESTORE_DR_REQUIRED_ARTIFACTS),
    )
}

pub(crate) fn rollback_upgrade_migrations_evidence_json(state: super::EvidenceState<'_>) -> String {
    let family_status = state.family_status;
    let status = state.status;
    debug_assert!(!family_status.is_empty());
    debug_assert!(!status.is_empty());
    format!(
        r##"{{
  "profile": "public-production",
  "family_id": "{ROLLBACK_UPGRADE_MIGRATIONS_FAMILY_ID}",
  "family_status": "{family_status}",
  "status": "{status}",
  "revision": "synthetic-public-production-revision",
  "environment": "public-production",
  "owner": "synthetic-rollback-upgrade-migrations-owner",
  "artifact_paths": {artifacts},
  "rollback_context": "keep public-production unsupported-fail-closed until every family is ready",
  "captured_at": "2026-05-21T00:02:04Z",
  "necessary_but_not_sufficient": true,
  "redaction_boundary": "redacted-or-hash-only; rollback secrets private migration logs and customer exports forbidden",
  "rollback_upgrade_migrations_artifacts": {{
"rollback_plans": "{ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_DOC}#rollback-plans",
"upgrade_compatibility": "{ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_DOC}#upgrade-compatibility",
"migration_rehearsal_evidence": "{ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_DOC}#migration-rehearsal-evidence",
"failure_mode_coverage": "{ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_DOC}#failure-mode-coverage",
"redaction_boundary": "{ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_DOC}#redaction-boundary",
"owner_environment_scope": "{ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_DOC}#owner-and-environment-scope",
"rollback_context": "{ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_DOC}#rollback-context"
  }}
}}"##,
        artifacts = json_array(ROLLBACK_UPGRADE_MIGRATIONS_REQUIRED_ARTIFACTS),
    )
}

pub(crate) fn capacity_performance_load_evidence_json(state: super::EvidenceState<'_>) -> String {
    let family_status = state.family_status;
    let status = state.status;
    debug_assert!(!family_status.is_empty());
    debug_assert!(!status.is_empty());
    format!(
        r##"{{
  "profile": "public-production",
  "family_id": "{CAPACITY_PERFORMANCE_LOAD_FAMILY_ID}",
  "family_status": "{family_status}",
  "status": "{status}",
  "revision": "synthetic-public-production-revision",
  "environment": "public-production",
  "owner": "synthetic-capacity-performance-load-owner",
  "artifact_paths": {artifacts},
  "rollback_context": "keep public-production unsupported-fail-closed until every family is ready",
  "captured_at": "2026-05-21T23:16:32Z",
  "necessary_but_not_sufficient": true,
  "redaction_boundary": "redacted-or-hash-only; raw load logs performance traces and customer exports forbidden",
  "capacity_performance_load_artifacts": {{
"capacity_model": "{CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC}#capacity-model",
"load_performance_targets": "{CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC}#load-performance-targets",
"saturation_behavior": "{CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC}#saturation-behavior",
"resource_cost_limits": "{CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC}#resource-cost-limits",
"failure_criteria": "{CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC}#failure-criteria",
"redaction_boundary": "{CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC}#redaction-boundary",
"owner_environment_scope": "{CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC}#owner-and-environment-scope",
"rollback_context": "{CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC}#rollback-context"
  }}
}}"##,
        artifacts = json_array(CAPACITY_PERFORMANCE_LOAD_REQUIRED_ARTIFACTS),
    )
}

pub(crate) fn release_criteria_evidence_json(state: super::EvidenceState<'_>) -> String {
    let family_status = state.family_status;
    let status = state.status;
    debug_assert!(!family_status.is_empty());
    debug_assert!(!status.is_empty());
    format!(
        r##"{{
  "profile": "public-production",
  "family_id": "{RELEASE_CRITERIA_FAMILY_ID}",
  "family_status": "{family_status}",
  "status": "{status}",
  "revision": "synthetic-public-production-revision",
  "environment": "public-production",
  "owner": "synthetic-release-criteria-owner",
  "artifact_paths": {artifacts},
  "rollback_context": "keep public-production unsupported-fail-closed until every family is ready",
  "captured_at": "2026-06-05T00:00:00Z",
  "necessary_but_not_sufficient": true,
  "non_promoting": true,
  "redaction_boundary": "redacted-or-hash-only; private release signoff and customer material forbidden",
  "release_artifacts": {{
"target_revision": "{RELEASE_CRITERIA_EVIDENCE_DOC}#target-revision",
"go_no_go_criteria": "{RELEASE_CRITERIA_EVIDENCE_DOC}#go-no-go-criteria",
"acceptance_signoff": "{RELEASE_CRITERIA_EVIDENCE_DOC}#acceptance-sign-off",
"monitoring_window": "{RELEASE_CRITERIA_EVIDENCE_DOC}#post-release-monitoring-window",
"rollback_context": "{RELEASE_CRITERIA_EVIDENCE_DOC}#rollback-context",
"freshness_metadata": "{RELEASE_CRITERIA_EVIDENCE_DOC}#freshness-and-redaction",
"redaction_boundary": "{RELEASE_CRITERIA_EVIDENCE_DOC}#redaction-boundary"
  }}
}}"##,
        artifacts = json_array(RELEASE_CRITERIA_REQUIRED_ARTIFACTS),
    )
}

pub(crate) fn customer_support_handoff_evidence_json(state: super::EvidenceState<'_>) -> String {
    let family_status = state.family_status;
    let status = state.status;
    debug_assert!(!family_status.is_empty());
    debug_assert!(!status.is_empty());
    format!(
        r##"{{
  "profile": "public-production",
  "family_id": "{CUSTOMER_SUPPORT_HANDOFF_FAMILY_ID}",
  "family_status": "{family_status}",
  "status": "{status}",
  "revision": "synthetic-public-production-revision",
  "environment": "public-production",
  "owner": "synthetic-customer-support-handoff-owner",
  "artifact_paths": {artifacts},
  "rollback_context": "keep public-production unsupported-fail-closed until every family is ready",
  "captured_at": "2026-06-05T00:00:00Z",
  "necessary_but_not_sufficient": true,
  "non_promoting": true,
  "redaction_boundary": "redacted-or-hash-only; private support contacts and customer material forbidden",
  "customer_support_handoff_artifacts": {{
"known_issues": "{CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_DOC}#known-issues",
"support_routing": "{CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_DOC}#support-routing",
"escalation_contacts": "{CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_DOC}#escalation-contacts",
"handoff_materials": "{CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_DOC}#handoff-materials",
"redaction_boundary": "{CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_DOC}#redaction-boundary",
"owner_environment_scope": "{CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_DOC}#owner-and-environment-scope",
"rollback_context": "{CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_DOC}#rollback-context"
  }}
}}"##,
        artifacts = json_array(CUSTOMER_SUPPORT_HANDOFF_REQUIRED_ARTIFACTS),
    )
}

pub(crate) fn json_array(values: &[&str]) -> String {
    let values = values
        .iter()
        .map(|value| format!(r#""{value}""#))
        .collect::<Vec<_>>()
        .join(", ");
    format!("[{values}]")
}
