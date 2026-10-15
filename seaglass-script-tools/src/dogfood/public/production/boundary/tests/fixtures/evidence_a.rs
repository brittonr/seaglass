use super::super::super::*;
use super::*;

pub(crate) fn deployment_topology_evidence_json(state: EvidenceState<'_>) -> String {
    let family_status = state.family_status;
    let status = state.status;
    debug_assert!(!family_status.is_empty());
    debug_assert!(!status.is_empty());
    format!(
        r##"{{
  "profile": "public-production",
  "family_id": "{DEPLOYMENT_TOPOLOGY_FAMILY_ID}",
  "family_status": "{family_status}",
  "status": "{status}",
  "revision": "synthetic-public-production-revision",
  "environment": "public-production",
  "owner": "synthetic-deployment-topology-owner",
  "artifact_paths": {artifacts},
  "rollback_context": "keep public-production unsupported-fail-closed until every family is ready",
  "review_status": "synthetic-reviewed-redacted-topology-signoff",
  "reviewed_artifact_hashes": "b3:synthetic-redacted-topology-artifact-hash-bundle",
  "target_revision_freshness": "synthetic revision reviewed inside public-production promotion window",
  "captured_at": "2026-05-20T03:33:48Z",
  "redaction_boundary": "hash-only and label-only; no raw production topology material",
  "necessary_but_not_sufficient": true,
  "owner_intake_artifacts": {{
"handoff": "{DEPLOYMENT_TOPOLOGY_INTAKE_DOC}",
"contract": "{DEPLOYMENT_TOPOLOGY_INTAKE_NICKEL}"
  }},
  "topology_artifacts": {{
"production_topology": "{DEPLOYMENT_TOPOLOGY_EVIDENCE_DOC}#production-topology",
"production_domains": "{DEPLOYMENT_TOPOLOGY_EVIDENCE_DOC}#production-domains",
"tls_certificate_renewal_ownership": "{DEPLOYMENT_TOPOLOGY_EVIDENCE_DOC}#tls-and-certificate-renewal-ownership",
"environment_separation": "{DEPLOYMENT_TOPOLOGY_EVIDENCE_DOC}#environment-separation",
"deployment_ownership": "{DEPLOYMENT_TOPOLOGY_EVIDENCE_DOC}#deployment-ownership",
"rollback_context": "{DEPLOYMENT_TOPOLOGY_EVIDENCE_DOC}#rollback-context"
  }}
}}"##,
        artifacts = json_array(DEPLOYMENT_TOPOLOGY_REQUIRED_ARTIFACTS),
    )
}

pub(crate) fn trust_boundaries_evidence_json(state: EvidenceState<'_>) -> String {
    let family_status = state.family_status;
    let status = state.status;
    debug_assert!(!family_status.is_empty());
    debug_assert!(!status.is_empty());
    format!(
        r##"{{
  "profile": "public-production",
  "family_id": "{TRUST_BOUNDARIES_FAMILY_ID}",
  "family_status": "{family_status}",
  "status": "{status}",
  "revision": "synthetic-public-production-revision",
  "environment": "public-production",
  "owner": "synthetic-trust-boundaries-owner",
  "artifact_paths": {artifacts},
  "rollback_context": "keep public-production unsupported-fail-closed until every family is ready",
  "captured_at": "2026-05-20T16:06:54Z",
  "redaction_boundary": "hash-only and label-only; no raw trust boundary material",
  "necessary_but_not_sufficient": true,
  "owner_intake_artifacts": {{
"handoff": "{TRUST_BOUNDARIES_INTAKE_DOC}",
"contract": "{TRUST_BOUNDARIES_INTAKE_NICKEL}"
  }},
  "topology_reference_policy": "deployment topology may be referenced only through redacted labels and hashes",
  "trust_artifacts": {{
"data_flow_boundaries": "{TRUST_BOUNDARIES_EVIDENCE_DOC}#data-flow-boundaries",
"authority_boundaries": "{TRUST_BOUNDARIES_EVIDENCE_DOC}#authority-boundaries",
"identity_authorization_responsibilities": "{TRUST_BOUNDARIES_EVIDENCE_DOC}#identity-and-authorization-responsibilities",
"third_party_service_assumptions": "{TRUST_BOUNDARIES_EVIDENCE_DOC}#third-party-service-assumptions",
"owner_environment_scope": "{TRUST_BOUNDARIES_EVIDENCE_DOC}#owner-and-environment-scope",
"rollback_context": "{TRUST_BOUNDARIES_EVIDENCE_DOC}#rollback-context"
  }}
}}"##,
        artifacts = json_array(TRUST_BOUNDARIES_REQUIRED_ARTIFACTS),
    )
}

pub(crate) fn security_privacy_evidence_json(state: EvidenceState<'_>) -> String {
    let family_status = state.family_status;
    let status = state.status;
    debug_assert!(!family_status.is_empty());
    debug_assert!(!status.is_empty());
    format!(
        r##"{{
  "profile": "public-production",
  "family_id": "{SECURITY_PRIVACY_FAMILY_ID}",
  "family_status": "{family_status}",
  "status": "{status}",
  "revision": "synthetic-public-production-revision",
  "environment": "public-production",
  "owner": "synthetic-security-privacy-owner",
  "artifact_paths": {artifacts},
  "rollback_context": "keep public-production unsupported-fail-closed until every family is ready",
  "captured_at": "2026-05-20T16:30:57Z",
  "necessary_but_not_sufficient": true,
  "redaction_boundary": "redacted-or-hash-only; raw credentials and authority material forbidden",
  "security_privacy_artifacts": {{
"threat_model_scope": "{SECURITY_PRIVACY_EVIDENCE_DOC}#threat-model-scope",
"secret_handling": "{SECURITY_PRIVACY_EVIDENCE_DOC}#secret-handling",
"data_retention_privacy_review": "{SECURITY_PRIVACY_EVIDENCE_DOC}#data-retention-and-privacy-review",
"dependency_advisory_posture": "{SECURITY_PRIVACY_EVIDENCE_DOC}#dependency-and-advisory-posture",
"vulnerability_response_ownership": "{SECURITY_PRIVACY_EVIDENCE_DOC}#vulnerability-response-ownership",
"redaction_boundary": "{SECURITY_PRIVACY_EVIDENCE_DOC}#redaction-boundary",
"owner_environment_scope": "{SECURITY_PRIVACY_EVIDENCE_DOC}#owner-and-environment-scope",
"rollback_context": "{SECURITY_PRIVACY_EVIDENCE_DOC}#rollback-context"
  }}
}}"##,
        artifacts = json_array(SECURITY_PRIVACY_REQUIRED_ARTIFACTS),
    )
}

pub(crate) fn observability_evidence_json(state: EvidenceState<'_>) -> String {
    let family_status = state.family_status;
    let status = state.status;
    debug_assert!(!family_status.is_empty());
    debug_assert!(!status.is_empty());
    format!(
        r##"{{
  "profile": "public-production",
  "family_id": "{OBSERVABILITY_FAMILY_ID}",
  "family_status": "{family_status}",
  "status": "{status}",
  "revision": "synthetic-public-production-revision",
  "environment": "public-production",
  "owner": "synthetic-observability-owner",
  "artifact_paths": {artifacts},
  "rollback_context": "keep public-production unsupported-fail-closed until every family is ready",
  "captured_at": "2026-05-20T19:56:28Z",
  "necessary_but_not_sufficient": true,
  "redaction_boundary": "redacted-or-hash-only; raw logs traces and customer data forbidden",
  "observability_artifacts": {{
"log_coverage": "{OBSERVABILITY_EVIDENCE_DOC}#log-coverage",
"metric_coverage": "{OBSERVABILITY_EVIDENCE_DOC}#metric-coverage",
"trace_coverage": "{OBSERVABILITY_EVIDENCE_DOC}#trace-coverage",
"alert_thresholds": "{OBSERVABILITY_EVIDENCE_DOC}#alert-thresholds",
"dashboard_ownership": "{OBSERVABILITY_EVIDENCE_DOC}#dashboard-ownership",
"customer_impact_reporting": "{OBSERVABILITY_EVIDENCE_DOC}#customer-impact-reporting",
"redaction_boundary": "{OBSERVABILITY_EVIDENCE_DOC}#redaction-boundary",
"owner_environment_scope": "{OBSERVABILITY_EVIDENCE_DOC}#owner-and-environment-scope",
"rollback_context": "{OBSERVABILITY_EVIDENCE_DOC}#rollback-context"
  }}
}}"##,
        artifacts = json_array(OBSERVABILITY_REQUIRED_ARTIFACTS),
    )
}

pub(crate) fn incident_ownership_evidence_json(state: EvidenceState<'_>) -> String {
    let family_status = state.family_status;
    let status = state.status;
    debug_assert!(!family_status.is_empty());
    debug_assert!(!status.is_empty());
    format!(
        r##"{{
  "profile": "public-production",
  "family_id": "{INCIDENT_OWNERSHIP_FAMILY_ID}",
  "family_status": "{family_status}",
  "status": "{status}",
  "revision": "synthetic-public-production-revision",
  "environment": "public-production",
  "owner": "synthetic-incident-ownership-owner",
  "artifact_paths": {artifacts},
  "rollback_context": "keep public-production unsupported-fail-closed until every family is ready",
  "captured_at": "2026-05-20T22:15:32Z",
  "necessary_but_not_sufficient": true,
  "redaction_boundary": "redacted-or-hash-only; private contact and incident material forbidden",
  "incident_ownership_artifacts": {{
"on_call_routing": "{INCIDENT_OWNERSHIP_EVIDENCE_DOC}#on-call-routing",
"incident_playbooks": "{INCIDENT_OWNERSHIP_EVIDENCE_DOC}#incident-playbooks",
"escalation_ownership": "{INCIDENT_OWNERSHIP_EVIDENCE_DOC}#escalation-ownership",
"severity_definitions": "{INCIDENT_OWNERSHIP_EVIDENCE_DOC}#severity-definitions",
"response_drills": "{INCIDENT_OWNERSHIP_EVIDENCE_DOC}#response-drills",
"redaction_boundary": "{INCIDENT_OWNERSHIP_EVIDENCE_DOC}#redaction-boundary",
"owner_environment_scope": "{INCIDENT_OWNERSHIP_EVIDENCE_DOC}#owner-and-environment-scope",
"rollback_context": "{INCIDENT_OWNERSHIP_EVIDENCE_DOC}#rollback-context"
  }}
}}"##,
        artifacts = json_array(INCIDENT_OWNERSHIP_REQUIRED_ARTIFACTS),
    )
}
