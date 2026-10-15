pub const HTTP_WEBHOOK_LIVE_OPT_IN_ENV: &str = "SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE";
pub const HTTP_WEBHOOK_LIVE_RECEIPT_ENV: &str = "SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE_RECEIPT";

const HTTP_WEBHOOK_CONNECTOR_ID: &str = "http-webhook";
const EXPERIMENTAL_SUPPORT_STATUS: &str = "experimental";
const DEFAULT_OFF_LIVE_SMOKE_STATUS: &str = "default-off-host-gated";
const PASSED_STATUS: &str = "passed";
const SOURCE_MODE: &str = "source";
const SINK_MODE: &str = "sink";
const MIN_HTTP_STATUS_CODE: u64 = 100;
const MAX_HTTP_STATUS_CODE: u64 = 599;

const REQUIRED_HASH_FIELDS: &[&str] = &[
    "template_hash",
    "endpoint_hash",
    "url_hash",
    "method_hash",
    "content_type_hash",
    "credential_ref_hash",
    "idempotency_key_hash",
    "response_identity_hash",
    "delivery_identity_hash",
];

const FORBIDDEN_RAW_MARKERS: &[&str] = &[
    "http://",
    "https://",
    "authorization",
    "bearer ",
    "cookie",
    "password",
    "secret",
    "api_key",
    "apikey",
    "access_token",
    "refresh_token",
    "approved_url",
    "request_body",
    "response_body",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpWebhookLiveReceiptSummary {
    pub mode: String,
    pub status_code_observed: u64,
    pub response_bytes_observed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpWebhookLiveReceiptError {
    InvalidJson(String),
    MissingField(&'static str),
    InvalidField(&'static str),
    InvalidDigest(crate::connector_evidence_digest::ConnectorEvidenceDigestError),
    RawMaterial(&'static str),
    ProductionSupportClaim,
}

impl std::fmt::Display for HttpWebhookLiveReceiptError {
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
                write!(formatter, "invalid HTTP/webhook live receipt JSON: {error}")
            }
            Self::MissingField(field) => write!(
                formatter,
                "missing HTTP/webhook live receipt field: {field}"
            ),
            Self::InvalidField(field) => write!(
                formatter,
                "invalid HTTP/webhook live receipt field: {field}"
            ),
            Self::InvalidDigest(error) => write!(
                formatter,
                "invalid HTTP/webhook live receipt digest: {error}"
            ),
            Self::RawMaterial(marker) => write!(
                formatter,
                "HTTP/webhook live receipt contains raw material marker: {marker}"
            ),
            Self::ProductionSupportClaim => write!(
                formatter,
                "HTTP/webhook live receipt must not claim production support"
            ),
        }
    }
}

impl std::error::Error for HttpWebhookLiveReceiptError {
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
pub fn validate_http_webhook_live_receipt(
    receipt_json: &str,
) -> Result<HttpWebhookLiveReceiptSummary, HttpWebhookLiveReceiptError> {
    if let Some(marker) = forbidden_raw_marker(receipt_json) {
        return Err(HttpWebhookLiveReceiptError::RawMaterial(marker));
    }

    let receipt: serde_json::Value = serde_json::from_str(receipt_json)
        .map_err(|error| HttpWebhookLiveReceiptError::InvalidJson(error.to_string()))?;

    expect_string_field(&receipt, "connector", HTTP_WEBHOOK_CONNECTOR_ID)?;
    expect_string_field(&receipt, "support_status", EXPERIMENTAL_SUPPORT_STATUS)?;
    expect_string_field(&receipt, "live_smoke", DEFAULT_OFF_LIVE_SMOKE_STATUS)?;
    expect_string_field(&receipt, "status", PASSED_STATUS)?;
    expect_false_field(&receipt, "production_support_claim")?;

    let mode = required_string_field(&receipt, "mode")?;
    if mode != SOURCE_MODE && mode != SINK_MODE {
        return Err(HttpWebhookLiveReceiptError::InvalidField("mode"));
    }

    let digest_contract =
        crate::connector_evidence_digest::ConnectorEvidenceDigestContract::from_receipt(&receipt)
            .map_err(HttpWebhookLiveReceiptError::InvalidDigest)?;
    for field in REQUIRED_HASH_FIELDS {
        digest_contract
            .validate_digest_field(&receipt, field)
            .map_err(HttpWebhookLiveReceiptError::InvalidDigest)?;
    }

    let status_code = required_u64_field(&receipt, "status_code_observed")?;
    if !(MIN_HTTP_STATUS_CODE..=MAX_HTTP_STATUS_CODE).contains(&status_code) {
        return Err(HttpWebhookLiveReceiptError::InvalidField(
            "status_code_observed",
        ));
    }

    let response_bytes = required_u64_field(&receipt, "response_bytes_observed")?;

    Ok(HttpWebhookLiveReceiptSummary {
        mode: mode.to_owned(),
        status_code_observed: status_code,
        response_bytes_observed: response_bytes,
    })
}

fn required_string_field<'a>(
    value: &'a serde_json::Value,
    field: &'static str,
) -> Result<&'a str, HttpWebhookLiveReceiptError> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .filter(|text| !text.is_empty())
        .ok_or(HttpWebhookLiveReceiptError::MissingField(field))
}

fn required_u64_field(
    value: &serde_json::Value,
    field: &'static str,
) -> Result<u64, HttpWebhookLiveReceiptError> {
    value
        .get(field)
        .and_then(serde_json::Value::as_u64)
        .ok_or(HttpWebhookLiveReceiptError::MissingField(field))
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
) -> Result<(), HttpWebhookLiveReceiptError> {
    if required_string_field(value, field)? == expected {
        Ok(())
    } else {
        Err(HttpWebhookLiveReceiptError::InvalidField(field))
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
) -> Result<(), HttpWebhookLiveReceiptError> {
    match value.get(field).and_then(serde_json::Value::as_bool) {
        Some(false) => Ok(()),
        Some(true) => Err(HttpWebhookLiveReceiptError::ProductionSupportClaim),
        None => Err(HttpWebhookLiveReceiptError::MissingField(field)),
    }
}

fn forbidden_raw_marker(text: &str) -> Option<&'static str> {
    let lowered = text.to_ascii_lowercase();
    FORBIDDEN_RAW_MARKERS
        .iter()
        .copied()
        .find(|marker| lowered.contains(marker))
}
