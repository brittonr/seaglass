pub(super) const ACCEPTED_CLASS: &str = "complete-synthetic-redacted";
pub(super) const TARGET_ENVIRONMENT: &str = "synthetic-non-production-fixture";
pub(super) const POSTGRES_PROMOTION_SCHEMA: &str =
    "postgres-database-production-promotion-evidence/v1";
pub(super) const POSTGRES_PROMOTION_CORPUS_SCHEMA: &str =
    "postgres-database-production-promotion-fixture-corpus/v1";
pub(super) const POSTGRES_PROMOTION_TARGET_REVISION: &str =
    "postgres-promotion-fixture-revision-redacted";
pub(super) const POSTGRES_PROMOTION_NOT_BEFORE: &str = "2026-05-18T00:00:00Z";
pub(super) const HTTP_WEBHOOK_PROMOTION_SCHEMA: &str =
    "http-webhook-production-promotion-evidence/v1";
pub(super) const HTTP_WEBHOOK_PROMOTION_CORPUS_SCHEMA: &str =
    "http-webhook-production-promotion-fixture-corpus/v1";
pub(super) const HTTP_WEBHOOK_PROMOTION_TARGET_REVISION: &str =
    "http-webhook-promotion-fixture-revision-redacted";
pub(super) const HTTP_WEBHOOK_PROMOTION_NOT_BEFORE: &str = "2026-05-18T00:00:00Z";
pub(super) const S3_PROMOTION_SCHEMA: &str = "s3-production-promotion-evidence/v1";
pub(super) const S3_PROMOTION_CORPUS_SCHEMA: &str = "s3-production-promotion-fixture-corpus/v1";
pub(super) const S3_PROMOTION_TARGET_REVISION: &str = "s3-promotion-fixture-revision-redacted";
pub(super) const S3_PROMOTION_NOT_BEFORE: &str = "2026-05-16T00:00:00Z";

pub(super) const HTTP_WEBHOOK_REQUIRED_EVIDENCE_FAMILIES: &[&str] = &[
    "schema-discovery",
    "credential-handling",
    "network-policy",
    "retry-timeout-idempotency",
    "incremental-read-semantics",
    "write-transaction-semantics",
    "receipt-redaction",
    "observability",
    "negative-fail-closed",
];

pub(super) const POSTGRES_REQUIRED_EVIDENCE_FAMILIES: &[&str] = &[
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

pub(super) const S3_REQUIRED_ARTIFACT_FAMILIES: &[&str] = &[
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
    "release-policy",
    "rollback-plan",
    "support-owner",
];

pub(super) const POSTGRES_CONNECTOR_ID: &str = "postgres-database";
pub(super) const HTTP_WEBHOOK_CONNECTOR_ID: &str = "http-webhook";
pub(super) const S3_CONNECTOR_ID: &str = "s3-object-store";

pub(super) const POSTGRES_RAW_AUTHORITY_MARKERS: &[&str] = &[
    "raw_secret_sentinel_do_not_use",
    "password=",
    "secret=",
    "token=",
    "authorization:",
    "bearer ",
    "set-cookie:",
    "postgres://",
    "postgresql://",
    "connection_string=",
    "raw_dsn",
    "raw_endpoint",
    "raw_credential",
    "raw_sql",
    "raw_cursor",
    "raw_bookmark",
    "raw_table_data",
    "http://",
    "https://",
];

pub(super) const HTTP_WEBHOOK_RAW_AUTHORITY_MARKERS: &[&str] = &[
    "raw_secret_sentinel_do_not_use",
    "authorization:",
    "bearer ",
    "api_key=",
    "password=",
    "secret=",
    "set-cookie:",
    "raw_header",
    "raw_request_body",
    "raw_response_body",
    "raw_page_token",
    "http://",
    "https://",
];

pub(super) const S3_RAW_SECRET_MARKERS: &[&str] = &[
    "raw_secret_sentinel_do_not_use",
    "access_key=",
    "secret_access_key",
    "session_token=",
    "authorization:",
    "bearer ",
];

pub(super) const S3_RAW_NAMESPACE_MARKERS: &[&str] = &[
    "raw_namespace_object_sentinel_do_not_use",
    "s3://",
    "https://",
    "raw_bucket",
    "raw_object_key",
];

pub(super) const S3_REQUIRED_DOC_MARKERS: &[&str] = &[
    "data lake catalog integration",
    "broad bucket enumeration",
    "root scans",
    "raw access keys",
    "production_supported=false",
    "eligible_for_promotion=true",
];

pub(super) const S3_FORBIDDEN_DOC_MARKERS: &[&str] = &[
    "access_key=",
    "secret_access_key",
    "session_token=",
    "password=",
    "authorization:",
    "bearer ",
    "https://",
    "s3://",
    "data_lake_supported=true",
];

pub(super) const POSTGRES_APPROVED_WRITE_MODES: &[&str] = &["append", "overwrite", "upsert"];
pub(super) const POSTGRES_TRANSACTION_SLA_TEXT_FIELDS: &[&str] = &[
    "owner",
    "captured_at",
    "freshness_policy",
    "transaction_mode",
    "timeout_policy",
    "retry_backoff_policy",
    "idempotency_policy",
    "rollback_policy",
    "slo_sla_metadata_hash",
    "schema_hash_policy",
];
pub(super) const POSTGRES_TRANSACTION_SLA_LIMIT_FIELDS: &[&str] = &["max_rows", "max_bytes"];
pub(super) const POSTGRES_HASH_CONTRACT_KEYS: &[&str] = &[
    "schema_discovery_contract",
    "source_incrementality_contract",
    "sink_write_transaction_contract",
];
pub(super) const HTTP_RESPONSE_REQUIRED_TEXT_FIELDS: &[&str] = &[
    "contract_id",
    "template_id",
    "endpoint_id",
    "response_shape_id",
    "envelope",
    "schema_hash",
    "status_policy",
    "content_type",
    "pagination_mode",
    "drift_policy",
    "owner",
    "captured_at",
];
pub(super) const HTTP_ALLOWED_PAGINATION_MODES: &[&str] = &["none", "page_token", "cursor"];
