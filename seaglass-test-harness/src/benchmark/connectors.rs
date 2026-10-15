//! Pure validation for redacted benchmark connector receipts.

const S3_PROFILE: &str = "s3-nyc-tlc";
const POSTGRES_PROFILE: &str = "postgres-tpch";
const PASSED_STATUS: &str = "passed";
const MIN_ROW_COUNT: u64 = 1;
const MAX_DURATION_MS: u64 = 3_600_000;
const REQUIRED_HASH_FIELDS: &[&str] = &[
    "endpoint_hash",
    "dataset_hash",
    "object_or_schema_hash",
    "credential_ref_hash",
];
const FORBIDDEN_MARKERS: &[&str] = &[
    "s3://",
    "postgres://",
    "postgresql://",
    "password",
    "secret",
    "token",
    "authorization",
    "connection_string",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchmarkConnectorReceiptSummary {
    pub profile: String,
    pub row_count: u64,
    pub duration_ms: u64,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum BenchmarkConnectorReceiptError {
    #[error("invalid benchmark connector receipt JSON: {0}")]
    InvalidJson(String),
    #[error("missing benchmark connector receipt field: {0}")]
    MissingField(&'static str),
    #[error("invalid benchmark connector receipt field: {0}")]
    InvalidField(&'static str),
    #[error("invalid benchmark connector digest: {0}")]
    InvalidDigest(crate::connector_evidence_digest::ConnectorEvidenceDigestError),
    #[error("benchmark connector receipt contains raw material marker: {0}")]
    RawMaterial(&'static str),
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "receipt validation returns structured errors while positive and negative tests assert every policy branch"
    )
)]
pub fn validate_benchmark_connector_receipt(
    receipt_json: &str,
) -> Result<BenchmarkConnectorReceiptSummary, BenchmarkConnectorReceiptError> {
    if let Some(marker) = forbidden_marker(receipt_json) {
        return Err(BenchmarkConnectorReceiptError::RawMaterial(marker));
    }
    let receipt: serde_json::Value = serde_json::from_str(receipt_json)
        .map_err(|error| BenchmarkConnectorReceiptError::InvalidJson(error.to_string()))?;
    let profile = required_string(&receipt, "profile")?;
    if !matches!(profile, S3_PROFILE | POSTGRES_PROFILE) {
        return Err(BenchmarkConnectorReceiptError::InvalidField("profile"));
    }
    if required_string(&receipt, "status")? != PASSED_STATUS {
        return Err(BenchmarkConnectorReceiptError::InvalidField("status"));
    }
    let digest_contract =
        crate::connector_evidence_digest::ConnectorEvidenceDigestContract::from_receipt(&receipt)
            .map_err(BenchmarkConnectorReceiptError::InvalidDigest)?;
    for field in REQUIRED_HASH_FIELDS {
        digest_contract
            .validate_digest_field(&receipt, field)
            .map_err(BenchmarkConnectorReceiptError::InvalidDigest)?;
    }
    let row_count = required_u64(&receipt, "row_count")?;
    let duration_ms = required_u64(&receipt, "duration_ms")?;
    if row_count < MIN_ROW_COUNT {
        return Err(BenchmarkConnectorReceiptError::InvalidField("row_count"));
    }
    if duration_ms > MAX_DURATION_MS {
        return Err(BenchmarkConnectorReceiptError::InvalidField("duration_ms"));
    }
    Ok(BenchmarkConnectorReceiptSummary {
        profile: profile.to_string(),
        row_count,
        duration_ms,
    })
}

fn required_string<'a>(
    receipt: &'a serde_json::Value,
    field: &'static str,
) -> Result<&'a str, BenchmarkConnectorReceiptError> {
    receipt
        .get(field)
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or(BenchmarkConnectorReceiptError::MissingField(field))
}

fn required_u64(
    receipt: &serde_json::Value,
    field: &'static str,
) -> Result<u64, BenchmarkConnectorReceiptError> {
    receipt
        .get(field)
        .and_then(serde_json::Value::as_u64)
        .ok_or(BenchmarkConnectorReceiptError::MissingField(field))
}

fn forbidden_marker(text: &str) -> Option<&'static str> {
    let lowercase = text.to_ascii_lowercase();
    FORBIDDEN_MARKERS
        .iter()
        .copied()
        .find(|marker| lowercase.contains(marker))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW_COUNT: u64 = 42;
    const DURATION_MS: u64 = 100;
    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn receipt(profile: &str) -> String {
        format!(
            r#"{{
  "profile": "{profile}",
  "status": "passed",
  "hash_algorithm": "blake3-256",
  "hash_domain": "seaglass.connector-evidence.v1",
  "hash_canonicalization": "seaglass.raw-bytes.v2",
  "endpoint_hash": "{HASH}",
  "dataset_hash": "{HASH}",
  "object_or_schema_hash": "{HASH}",
  "credential_ref_hash": "{HASH}",
  "row_count": {ROW_COUNT},
  "duration_ms": {DURATION_MS}
}}"#
        )
    }

    #[test]
    fn s3_and_postgres_receipts_are_accepted() -> Result<(), BenchmarkConnectorReceiptError> {
        let s3 = validate_benchmark_connector_receipt(&receipt(S3_PROFILE))?;
        let postgres = validate_benchmark_connector_receipt(&receipt(POSTGRES_PROFILE))?;
        assert_eq!(s3.row_count, ROW_COUNT);
        assert_eq!(postgres.row_count, ROW_COUNT);
        assert_eq!(s3.profile, S3_PROFILE);
        assert_eq!(postgres.profile, POSTGRES_PROFILE);
        Ok(())
    }

    #[test]
    fn missing_observation_and_raw_endpoint_fail_closed() {
        let missing = receipt(S3_PROFILE).replace(&format!("  \"row_count\": {ROW_COUNT},\n"), "");
        assert!(validate_benchmark_connector_receipt(&missing).is_err());

        let raw = receipt(POSTGRES_PROFILE).replace(
            &format!("\"endpoint_hash\": \"{HASH}\""),
            "\"endpoint_hash\": \"postgres://localhost\"",
        );
        assert_eq!(
            validate_benchmark_connector_receipt(&raw),
            Err(BenchmarkConnectorReceiptError::RawMaterial("postgres://"))
        );
    }
}
