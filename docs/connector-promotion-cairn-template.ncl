# Typed template data for connector production-promotion Cairn scaffolds.
# The template is intentionally non-promoting. Production support labels require
# a separate reviewed support-label change after connector-specific evidence passes.
# Active proposal packages are operator-supplied inputs, not shipped historical
# scaffolds. The checker requires a real package under its explicit root and
# fails closed when proposal, design, tasks, spec, blocker or review inputs lack.

let StringList = Array String in

let NonPromotionDefaults = {
  production_supported | Bool,
  eligible_for_promotion | Bool,
  support_label_change_allowed | Bool,
  owner_input_blocker_required | Bool,
} in

let ArtifactSections = {
  proposal | StringList,
  design | StringList,
  tasks | StringList,
  spec | StringList,
  blocker | StringList,
  review_index | StringList,
} in

let ConnectorPromotionCairnTemplate = {
  connector_id | String,
  display_name | String,
  active_change_slug | String,
  promotion_schema | String,
  checker_command | String,
  evidence_families | StringList,
  unsupported_boundaries | StringList,
  owner_input_fields | StringList,
  artifact_sections | ArtifactSections,
  non_promotion_defaults | NonPromotionDefaults,
} in

let NegativeFixture = {
  fixture_id | String,
  connector_id | String,
  mutation | String,
  expected_error_class | String,
} in

let shared_artifact_sections = {
  proposal = ["Summary", "Problem", "Scope", "Non-goals", "Verification plan"],
  design = ["Current surfaces inspected", "Coupling observed", "Design decisions", "Failure model"],
  tasks = ["Phase 1", "Phase 2", "Phase 3", "Phase 4", "Drain status"],
  spec = ["Requirements", "Scenario", "r[plugin-system]"],
  blocker = ["Required owner inputs before continuing", "Next action", "production_supported=false", "eligible_for_promotion=false"],
  review_index = ["Evidence paths", "No production support is claimed"],
} in

let default_non_promotion = {
  production_supported = false,
  eligible_for_promotion = false,
  support_label_change_allowed = false,
  owner_input_blocker_required = true,
} in

{
  schema_version | String = "connector-promotion-cairn-template/v1",
  purpose | String = "Reusable non-promoting Cairn template for connector production-promotion evidence packages",

  shared_template_fields | StringList = [
    "connector_id",
    "display_name",
    "active_change_slug",
    "promotion_schema",
    "checker_command",
    "evidence_families",
    "unsupported_boundaries",
    "owner_input_fields",
    "artifact_sections",
    "non_promotion_defaults",
  ],

  connectors | Array ConnectorPromotionCairnTemplate = [
    {
      connector_id = "s3-object-store",
      display_name = "S3",
      active_change_slug = "capture-s3-production-promotion-evidence",
      promotion_schema = "s3-production-promotion-evidence/v1",
      checker_command = "scripts/assemble-connector-production-evidence.sh && scripts/check-s3-production-promotion-evidence.sh",
      evidence_families = [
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
      ],
      unsupported_boundaries = [
        "data-lake-catalog-integration-denied",
        "broad-bucket-enumeration-denied",
        "root-scan-denied",
      ],
      owner_input_fields = [
        "target revision",
        "environment scope",
        "support owner",
        "object-store authority policy",
        "credential-reference policy",
      ],
      artifact_sections = shared_artifact_sections,
      non_promotion_defaults = default_non_promotion,
    },
    {
      connector_id = "http-webhook",
      display_name = "HTTP/webhook",
      active_change_slug = "capture-http-webhook-production-promotion-evidence",
      promotion_schema = "http-webhook-production-promotion-evidence/v1",
      checker_command = "scripts/check-http-webhook-production-promotion-evidence.sh",
      evidence_families = [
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
      ],
      unsupported_boundaries = [
        "arbitrary-url-denied",
        "broad-egress-denied",
        "public-inbound-webhook-server-denied",
        "exactly-once-denied",
      ],
      owner_input_fields = [
        "target revision",
        "environment scope",
        "support owner",
        "HTTP authority policy",
        "credential-reference policy",
        "response-contract catalog",
      ],
      artifact_sections = shared_artifact_sections,
      non_promotion_defaults = default_non_promotion,
    },
    {
      connector_id = "postgres-database",
      display_name = "Postgres",
      active_change_slug = "capture-postgres-production-promotion-evidence",
      promotion_schema = "postgres-database-production-promotion-evidence/v1",
      checker_command = "scripts/check-postgres-production-promotion-evidence.sh",
      evidence_families = [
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
      ],
      unsupported_boundaries = [
        "arbitrary-sql-denied",
        "broad-catalog-scan-denied",
        "cdc-logical-replication-denied",
        "ddl-dcl-admin-denied",
      ],
      owner_input_fields = [
        "target revision",
        "environment scope",
        "support owner",
        "database authority policy",
        "credential-reference policy",
        "transaction/SLA policy",
      ],
      artifact_sections = shared_artifact_sections,
      non_promotion_defaults = default_non_promotion,
    },
  ],

  positive_fixtures | StringList = [
    "s3-object-store",
    "http-webhook",
    "postgres-database",
  ],

  negative_fixtures | Array NegativeFixture = [
    {
      fixture_id = "missing-connector-specific-evidence-family",
      connector_id = "s3-object-store",
      mutation = "remove credential-handling",
      expected_error_class = "missing evidence family",
    },
    {
      fixture_id = "premature-production-support-wording",
      connector_id = "http-webhook",
      mutation = "set production_supported = true",
      expected_error_class = "premature support defaults",
    },
    {
      fixture_id = "missing-review-index-artifact",
      connector_id = "postgres-database",
      mutation = "remove review_index artifact coverage",
      expected_error_class = "missing artifact coverage",
    },
  ],
}
