pub(super) const TEMPLATE_PATH: &str = "docs/connector-promotion-cairn-template.ncl";
pub(super) const ACTIVE_CHANGE_DIR: &str = ".cairn/changes";
pub(super) const PLUGIN_SPEC_PATH: &str = "specs/plugin-system/spec.md";

pub(super) const TEMPLATE_MARKERS: &[&str] = &[
    "ConnectorPromotionCairnTemplate",
    "non_promotion_defaults",
    "production_supported = false",
    "eligible_for_promotion = false",
    "owner_input_fields",
    "artifact_sections",
    "positive_fixtures",
    "negative_fixtures",
];
pub(super) const PROPOSAL_MARKERS: &[&str] = &[
    "## Summary",
    "## Problem",
    "## Scope",
    "## Non-goals",
    "## Verification plan",
];
pub(super) const DESIGN_MARKERS: &[&str] = &["## Design decisions", "## Failure model"];
pub(super) const TASK_MARKERS: &[&str] = &[
    "## Phase 1",
    "## Phase 2",
    "## Phase 3",
    "## Phase 4",
    "## Drain status",
];
pub(super) const SPEC_MARKERS: &[&str] = &["## Requirements", "#### Scenario:", "r[plugin-system."];
pub(super) const BLOCKER_MARKERS: &[&str] = &[
    "## Required owner inputs before continuing",
    "## Next action",
    "production_supported=false",
    "eligible_for_promotion=false",
];
pub(super) const REVIEW_INDEX_MARKERS: &[&str] =
    &["## Evidence paths", "No production support is claimed"];

pub(super) const S3_EVIDENCE_FAMILIES: &[&str] = &[
    "target-revision-environment",
    "release-policy",
    "support-owner-freshness",
    "schema-discovery",
    "credential-handling",
    "network-policy",
    "retry-timeout-idempotency",
    "incremental-read-semantics",
    "write-transaction-semantics",
    "receipt-redaction",
    "observability",
    "negative-fail-closed",
    "live-evidence",
    "rollback-plan",
];
pub(super) const HTTP_EVIDENCE_FAMILIES: &[&str] = &[
    "target-revision-environment",
    "release-policy",
    "support-owner-freshness",
    "response-contract-catalog",
    "credential-reference-policy",
    "network-policy",
    "timeout-retry-idempotency-policy",
    "pagination-domain-semantics",
    "sink-delivery-boundaries",
    "receipt-redaction",
    "observability-support",
    "negative-fail-closed-receipts",
];
pub(super) const POSTGRES_EVIDENCE_FAMILIES: &[&str] = &[
    "target-revision-environment",
    "release-policy",
    "support-owner-freshness",
    "transaction-sla-envelope",
    "schema-discovery-contract",
    "source-incrementality-contract",
    "sink-write-transaction-contract",
    "credential-reference-policy",
    "network-policy",
    "timeout-retry-idempotency-policy",
    "observability-artifacts",
    "rollback-runbook-artifacts",
    "negative-fail-closed-receipts",
];

const S3_UNSUPPORTED_BOUNDARIES: &[&str] = &[
    "data-lake-catalog-integration-denied",
    "broad-bucket-enumeration-denied",
    "root-scan-denied",
];
const HTTP_UNSUPPORTED_BOUNDARIES: &[&str] = &[
    "arbitrary-url-denied",
    "broad-egress-denied",
    "public-inbound-webhook-server-denied",
    "exactly-once-denied",
];
const POSTGRES_UNSUPPORTED_BOUNDARIES: &[&str] = &[
    "arbitrary-sql-denied",
    "broad-catalog-scan-denied",
    "cdc-logical-replication-denied",
    "ddl-dcl-admin-denied",
];
const S3_OWNER_INPUT_FIELDS: &[&str] = &[
    "target revision",
    "environment scope",
    "support owner",
    "object-store authority policy",
    "credential-reference policy",
];
const HTTP_OWNER_INPUT_FIELDS: &[&str] = &[
    "target revision",
    "environment scope",
    "support owner",
    "HTTP authority policy",
    "credential-reference policy",
    "response-contract catalog",
];
const POSTGRES_OWNER_INPUT_FIELDS: &[&str] = &[
    "target revision",
    "environment scope",
    "support owner",
    "database authority policy",
    "credential-reference policy",
    "transaction/SLA policy",
];

pub(super) const MAX_EVIDENCE_FAMILY_COUNT: usize = 14;
pub(super) const MAX_UNSUPPORTED_BOUNDARY_COUNT: usize = 4;
pub(super) const MAX_OWNER_INPUT_FIELD_COUNT: usize = 6;

pub(super) const CONNECTOR_CASES: &[Case<'static>] = &[
    Case {
        connector_id: "s3-object-store",
        display_name: "S3",
        active_change_slug: "capture-s3-production-promotion-evidence",
        promotion_schema: "s3-production-promotion-evidence/v1",
        checker_command: "scripts/assemble-connector-production-evidence.sh && scripts/check-s3-production-promotion-evidence.sh",
        evidence_families: S3_EVIDENCE_FAMILIES,
        unsupported_boundaries: S3_UNSUPPORTED_BOUNDARIES,
        owner_input_fields: S3_OWNER_INPUT_FIELDS,
    },
    Case {
        connector_id: "http-webhook",
        display_name: "HTTP/webhook",
        active_change_slug: "capture-http-webhook-production-promotion-evidence",
        promotion_schema: "http-webhook-production-promotion-evidence/v1",
        checker_command: "scripts/check-http-webhook-production-promotion-evidence.sh",
        evidence_families: HTTP_EVIDENCE_FAMILIES,
        unsupported_boundaries: HTTP_UNSUPPORTED_BOUNDARIES,
        owner_input_fields: HTTP_OWNER_INPUT_FIELDS,
    },
    Case {
        connector_id: "postgres-database",
        display_name: "Postgres",
        active_change_slug: "capture-postgres-production-promotion-evidence",
        promotion_schema: "postgres-database-production-promotion-evidence/v1",
        checker_command: "scripts/check-postgres-production-promotion-evidence.sh",
        evidence_families: POSTGRES_EVIDENCE_FAMILIES,
        unsupported_boundaries: POSTGRES_UNSUPPORTED_BOUNDARIES,
        owner_input_fields: POSTGRES_OWNER_INPUT_FIELDS,
    },
];

#[derive(Debug, Clone, Copy)]
pub(super) struct Case<'a> {
    pub(super) connector_id: &'a str,
    pub(super) display_name: &'a str,
    pub(super) active_change_slug: &'a str,
    pub(super) promotion_schema: &'a str,
    pub(super) checker_command: &'a str,
    pub(super) evidence_families: &'a [&'a str],
    pub(super) unsupported_boundaries: &'a [&'a str],
    pub(super) owner_input_fields: &'a [&'a str],
}
