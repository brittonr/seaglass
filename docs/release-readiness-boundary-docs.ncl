let shared_boundary = import "readiness-boundary-contract.ncl" in
let shared_profile_guard = shared_boundary.profile_guard in
let shared_redaction_policy = shared_boundary.redaction_policy in
let shared_release_non_substitution_inputs = shared_boundary.release_non_substitution_inputs in
let ConnectorSupportSlice = {
  id | String,
  name | String,
  supported_slice | String,
  evidence_boundary | String,
  default_live_access | String,
  unsupported_label | String,
  unsupported_adjacent_capabilities | String,
} in
let PublicProductionBoundary = {
  status | String,
  required_by_default | Bool,
  gate | String,
  required_completion_rule | String,
  evidence_replacements | Array String,
  non_substitution_inputs | Array String,
} in
let ConnectorStateBoundary = {
  eligibility_state | String,
  support_state | String,
  public_production_state | String,
} in
let RedactionPolicy = {
  repo_owned_evidence | String,
  forbidden_repo_material | Array String,
} in
let ReleaseReadinessBoundaryDocs = {
  intro | String,
  support_status | String,
  connector_state_boundary | ConnectorStateBoundary,
  connectors | Array ConnectorSupportSlice,
  public_production_boundary | PublicProductionBoundary,
  operator_summary_handoff | String,
  redaction_policy | RedactionPolicy,
  verification_rails | Array String,
  redaction_boundary | String,
} in
{
  intro = "This release-facing scope summarizes current connector support after the reviewed S3, HTTP/webhook, and Postgres support-label transitions. It is rendered from `docs/release-readiness-boundary-docs.ncl`.",
  support_status = "bounded connector support only",
  connector_state_boundary = {
    eligibility_state = "checker evidence eligibility",
    support_state = "reviewed connector support-label transition",
    public_production_state = "public-production readiness",
  },
  connectors = [
    {
      id = "s3-object-store",
      name = "S3-compatible object store",
      unsupported_label = "S3",
      supported_slice = "Host-approved S3-compatible source/sink operations with bounded endpoint, region, bucket, prefix/key, payload, format, listing/bookmark, write-mode, idempotency, timeout/retry, and redacted receipt policy.",
      evidence_boundary = "Checker-accepted `s3-production-promotion-evidence/v1` consumed by `promote-s3-object-store-to-production`.",
      default_live_access = "Off by default; `SEAGLASS_S3_LIVE_SMOKE=1` is operator-owned smoke evidence only.",
      unsupported_adjacent_capabilities = "unrestricted bucket listing, root scans, arbitrary prefixes or object keys, bucket administration, IAM/KMS operations, lifecycle/eventing/replication behavior, object payload capture beyond bounded data-plane reads, or data-lake/table-format integration",
    },
    {
      id = "http-webhook",
      name = "HTTP/webhook",
      unsupported_label = "HTTP/webhook",
      supported_slice = "Host-approved request-template source/sink operations with bounded endpoint id, method, content-type, response contract, pagination/domain scope, payload/status, idempotency, timeout/retry, and redacted receipt policy.",
      evidence_boundary = "Checker-accepted `http-webhook-production-promotion-evidence/v1` consumed by `promote-http-webhook-to-production`.",
      default_live_access = "Off by default; `SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1` is operator-owned smoke evidence only.",
      unsupported_adjacent_capabilities = "arbitrary URLs, broad internet egress, server administration, browser/CORS/OAuth flows, public inbound webhook server behavior, streaming, scraping, crawling, polling, unsupported pagination/domain claims, or exactly-once delivery guarantees",
    },
    {
      id = "postgres-database",
      name = "Postgres database",
      unsupported_label = "Postgres",
      supported_slice = "Host-approved Postgres source/sink operations with bounded endpoint/database/schema/table/query-hash, cursor/bookmark policy, row-codec write policy, transaction/SLA envelope, timeout/retry/idempotency, and redacted receipt policy.",
      evidence_boundary = "Checker-accepted `postgres-database-production-promotion-evidence/v1` consumed by `promote-postgres-database-to-production`.",
      default_live_access = "Off by default; `SEAGLASS_POSTGRES_LIVE_SMOKE=1` and `SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1` are operator-owned smoke evidence only.",
      unsupported_adjacent_capabilities = "raw credential or DSN parameters, arbitrary SQL, multi-statement SQL, DDL, DCL, admin commands, stored procedures, triggers, extension loading, LISTEN/NOTIFY, CDC/logical replication, broad catalog scans, arbitrary merge SQL, or broad writes outside the accepted transaction/SLA envelope",
    },
  ],
  operator_summary_handoff = "`scripts/check-connector-readiness-summary.sh --summary` is the release-facing operator summary for connector-local support. It separates checker evidence eligibility, reviewed connector support labels, default-off live-smoke status, and public-production fail-closed status. Its JSON includes hash-only receipt fields and next actions for accepted, denied, missing-capability, unsupported, and default-off states. Those fields are diagnostic/operator handoff only; they do not expand supported connector breadth and do not substitute for public-production evidence.",
  public_production_boundary = {
    status = shared_profile_guard.public_production_status,
    required_by_default = shared_profile_guard.required_by_default,
    gate = shared_profile_guard.gate,
    required_completion_rule = "until every public-production evidence family is complete for the same target revision and a separate reviewed promotion change updates that profile",
    evidence_replacements = [
      "support/SLA policy evidence for a public-production release",
      "deployment topology, domains, TLS/cert renewal, and environment-separation evidence",
      "trust-boundary and identity/authorization evidence",
      "security/privacy review evidence",
      "production observability, alerting, incident ownership, backup/restore/DR, rollback/upgrade/migration, capacity/load, release criteria, or customer-support handoff evidence",
    ],
    non_substitution_inputs = shared_release_non_substitution_inputs,
  },
  redaction_policy = shared_redaction_policy,
  verification_rails = [
    "scripts/check-release-readiness-boundary-docs.sh",
    "scripts/check-connector-readiness.sh",
    "scripts/check-dogfood-public-production-boundary.sh",
    "scripts/check-public-production-readiness-views.sh",
    "cargo test -p seaglass-script-tools release_readiness_boundary_docs --lib",
    "cargo test -p seaglass-script-tools dogfood_public_production_boundary --lib",
    "cairn validate --root .",
  ],
  redaction_boundary = "The checks above validate the supported connector slices and require external owner-provided public-production evidence, which is not shipped, without live connector credentials, live network access, raw endpoints, raw object keys, raw SQL, request or response bodies, headers, cookies, DSNs, token material, customer identifiers, or private operational material.",
} | ReleaseReadinessBoundaryDocs
