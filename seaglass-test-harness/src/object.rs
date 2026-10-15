//! S3 live integration receipt validation.
//!
//! Functional core: validate redacted receipt JSON emitted by the
//! default-off S3 live smoke command. Tests own process execution.

pub const S3_LIVE_OPT_IN_ENV: &str = "SEAGLASS_S3_LIVE_SMOKE";
pub const S3_LIVE_RECEIPT_ENV: &str = "SEAGLASS_S3_LIVE_SMOKE_RECEIPT";

const S3_CONNECTOR_ID: &str = "s3-object-store";
const EXPERIMENTAL_SUPPORT_STATUS: &str = "experimental";
const DEFAULT_OFF_LIVE_SMOKE_STATUS: &str = "default-off-host-gated";
const PASSED_STATUS: &str = "passed";
const MIN_OBJECT_BYTES_OBSERVED: i64 = 0;

const REQUIRED_HASH_FIELDS: &[&str] = &[
    "endpoint_hash",
    "region_hash",
    "bucket_hash",
    "prefix_hash",
    "key_hash",
    "credential_ref_hash",
    "etag_hash",
    "version_hash",
];

const FORBIDDEN_RAW_MARKERS: &[&str] = &[
    "http://",
    "https://",
    "s3://",
    "access_key=",
    "secret_access_key",
    "session_token=",
    "authorization:",
    "bearer ",
    "password=",
    "secret=",
    "token=",
    "raw_bucket",
    "raw_object_key",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S3LiveReceiptSummary {
    pub object_bytes_observed: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S3LiveReceiptError {
    InvalidJson(String),
    MissingField(&'static str),
    InvalidField(&'static str),
    InvalidDigest(crate::connector_evidence_digest::ConnectorEvidenceDigestError),
    RawMaterial(&'static str),
    ProductionSupportClaim,
}

impl std::fmt::Display for S3LiveReceiptError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"
        )
    )]
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidJson(error) => write!(formatter, "invalid S3 live receipt JSON: {error}"),
            Self::MissingField(field) => {
                write!(formatter, "missing S3 live receipt field: {field}")
            }
            Self::InvalidField(field) => {
                write!(formatter, "invalid S3 live receipt field: {field}")
            }
            Self::InvalidDigest(error) => {
                write!(formatter, "invalid S3 live receipt digest: {error}")
            }
            Self::RawMaterial(marker) => {
                write!(
                    formatter,
                    "S3 live receipt contains raw material marker: {marker}"
                )
            }
            Self::ProductionSupportClaim => {
                write!(
                    formatter,
                    "S3 live receipt must not claim production support"
                )
            }
        }
    }
}

impl std::error::Error for S3LiveReceiptError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"
        )
    )]
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidDigest(error) => Some(error),
            Self::InvalidJson(_)
            | Self::MissingField(_)
            | Self::InvalidField(_)
            | Self::RawMaterial(_)
            | Self::ProductionSupportClaim => None,
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"
    )
)]
pub fn validate_s3_live_receipt(
    receipt_json: &str,
) -> Result<S3LiveReceiptSummary, S3LiveReceiptError> {
    if let Some(marker) = forbidden_raw_marker(receipt_json) {
        return Err(S3LiveReceiptError::RawMaterial(marker));
    }

    let receipt: serde_json::Value = serde_json::from_str(receipt_json)
        .map_err(|error| S3LiveReceiptError::InvalidJson(error.to_string()))?;

    expect_string_field(&receipt, "connector", S3_CONNECTOR_ID)?;
    expect_string_field(&receipt, "support_status", EXPERIMENTAL_SUPPORT_STATUS)?;
    expect_string_field(&receipt, "live_smoke", DEFAULT_OFF_LIVE_SMOKE_STATUS)?;
    expect_string_field(&receipt, "status", PASSED_STATUS)?;
    expect_false_field(&receipt, "production_support_claim")?;

    let digest_contract =
        crate::connector_evidence_digest::ConnectorEvidenceDigestContract::from_receipt(&receipt)
            .map_err(S3LiveReceiptError::InvalidDigest)?;
    for field in REQUIRED_HASH_FIELDS {
        digest_contract
            .validate_digest_field(&receipt, field)
            .map_err(S3LiveReceiptError::InvalidDigest)?;
    }

    let object_bytes_observed = required_i64_field(&receipt, "object_bytes_observed")?;
    if object_bytes_observed < MIN_OBJECT_BYTES_OBSERVED {
        return Err(S3LiveReceiptError::InvalidField("object_bytes_observed"));
    }

    Ok(S3LiveReceiptSummary {
        object_bytes_observed,
    })
}

fn required_string_field<'a>(
    value: &'a serde_json::Value,
    field: &'static str,
) -> Result<&'a str, S3LiveReceiptError> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .filter(|text| !text.is_empty())
        .ok_or(S3LiveReceiptError::MissingField(field))
}

fn required_i64_field(
    value: &serde_json::Value,
    field: &'static str,
) -> Result<i64, S3LiveReceiptError> {
    value
        .get(field)
        .and_then(serde_json::Value::as_i64)
        .ok_or(S3LiveReceiptError::MissingField(field))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"
    )
)]
fn expect_string_field(
    value: &serde_json::Value,
    field: &'static str,
    expected: &str,
) -> Result<(), S3LiveReceiptError> {
    if required_string_field(value, field)? == expected {
        Ok(())
    } else {
        Err(S3LiveReceiptError::InvalidField(field))
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"
    )
)]
fn expect_false_field(
    value: &serde_json::Value,
    field: &'static str,
) -> Result<(), S3LiveReceiptError> {
    match value.get(field).and_then(serde_json::Value::as_bool) {
        Some(false) => Ok(()),
        Some(true) => Err(S3LiveReceiptError::ProductionSupportClaim),
        None => Err(S3LiveReceiptError::MissingField(field)),
    }
}

fn forbidden_raw_marker(text: &str) -> Option<&'static str> {
    let lowered = text.to_ascii_lowercase();
    FORBIDDEN_RAW_MARKERS
        .iter()
        .copied()
        .find(|marker| lowered.contains(marker))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OBSERVED_BYTES: i64 = 42;

    fn redacted_receipt(production_support_claim: bool) -> String {
        format!(
            r#"{{
  "connector": "s3-object-store",
  "support_status": "experimental",
  "live_smoke": "default-off-host-gated",
  "status": "passed",
  "hash_algorithm": "blake3-256",
  "hash_domain": "seaglass.connector-evidence.v1",
  "hash_canonicalization": "seaglass.raw-bytes.v2",
  "endpoint_hash": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
  "region_hash": "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
  "bucket_hash": "0011223344556677001122334455667700112233445566770011223344556677",
  "prefix_hash": "8899aabbccddeeff8899aabbccddeeff8899aabbccddeeff8899aabbccddeeff",
  "key_hash": "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210",
  "credential_ref_hash": "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef",
  "etag_hash": "abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890",
  "version_hash": "1111222233334444111122223333444411112222333344441111222233334444",
  "object_bytes_observed": {OBSERVED_BYTES},
  "production_support_claim": {production_support_claim}
}}"#
        )
    }

    #[test]
    fn redacted_s3_receipt_is_accepted() {
        let summary = validate_s3_live_receipt(&redacted_receipt(false))
            .expect("redacted receipt should validate");

        assert_eq!(summary.object_bytes_observed, OBSERVED_BYTES);
    }

    #[test]
    fn production_support_claim_is_rejected() {
        let error = validate_s3_live_receipt(&redacted_receipt(true))
            .expect_err("production support claim should fail closed");

        assert_eq!(error, S3LiveReceiptError::ProductionSupportClaim);
    }

    #[test]
    fn raw_authority_material_is_rejected() {
        let receipt = redacted_receipt(false).replace(
            "\"endpoint_hash\": \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"",
            "\"endpoint_hash\": \"https://s3.example.invalid\"",
        );
        let error = validate_s3_live_receipt(&receipt)
            .expect_err("raw endpoint material should fail closed");

        assert_eq!(error, S3LiveReceiptError::RawMaterial("https://"));
    }
}
