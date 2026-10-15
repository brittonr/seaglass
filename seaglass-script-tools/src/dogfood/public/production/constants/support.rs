use super::super::*;

pub(crate) const SUPPORT_POLICY_REQUIRED_COMPONENTS: &[&str] = &[
    "support_sla_policy",
    "support_hours",
    "escalation_ownership",
    "customer_release_criteria",
    "customer_support_handoff",
];
pub(crate) const SUPPORT_POLICY_REQUIRED_ARTIFACTS: &[&str] =
    &[SUPPORT_POLICY_EVIDENCE_DOC, SUPPORT_POLICY_EVIDENCE_JSON];
pub(crate) const DEPLOYMENT_TOPOLOGY_REQUIRED_ARTIFACTS: &[&str] = &[
    DEPLOYMENT_TOPOLOGY_EVIDENCE_DOC,
    DEPLOYMENT_TOPOLOGY_EVIDENCE_JSON,
    DEPLOYMENT_TOPOLOGY_INTAKE_DOC,
    DEPLOYMENT_TOPOLOGY_INTAKE_NICKEL,
];
pub(crate) const DEPLOYMENT_TOPOLOGY_REQUIRED_COMPONENTS: &[&str] = &[
    "production_topology",
    "production_domains",
    "tls_certificate_renewal_ownership",
    "environment_separation",
    "deployment_ownership",
    "rollback_context",
];
pub(crate) const DEPLOYMENT_TOPOLOGY_OWNER_INTAKE_COMPONENTS: &[&str] = &["handoff", "contract"];
pub(crate) const DEPLOYMENT_TOPOLOGY_INTAKE_MARKERS: &[&str] = &[
    "owner-intake-only",
    "deployment-topology not-ready",
    "public-production unsupported-fail-closed",
    "owner-intake.ncl",
    "target revision",
    "review status",
    "artifact paths",
    "freshness policy",
    "necessary but not sufficient",
    "production topology",
    "production domains",
    "tls and certificate-renewal ownership",
    "environment separation",
    "deployment ownership",
    "rollback context",
    "redaction boundary",
    "non-substitution boundary",
    "local/container",
    "support-bundle",
    "assembler-only",
];
pub(crate) const TRUST_BOUNDARIES_REQUIRED_ARTIFACTS: &[&str] = &[
    TRUST_BOUNDARIES_EVIDENCE_DOC,
    TRUST_BOUNDARIES_EVIDENCE_JSON,
    TRUST_BOUNDARIES_INTAKE_DOC,
    TRUST_BOUNDARIES_INTAKE_NICKEL,
];
pub(crate) const TRUST_BOUNDARIES_REQUIRED_COMPONENTS: &[&str] = &[
    "data_flow_boundaries",
    "authority_boundaries",
    "identity_authorization_responsibilities",
    "third_party_service_assumptions",
    "owner_environment_scope",
    "rollback_context",
];
pub(crate) const TRUST_BOUNDARIES_OWNER_INTAKE_COMPONENTS: &[&str] = &["handoff", "contract"];
pub(crate) const TRUST_BOUNDARIES_INTAKE_MARKERS: &[&str] = &[
    "owner-intake-only",
    "trust-boundaries not-ready",
    "public-production unsupported-fail-closed",
    "owner-intake.ncl",
    "target revision",
    "review status",
    "artifact paths",
    "freshness policy",
    "necessary but not sufficient",
    "deployment-topology references",
    "redacted topology labels",
    "data-flow boundaries",
    "authority boundaries",
    "identity and authorization responsibilities",
    "third-party service assumptions",
    "owner and environment scope",
    "rollback context",
    "redaction boundary",
    "non-substitution boundary",
    "local/container",
    "support-bundle",
    "assembler-only",
];
