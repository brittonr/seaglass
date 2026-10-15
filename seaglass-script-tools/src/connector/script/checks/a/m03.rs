use super::*;

pub fn check_support_artifacts() -> Result<()> {
    crate::connector_support_artifacts::check(&repo_root())
}
pub fn check_duckdb_runtime_split() -> Result<()> {
    debug_assert!(!REQ.is_empty());
    debug_assert!(!PUBLIC_PRODUCTION_UNSUPPORTED_STATUS.is_empty());

    let root = repo_root();
    let t = lower_file(&root, "docs/duckdb-runtime-split.md")?;
    for m in [
        "local static-native duckdb",
        "browser/node duckdb-wasm",
        "motherduck/remote duckdb",
        "no by default",
        "credential-ref only",
        "no raw dsns/tokens",
        "bounded in-memory data or host-approved artifact bytes",
        "default-off host authority",
        "local-only catalog/readiness status",
        "profile-specific runtime, authority, redaction, and default-off live-network proof",
    ] {
        req(MarkerProbe {
            text: &t,
            marker: m,
            context: "DuckDB split doc",
        })?;
    }
    for f in [
        "motherduck_token=",
        "md_token=",
        "password=",
        "duckdb://",
        "motherduck:",
        "authorization:",
        "bearer ",
    ] {
        forbid(MarkerProbe {
            text: &t,
            marker: f,
            context: "DuckDB split doc",
        })?;
    }
    println!("duckdb runtime split passed");
    Ok(())
}
pub fn check_postgres_incremental_strategy() -> Result<()> {
    debug_assert!(!POSTGRES_CONNECTOR_ID.is_empty());
    debug_assert!(!POSTGRES_SUPPORT_TRANSITION_CHANGE.is_empty());

    let root = repo_root();
    let t = lower_file(&root, "docs/postgres-incremental-strategy.md")?;
    for m in [
        "bounded cursor pagination",
        "not cdc/logical replication",
        "full_snapshot",
        "cursor_window",
        "bookmark_resume",
        "postgres-bounded-cursor-pagination",
        "production_supported=true only through the support-label transition",
        "default-off live evidence",
        "opaque bookmark/cursor hash",
        "bounded production/sla support",
        "listen/notify",
        "trigger capture",
        "broad catalog scans",
        "defer",
        "reject for now",
    ] {
        req(MarkerProbe {
            text: &t,
            marker: m,
            context: "Postgres strategy",
        })?;
    }
    for f in [
        "password=",
        "postgres://",
        "postgresql://",
        "connection_string=",
        "authorization:",
        "bearer ",
        "select * from",
        "replication_slot=",
    ] {
        forbid(MarkerProbe {
            text: &t,
            marker: f,
            context: "Postgres strategy",
        })?;
    }
    println!("postgres incremental strategy passed");
    Ok(())
}

pub const HTTP_WEBHOOK_PROMOTION_SCHEMA: &str = "http-webhook-production-promotion-evidence/v1";
#[cfg(test)]
pub const HTTP_WEBHOOK_PROMOTION_CORPUS_SCHEMA: &str =
    "http-webhook-production-promotion-fixture-corpus/v1";
pub const HTTP_WEBHOOK_PROMOTION_TARGET_REVISION: &str =
    "http-webhook-promotion-fixture-revision-redacted";
pub const HTTP_WEBHOOK_PROMOTION_TARGET_ENVIRONMENT: &str = "synthetic-non-production-fixture";
pub const HTTP_WEBHOOK_PROMOTION_NOT_BEFORE: &str = "2026-05-18T00:00:00Z";
pub const HTTP_WEBHOOK_PROMOTION_ACCEPTED_CLASS: &str = "complete-synthetic-redacted";
pub const HTTP_WEBHOOK_PROMOTION_RAW_MARKERS: &[&str] = &[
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
pub const HTTP_WEBHOOK_REQUIRED_EVIDENCE_FAMILIES: &[&str] = &REQ;

pub const POSTGRES_PROMOTION_SCHEMA: &str = "postgres-database-production-promotion-evidence/v1";
#[cfg(test)]
pub const POSTGRES_PROMOTION_CORPUS_SCHEMA: &str =
    "postgres-database-production-promotion-fixture-corpus/v1";
pub const POSTGRES_PROMOTION_TARGET_REVISION: &str = "postgres-promotion-fixture-revision-redacted";
pub const POSTGRES_PROMOTION_TARGET_ENVIRONMENT: &str = "synthetic-non-production-fixture";
pub const POSTGRES_PROMOTION_NOT_BEFORE: &str = "2026-05-18T00:00:00Z";
pub const POSTGRES_PROMOTION_ACCEPTED_CLASS: &str = "complete-synthetic-redacted";
pub const POSTGRES_PROMOTION_RAW_MARKERS: &[&str] = &[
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
pub const POSTGRES_REQUIRED_EVIDENCE_FAMILIES: &[&str] = &[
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
pub const S3_PROMOTION_SCHEMA: &str = "s3-production-promotion-evidence/v1";
#[cfg(test)]
pub const S3_PROMOTION_CORPUS_SCHEMA: &str = "s3-production-promotion-fixture-corpus/v1";
pub const S3_PROMOTION_TARGET_REVISION: &str = "s3-promotion-fixture-revision-redacted";
pub const S3_PROMOTION_TARGET_ENVIRONMENT: &str = "synthetic-non-production-fixture";
pub const S3_PROMOTION_NOT_BEFORE: &str = "2026-05-16T00:00:00Z";
pub const S3_PROMOTION_ACCEPTED_CLASS: &str = "complete-synthetic-redacted";
pub const S3_PROMOTION_SECRET_MARKERS: &[&str] = &[
    "raw_secret_sentinel_do_not_use",
    "access_key=",
    "secret_access_key",
    "session_token=",
    "authorization:",
    "bearer ",
];
pub const S3_PROMOTION_NAMESPACE_MARKERS: &[&str] = &[
    "raw_namespace_object_sentinel_do_not_use",
    "s3://",
    "https://",
    "raw_bucket",
    "raw_object_key",
];
pub const S3_CAPTURE_POLICY_SCHEMA: &str = "s3-production-evidence-capture-policy/v1";
pub const S3_CAPTURE_RECEIPT_SCHEMA: &str = "s3-production-evidence-capture-receipt/v1";
pub const S3_CAPTURE_REASON_BOUND: usize = 16;
pub const S3_REQUIRED_ARTIFACT_FAMILIES: &[&str] = &[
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S3CapturePlan {
    Denied {
        client_effects_allowed: bool,
        reasons: Vec<&'static str>,
    },
    Approved {
        client_effects_allowed: bool,
        allowed_families: Vec<String>,
        max_objects: u64,
        max_bytes: u64,
    },
}

pub fn s3_safe_serialized(value: &serde_json::Value) -> bool {
    debug_assert!(serde_json::to_string(value).is_ok());
    debug_assert!(!S3_CONNECTOR_ID.is_empty());

    let lowered = serde_json::to_string(value)
        .unwrap_or_default()
        .to_lowercase();
    ![
        "access_key=",
        "secret_access_key",
        "session_token=",
        "authorization:",
        "bearer ",
        "password=",
        "token=",
        "secret=",
        "set-cookie:",
        "s3://",
        "http://",
        "https://",
        "raw_bucket",
        "raw_prefix",
        "raw_object_key",
        "raw_endpoint",
        "raw_payload",
        "raw_schema",
        "raw_bookmark",
        "idempotency_token=",
        "unrestricted namespace",
    ]
    .iter()
    .any(|marker| lowered.contains(marker))
}

pub fn require_object<'a>(
    value: &'a serde_json::Value,
    key: &str,
) -> Result<&'a serde_json::Map<String, serde_json::Value>> {
    value
        .get(key)
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| format!("missing object {key}"))
}

pub fn require_positive_u64(value: &serde_json::Value, key: &str) -> Result<u64> {
    value
        .get(key)
        .and_then(serde_json::Value::as_u64)
        .filter(|number| *number > 0)
        .ok_or_else(|| format!("missing positive integer {key}"))
}

pub fn optional_false(value: &serde_json::Map<String, serde_json::Value>, key: &str) -> bool {
    value
        .get(key)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

pub fn contains_any_marker(text: &str, markers: &[&str]) -> bool {
    markers.iter().any(|marker| text.contains(marker))
}
