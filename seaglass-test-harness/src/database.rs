//! Postgres live integration receipt validation.
//!
//! Functional core: validate redacted receipt JSON emitted by the
//! default-off Postgres live smoke commands. Tests own process execution.

pub const POSTGRES_LIVE_OPT_IN_ENV: &str = "SEAGLASS_POSTGRES_LIVE_SMOKE";
pub const POSTGRES_LIVE_RECEIPT_ENV: &str = "SEAGLASS_POSTGRES_LIVE_SMOKE_RECEIPT";
pub const POSTGRES_RUST_ADAPTER_LIVE_OPT_IN_ENV: &str = "SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE";
pub const POSTGRES_RUST_ADAPTER_RECEIPT_ENV: &str = "SEAGLASS_POSTGRES_RUST_ADAPTER_RECEIPT";

const POSTGRES_CONNECTOR_ID: &str = "postgres-database";
const RUST_NETWORK_ADAPTER: &str = "rust-network-adapter";
const EXPERIMENTAL_SUPPORT_STATUS: &str = "experimental";
const DEFAULT_OFF_LIVE_SMOKE_STATUS: &str = "default-off-host-gated";
const PASSED_STATUS: &str = "passed";
const TLS_REQUIRE_MODE: &str = "require";
const HOST_OPT_IN_REQUIRED_STATUS: &str = "host-opt-in-required";

const REQUIRED_HASH_FIELDS: &[&str] = &[
    "endpoint_hash",
    "database_hash",
    "user_hash",
    "schema_hash",
    "table_hash",
    "credential_ref_hash",
];

const FORBIDDEN_RAW_MARKERS: &[&str] = &[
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
    "password=",
    "secret=",
    "token=",
    "authorization:",
    "bearer ",
    "set-cookie:",
    "http://",
    "https://",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostgresLiveReceiptSummary {
    pub adapter: Option<String>,
    pub row_count_observed: Option<u64>,
    pub sink_write_status: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostgresLiveReceiptError {
    InvalidJson(String),
    MissingField(&'static str),
    InvalidField(&'static str),
    InvalidDigest(crate::connector_evidence_digest::ConnectorEvidenceDigestError),
    RawMaterial(&'static str),
    ProductionSupportClaim,
}

impl std::fmt::Display for PostgresLiveReceiptError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"
        )
    )]
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidJson(error) => {
                write!(formatter, "invalid Postgres live receipt JSON: {error}")
            }
            Self::MissingField(field) => {
                write!(formatter, "missing Postgres live receipt field: {field}")
            }
            Self::InvalidField(field) => {
                write!(formatter, "invalid Postgres live receipt field: {field}")
            }
            Self::InvalidDigest(error) => {
                write!(formatter, "invalid Postgres live receipt digest: {error}")
            }
            Self::RawMaterial(marker) => {
                write!(
                    formatter,
                    "Postgres live receipt contains raw material marker: {marker}"
                )
            }
            Self::ProductionSupportClaim => {
                write!(
                    formatter,
                    "Postgres live receipt must not claim production support"
                )
            }
        }
    }
}

impl std::error::Error for PostgresLiveReceiptError {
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
pub fn validate_postgres_live_receipt(
    receipt_json: &str,
) -> Result<PostgresLiveReceiptSummary, PostgresLiveReceiptError> {
    if let Some(marker) = forbidden_raw_marker(receipt_json) {
        return Err(PostgresLiveReceiptError::RawMaterial(marker));
    }

    let receipt: serde_json::Value = serde_json::from_str(receipt_json)
        .map_err(|error| PostgresLiveReceiptError::InvalidJson(error.to_string()))?;

    expect_string_field(&receipt, "connector", POSTGRES_CONNECTOR_ID)?;
    expect_string_field(&receipt, "support_status", EXPERIMENTAL_SUPPORT_STATUS)?;
    expect_string_field(&receipt, "live_smoke", DEFAULT_OFF_LIVE_SMOKE_STATUS)?;
    expect_string_field(&receipt, "status", PASSED_STATUS)?;
    expect_string_field(&receipt, "tls_mode", TLS_REQUIRE_MODE)?;
    expect_false_field(&receipt, "production_support_claim")?;

    let digest_contract =
        crate::connector_evidence_digest::ConnectorEvidenceDigestContract::from_receipt(&receipt)
            .map_err(PostgresLiveReceiptError::InvalidDigest)?;
    for field in REQUIRED_HASH_FIELDS {
        digest_contract
            .validate_digest_field(&receipt, field)
            .map_err(PostgresLiveReceiptError::InvalidDigest)?;
    }

    match optional_string_field(&receipt, "adapter")? {
        Some(adapter) => validate_rust_adapter_receipt(&receipt, adapter),
        None => validate_psql_receipt(&receipt),
    }
}

fn validate_psql_receipt(
    receipt: &serde_json::Value,
) -> Result<PostgresLiveReceiptSummary, PostgresLiveReceiptError> {
    let row_count = required_u64_field(receipt, "row_count_observed")?;
    Ok(PostgresLiveReceiptSummary {
        adapter: None,
        row_count_observed: Some(row_count),
        sink_write_status: None,
    })
}

fn validate_rust_adapter_receipt(
    receipt: &serde_json::Value,
    adapter: &str,
) -> Result<PostgresLiveReceiptSummary, PostgresLiveReceiptError> {
    if adapter != RUST_NETWORK_ADAPTER {
        return Err(PostgresLiveReceiptError::InvalidField("adapter"));
    }

    let sink_write_status = required_string_field_allow_empty(receipt, "sink_write_status")?;
    if !sink_write_status.is_empty() && sink_write_status != HOST_OPT_IN_REQUIRED_STATUS {
        return Err(PostgresLiveReceiptError::InvalidField("sink_write_status"));
    }

    Ok(PostgresLiveReceiptSummary {
        adapter: Some(adapter.to_owned()),
        row_count_observed: None,
        sink_write_status: Some(sink_write_status.to_owned()),
    })
}

fn required_string_field<'a>(
    value: &'a serde_json::Value,
    field: &'static str,
) -> Result<&'a str, PostgresLiveReceiptError> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .filter(|text| !text.is_empty())
        .ok_or(PostgresLiveReceiptError::MissingField(field))
}

fn required_string_field_allow_empty<'a>(
    value: &'a serde_json::Value,
    field: &'static str,
) -> Result<&'a str, PostgresLiveReceiptError> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .ok_or(PostgresLiveReceiptError::MissingField(field))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"
    )
)]
fn optional_string_field<'a>(
    value: &'a serde_json::Value,
    field: &'static str,
) -> Result<Option<&'a str>, PostgresLiveReceiptError> {
    match value.get(field) {
        Some(serde_json::Value::String(text)) if !text.is_empty() => Ok(Some(text)),
        Some(serde_json::Value::String(_)) => Err(PostgresLiveReceiptError::InvalidField(field)),
        Some(_) => Err(PostgresLiveReceiptError::InvalidField(field)),
        None => Ok(None),
    }
}

fn required_u64_field(
    value: &serde_json::Value,
    field: &'static str,
) -> Result<u64, PostgresLiveReceiptError> {
    value
        .get(field)
        .and_then(serde_json::Value::as_u64)
        .ok_or(PostgresLiveReceiptError::MissingField(field))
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
) -> Result<(), PostgresLiveReceiptError> {
    if required_string_field(value, field)? == expected {
        Ok(())
    } else {
        Err(PostgresLiveReceiptError::InvalidField(field))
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
) -> Result<(), PostgresLiveReceiptError> {
    match value.get(field).and_then(serde_json::Value::as_bool) {
        Some(false) => Ok(()),
        Some(true) => Err(PostgresLiveReceiptError::ProductionSupportClaim),
        None => Err(PostgresLiveReceiptError::MissingField(field)),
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
mod tests;
