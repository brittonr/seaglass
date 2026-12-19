//! Loopback-validated HTTP client and JSON codecs for daemon charts, share tickets, and P2P sync.

/// Route path for deterministic 6-type chart pre-aggregation and Vega-Lite export.
pub const ROUTE_CHARTS_AGGREGATE: &str = "/charts/aggregate";
/// Route path for minting (`POST`) and listing (`GET`) signed share tickets.
pub const ROUTE_SHARE_TICKETS: &str = "/share/tickets";
/// Route path for revoking an issued share ticket by ID.
pub const ROUTE_SHARE_TICKETS_REVOKE: &str = "/share/tickets/revoke";
/// Route path for verifying a signed share ticket against a requested action.
pub const ROUTE_SHARE_VERIFY: &str = "/share/verify";
/// Route path for Automerge CRDT head/delta synchronization.
pub const ROUTE_P2P_SYNC: &str = "/p2p/sync";
/// Route path for ephemeral collaborator/agent cursor presence (`POST` and `GET`).
pub const ROUTE_P2P_PRESENCE: &str = "/p2p/presence";

const HEX_UPPER: &[u8; 16] = b"0123456789ABCDEF";
const HIGH_NIBBLE_SHIFT: u8 = 4;
const LOW_NIBBLE_MASK: u8 = 0x0F;

/// Route resolution specification enforcing loopback-only hosts by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteSpec<'a> {
    pub base_url: &'a str,
    pub route: &'a str,
    pub should_allow_non_loopback: bool,
}

/// Parameters for building a loopback-validated `GET /p2p/presence?doc_id=...` URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresenceQuerySpec<'a> {
    pub base_url: &'a str,
    pub doc_id: &'a str,
    pub should_allow_non_loopback: bool,
}

/// Request descriptor for `GET /p2p/presence?doc_id=...`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresenceFetchRequest<'a> {
    pub doc_id: &'a str,
}

/// Errors returned by the daemon collaboration and reactive charts HTTP client.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClientError {
    #[error(transparent)]
    Url(#[from] crate::services::offload::LoopbackUrlError),
    #[error("daemon collaboration transport unavailable: {reason}")]
    Transport { reason: String },
    #[error("daemon returned HTTP {status}: {body}")]
    HttpStatus { status: u16, body: String },
    #[error("failed to encode or decode daemon collaboration JSON: {reason}")]
    Codec { reason: String },
}

/// Build a canonical loopback-validated endpoint URL for daemon collaboration routes.
pub fn build_endpoint_url(spec: RouteSpec<'_>) -> Result<String, ClientError> {
    let base = crate::services::offload::validate_loopback_base_url(
        spec.base_url,
        spec.should_allow_non_loopback,
    )?;
    if spec.route.starts_with('/') {
        Ok(format!("{base}{}", spec.route))
    } else {
        Ok(format!("{base}/{}", spec.route))
    }
}

/// Build a loopback-validated `GET /p2p/presence?doc_id=...` URL with strict percent-encoding.
pub fn build_presence_query_url(spec: PresenceQuerySpec<'_>) -> Result<String, ClientError> {
    let endpoint = build_endpoint_url(RouteSpec {
        base_url: spec.base_url,
        route: ROUTE_P2P_PRESENCE,
        should_allow_non_loopback: spec.should_allow_non_loopback,
    })?;
    let encoded_doc = percent_encode_query_component(spec.doc_id.trim());
    Ok(format!("{endpoint}?doc_id={encoded_doc}"))
}

/// Decode a `POST /charts/aggregate` JSON response body.
pub fn decode_chart_aggregate_response(
    json_text: &str,
) -> Result<super::wire::DaemonChartAggregateResponseDto, ClientError> {
    decode_json(json_text)
}

/// Decode a `POST /share/tickets` JSON response body.
pub fn decode_mint_ticket_response(
    json_text: &str,
) -> Result<super::wire::DaemonMintShareTicketResponseDto, ClientError> {
    decode_json(json_text)
}

/// Decode a `GET /share/tickets` JSON response body.
pub fn decode_list_tickets_response(
    json_text: &str,
) -> Result<super::wire::DaemonListShareTicketsResponseDto, ClientError> {
    decode_json(json_text)
}

/// Decode a `POST /share/tickets/revoke` JSON response body.
pub fn decode_revoke_ticket_response(
    json_text: &str,
) -> Result<super::wire::DaemonRevokeShareTicketResponseDto, ClientError> {
    decode_json(json_text)
}

/// Decode a `POST /share/verify` JSON response body.
pub fn decode_verify_ticket_response(
    json_text: &str,
) -> Result<super::wire::DaemonVerifyShareTicketResponseDto, ClientError> {
    decode_json(json_text)
}

/// Decode a `POST /p2p/sync` JSON response body.
pub fn decode_p2p_sync_response(
    json_text: &str,
) -> Result<super::wire::DaemonP2pSyncResponseDto, ClientError> {
    decode_json(json_text)
}

/// Decode a `POST /p2p/presence` or `GET /p2p/presence` JSON response body.
pub fn decode_presence_response(
    json_text: &str,
) -> Result<super::wire::DaemonPresenceResponseDto, ClientError> {
    decode_json(json_text)
}

/// Compute a 6-type chart aggregation + Vega-Lite JSON via `POST /charts/aggregate`.
pub async fn aggregate_chart(
    base_url: &str,
    request: &super::wire::DaemonChartAggregateRequestDto,
) -> Result<super::wire::DaemonChartAggregateResponseDto, ClientError> {
    let spec = RouteSpec {
        base_url,
        route: ROUTE_CHARTS_AGGREGATE,
        should_allow_non_loopback: false,
    };
    let body = post_loopback_json(spec, request).await?;
    decode_chart_aggregate_response(&body)
}

/// Mint a signed 3-scope share ticket via `POST /share/tickets`.
pub async fn mint_share_ticket(
    base_url: &str,
    request: &super::wire::DaemonMintShareTicketRequestDto,
) -> Result<super::wire::DaemonMintShareTicketResponseDto, ClientError> {
    let spec = RouteSpec {
        base_url,
        route: ROUTE_SHARE_TICKETS,
        should_allow_non_loopback: false,
    };
    let body = post_loopback_json(spec, request).await?;
    decode_mint_ticket_response(&body)
}

/// List issued share tickets and revocation states via `GET /share/tickets`.
pub async fn list_share_tickets(
    base_url: &str,
) -> Result<super::wire::DaemonListShareTicketsResponseDto, ClientError> {
    let url = build_endpoint_url(RouteSpec {
        base_url,
        route: ROUTE_SHARE_TICKETS,
        should_allow_non_loopback: false,
    })?;
    let body = super::transport::send_json_request(super::transport::JsonHttpRequest {
        method: "GET",
        url: &url,
        json_body: None,
    })
    .await?;
    decode_list_tickets_response(&body)
}

/// Revoke a previously issued share ticket via `POST /share/tickets/revoke`.
pub async fn revoke_share_ticket(
    base_url: &str,
    request: &super::wire::DaemonRevokeShareTicketRequestDto,
) -> Result<super::wire::DaemonRevokeShareTicketResponseDto, ClientError> {
    let spec = RouteSpec {
        base_url,
        route: ROUTE_SHARE_TICKETS_REVOKE,
        should_allow_non_loopback: false,
    };
    let body = post_loopback_json(spec, request).await?;
    decode_revoke_ticket_response(&body)
}

/// Verify a signed share ticket against an action via `POST /share/verify`.
pub async fn verify_share_ticket(
    base_url: &str,
    request: &super::wire::DaemonVerifyShareTicketRequestDto,
) -> Result<super::wire::DaemonVerifyShareTicketResponseDto, ClientError> {
    let spec = RouteSpec {
        base_url,
        route: ROUTE_SHARE_VERIFY,
        should_allow_non_loopback: false,
    };
    let body = post_loopback_json(spec, request).await?;
    decode_verify_ticket_response(&body)
}

/// Exchange Automerge CRDT heads/deltas via `POST /p2p/sync`.
pub async fn sync_p2p_document(
    base_url: &str,
    request: &super::wire::DaemonP2pSyncRequestDto,
) -> Result<super::wire::DaemonP2pSyncResponseDto, ClientError> {
    let spec = RouteSpec {
        base_url,
        route: ROUTE_P2P_SYNC,
        should_allow_non_loopback: false,
    };
    let body = post_loopback_json(spec, request).await?;
    decode_p2p_sync_response(&body)
}

/// Publish an ephemeral collaborator/agent presence cursor via `POST /p2p/presence`.
pub async fn publish_p2p_presence(
    base_url: &str,
    request: &super::wire::DaemonPublishPresenceRequestDto,
) -> Result<super::wire::DaemonPresenceResponseDto, ClientError> {
    let spec = RouteSpec {
        base_url,
        route: ROUTE_P2P_PRESENCE,
        should_allow_non_loopback: false,
    };
    let body = post_loopback_json(spec, request).await?;
    decode_presence_response(&body)
}

/// Fetch active ephemeral collaborator/agent presence cursors via `GET /p2p/presence?doc_id=...`.
pub async fn fetch_p2p_presence(
    base_url: &str,
    request: PresenceFetchRequest<'_>,
) -> Result<super::wire::DaemonPresenceResponseDto, ClientError> {
    let url = build_presence_query_url(PresenceQuerySpec {
        base_url,
        doc_id: request.doc_id,
        should_allow_non_loopback: false,
    })?;
    let body = super::transport::send_json_request(super::transport::JsonHttpRequest {
        method: "GET",
        url: &url,
        json_body: None,
    })
    .await?;
    decode_presence_response(&body)
}

async fn post_loopback_json<T: serde::Serialize>(
    spec: RouteSpec<'_>,
    payload: &T,
) -> Result<String, ClientError> {
    let url = build_endpoint_url(spec)?;
    let json_body = serde_json::to_string(payload).map_err(|error| ClientError::Codec {
        reason: error.to_string(),
    })?;
    super::transport::send_json_request(super::transport::JsonHttpRequest {
        method: "POST",
        url: &url,
        json_body: Some(&json_body),
    })
    .await
}

fn decode_json<T: serde::de::DeserializeOwned>(json_text: &str) -> Result<T, ClientError> {
    serde_json::from_str(json_text).map_err(|error| ClientError::Codec {
        reason: error.to_string(),
    })
}

fn percent_encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().saturating_mul(3));
    for byte in raw.bytes() {
        let is_unreserved =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(char::from(byte));
        } else {
            out.push('%');
            let hi = usize::from(byte >> HIGH_NIBBLE_SHIFT);
            let lo = usize::from(byte & LOW_NIBBLE_MASK);
            out.push(char::from(HEX_UPPER[hi]));
            out.push(char::from(HEX_UPPER[lo]));
        }
    }
    out
}
