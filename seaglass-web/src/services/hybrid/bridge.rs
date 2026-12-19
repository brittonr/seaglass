//! Loopback-validated HTTP client codecs and endpoints for daemon offload & AI workbench.

/// Route path for hybrid Arrow IPC / CSV daemon offload execution.
pub const ROUTE_OFFLOAD_EXECUTE: &str = "/offload/execute";
/// Route path for semantic table diff with BLAKE3 receipt.
pub const ROUTE_TABLE_DIFF: &str = "/diff";
/// Route path for zero-PII columnar schema profiling.
pub const ROUTE_AI_PROFILE: &str = "/ai/profile";
/// Route path for verified Nickel pipeline synthesis.
pub const ROUTE_AI_SYNTHESIZE: &str = "/ai/synthesize";

/// Structured route parameters for building a loopback-validated daemon endpoint URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndpointRouteSpec<'a> {
    pub base_url: &'a str,
    pub route: &'a str,
    pub allow_non_loopback: bool,
}

/// Response headers optionally surfaced alongside offload payloads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OffloadResponseHeaders {
    pub receipt_digest_b3: Option<String>,
    pub rows_out: Option<u64>,
    pub out_of_core_active: Option<bool>,
    pub chunks_processed: Option<u64>,
}

/// Errors produced when communicating with daemon offload and AI workbench routes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OffloadClientError {
    #[error(transparent)]
    Url(#[from] super::routing::LoopbackUrlError),
    #[error("daemon offload transport unavailable: {reason}")]
    Transport { reason: String },
    #[error("daemon returned HTTP {status}: {body}")]
    HttpStatus { status: u16, body: String },
    #[error("failed to encode or decode daemon JSON payload: {reason}")]
    Codec { reason: String },
}

/// Build a canonical daemon endpoint URL enforcing loopback-only hosts by default.
pub fn build_offload_endpoint_url(
    spec: EndpointRouteSpec<'_>,
) -> Result<String, OffloadClientError> {
    let normalized_base =
        super::routing::validate_loopback_base_url(spec.base_url, spec.allow_non_loopback)?;
    let normalized_route = if spec.route.starts_with('/') {
        spec.route.to_string()
    } else {
        format!("/{}", spec.route)
    };
    Ok(format!("{normalized_base}{normalized_route}"))
}

/// Decode a `POST /offload/execute` JSON payload and merge any header receipt overrides.
pub fn decode_offload_response(
    json_text: &str,
    headers: &OffloadResponseHeaders,
) -> Result<super::wire::DaemonOffloadExecuteResponseDto, OffloadClientError> {
    let mut parsed: super::wire::DaemonOffloadExecuteResponseDto = serde_json::from_str(json_text)
        .map_err(|error| OffloadClientError::Codec {
            reason: error.to_string(),
        })?;
    debug_assert_ne!(json_text, "");
    if parsed.receipt_digest_b3.is_empty() {
        if let Some(digest) = &headers.receipt_digest_b3 {
            parsed.receipt_digest_b3 = digest.clone();
        }
    }
    if parsed.rows_out == 0 {
        if let Some(rows_out) = headers.rows_out {
            parsed.rows_out = rows_out;
        }
    }
    if !parsed.out_of_core_active {
        if let Some(is_ooc) = headers.out_of_core_active {
            parsed.out_of_core_active = is_ooc;
        }
    }
    if parsed.chunks_processed == 0 {
        if let Some(chunks) = headers.chunks_processed {
            parsed.chunks_processed = chunks;
        }
    }
    debug_assert!(headers.rows_out.is_none() || parsed.rows_out > 0);
    Ok(parsed)
}

/// Decode a `POST /diff` JSON payload.
pub fn decode_diff_response(
    json_text: &str,
) -> Result<super::wire::DaemonTableDiffResponseDto, OffloadClientError> {
    serde_json::from_str(json_text).map_err(|error| OffloadClientError::Codec {
        reason: error.to_string(),
    })
}

/// Decode a `POST /ai/profile` JSON payload.
pub fn decode_profile_response(
    json_text: &str,
) -> Result<super::wire::DaemonSchemaProfileResponseDto, OffloadClientError> {
    serde_json::from_str(json_text).map_err(|error| OffloadClientError::Codec {
        reason: error.to_string(),
    })
}

/// Decode a `POST /ai/synthesize` JSON payload.
pub fn decode_synthesize_response(
    json_text: &str,
) -> Result<super::wire::DaemonSynthesizePipelineResponseDto, OffloadClientError> {
    serde_json::from_str(json_text).map_err(|error| OffloadClientError::Codec {
        reason: error.to_string(),
    })
}

/// Execute a pipeline natively via daemon `POST /offload/execute` (loopback-enforced).
pub async fn execute_offload(
    base_url: &str,
    request: &super::wire::DaemonOffloadExecuteRequestDto,
) -> Result<super::wire::DaemonOffloadExecuteResponseDto, OffloadClientError> {
    let url = build_offload_endpoint_url(EndpointRouteSpec {
        base_url,
        route: ROUTE_OFFLOAD_EXECUTE,
        allow_non_loopback: false,
    })?;
    let payload = serialize_json(request)?;
    let (body, headers) = super::transport::send_post_json(super::transport::PostJsonRequest {
        url: &url,
        json_body: &payload,
    })
    .await?;
    decode_offload_response(&body, &headers)
}

/// Compare two bounded tabular inputs via daemon `POST /diff` (loopback-enforced).
pub async fn diff_tables(
    base_url: &str,
    request: &super::wire::DaemonTableDiffRequestDto,
) -> Result<super::wire::DaemonTableDiffResponseDto, OffloadClientError> {
    let url = build_offload_endpoint_url(EndpointRouteSpec {
        base_url,
        route: ROUTE_TABLE_DIFF,
        allow_non_loopback: false,
    })?;
    let payload = serialize_json(request)?;
    let (body, _headers) = super::transport::send_post_json(super::transport::PostJsonRequest {
        url: &url,
        json_body: &payload,
    })
    .await?;
    decode_diff_response(&body)
}

/// Compute a zero-PII column profile receipt via daemon `POST /ai/profile` (loopback-enforced).
pub async fn profile_schema(
    base_url: &str,
    request: &super::wire::DaemonSchemaProfileRequestDto,
) -> Result<super::wire::DaemonSchemaProfileResponseDto, OffloadClientError> {
    let url = build_offload_endpoint_url(EndpointRouteSpec {
        base_url,
        route: ROUTE_AI_PROFILE,
        allow_non_loopback: false,
    })?;
    let payload = serialize_json(request)?;
    let (body, _headers) = super::transport::send_post_json(super::transport::PostJsonRequest {
        url: &url,
        json_body: &payload,
    })
    .await?;
    decode_profile_response(&body)
}

/// Synthesize and verify a Nickel `.ncl` pipeline via daemon `POST /ai/synthesize`.
pub async fn synthesize_pipeline(
    base_url: &str,
    request: &super::wire::DaemonSynthesizePipelineRequestDto,
) -> Result<super::wire::DaemonSynthesizePipelineResponseDto, OffloadClientError> {
    let url = build_offload_endpoint_url(EndpointRouteSpec {
        base_url,
        route: ROUTE_AI_SYNTHESIZE,
        allow_non_loopback: false,
    })?;
    let payload = serialize_json(request)?;
    let (body, _headers) = super::transport::send_post_json(super::transport::PostJsonRequest {
        url: &url,
        json_body: &payload,
    })
    .await?;
    decode_synthesize_response(&body)
}

fn serialize_json<T: serde::Serialize>(value: &T) -> Result<String, OffloadClientError> {
    serde_json::to_string(value).map_err(|error| OffloadClientError::Codec {
        reason: error.to_string(),
    })
}
