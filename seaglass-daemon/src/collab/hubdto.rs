//! HTTP DTOs for share ticket management, P2P CRDT sync, and ephemeral presence routes.

/// Canonical schema version for durable CRDT sync exchange.
pub const CRDT_SYNC_SCHEMA_VERSION: &str = "seaglass.crdt-sync-batch.v1";
/// Default ephemeral presence TTL in milliseconds (30 seconds).
pub const DEFAULT_PRESENCE_TTL_MS: u64 = 30_000;

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_false() -> bool {
    false
}

/// HTTP request for `POST /share/tickets`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TicketMintHttpRequest {
    pub doc_id: String,
    pub scope: super::ticketdto::ShareTicketScope,
    pub ttl_secs: u64,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub ticket_id: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub now_epoch_secs: Option<u64>,
}

/// HTTP response for `POST /share/tickets`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TicketMintHttpResponse {
    pub ticket: String,
    pub claims: super::ticketdto::ShareTicketClaims,
    pub revoked: bool,
}

/// Single entry returned by `GET /share/tickets`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TicketListItem {
    pub claims: super::ticketdto::ShareTicketClaims,
    pub revoked: bool,
}

/// HTTP response for `GET /share/tickets`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TicketListResponse {
    #[serde(default = "default_empty_vec")]
    pub tickets: Vec<TicketListItem>,
}

/// HTTP request for `POST /share/tickets/revoke`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TicketRevokeRequest {
    pub ticket_id: String,
}

/// HTTP response for `POST /share/tickets/revoke`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TicketRevokeResponse {
    pub ticket_id: String,
    pub revoked: bool,
}

/// HTTP request for `POST /share/verify`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TicketVerifyHttpRequest {
    pub ticket: String,
    pub action: super::ticketdto::ShareTicketAction,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub now_epoch_secs: Option<u64>,
}

/// HTTP request for `POST /p2p/sync`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeerSyncRequest {
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    pub doc_id: String,
    pub peer_id: String,
    #[serde(default = "default_empty_vec")]
    pub heads_hex: Vec<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub delta_base64: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub now_epoch_secs: Option<u64>,
}

/// HTTP response for `POST /p2p/sync`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PeerSyncResponse {
    pub schema_version: String,
    pub doc_id: String,
    #[serde(default = "default_empty_vec")]
    pub converged_heads_hex: Vec<String>,
    pub delta_base64: String,
    pub change_count: usize,
}

/// Wire DTO for one ephemeral collaborator or agent cursor.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PresenceCursorDto {
    pub peer_id: String,
    pub display_label: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(default = "default_false")]
    pub is_agent: bool,
    pub updated_epoch_ms: u64,
}

/// HTTP request for `POST /p2p/presence`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresenceUpsertRequest {
    pub doc_id: String,
    pub peer_id: String,
    pub display_label: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(default = "default_false")]
    pub is_agent: bool,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub updated_epoch_ms: Option<u64>,
}

/// Query string for `GET /p2p/presence?doc_id=...`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct PresenceListQuery {
    pub doc_id: String,
}

/// HTTP response for `POST /p2p/presence` and `GET /p2p/presence`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PresenceListResponse {
    pub doc_id: String,
    #[serde(default = "default_empty_vec")]
    pub active_peers: Vec<PresenceCursorDto>,
}
