//! Wire DTOs aligned 1:1 with daemon `/charts/aggregate`, `/share/*`, and `/p2p/*` routes.

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_empty_string() -> String {
    String::new()
}

const fn default_false() -> bool {
    false
}

const fn default_zero_u64() -> u64 {
    0
}

/// Three capability scopes supported by `seaglass.p2p-share-ticket.v1`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DaemonShareTicketScopeDto {
    #[default]
    ReadOnlyDashboard,
    InteractiveFilter,
    CollaboratorEdit,
}

/// Actions verified against signed share tickets (`host_connector` is always denied fail-closed).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DaemonShareTicketActionDto {
    #[default]
    Read,
    Filter,
    Edit,
    HostConnector,
}

/// Canonical signed claims carried inside `seaglass.p2p-share-ticket.v1`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonShareTicketClaimsDto {
    #[serde(default = "default_empty_string")]
    pub schema_version: String,
    pub ticket_id: String,
    pub doc_id: String,
    pub scope: DaemonShareTicketScopeDto,
    #[serde(default = "default_zero_u64")]
    pub issued_epoch_secs: u64,
    #[serde(default = "default_zero_u64")]
    pub expires_epoch_secs: u64,
    #[serde(default = "default_empty_vec")]
    pub allowed_capabilities: Vec<String>,
}

/// Request body for `POST /charts/aggregate`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DaemonChartAggregateRequestDto {
    pub spec: seaglass_kernel::chart::ChartSpec,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_csv: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_rows: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub arrow_ipc_base64: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub brush: Option<seaglass_kernel::chart::ChartBrushSelection>,
}

/// Response body for `POST /charts/aggregate`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DaemonChartAggregateResponseDto {
    pub result: seaglass_kernel::chart::ChartAggregationResult,
    pub vega_lite: serde_json::Value,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub brush_promotion: Option<seaglass_kernel::chart::BrushFilterPromotion>,
}

/// Request body for `POST /share/tickets`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonMintShareTicketRequestDto {
    pub doc_id: String,
    pub scope: DaemonShareTicketScopeDto,
    pub ttl_secs: u64,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub ticket_id: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub now_epoch_secs: Option<u64>,
}

/// Response body for `POST /share/tickets`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonMintShareTicketResponseDto {
    pub ticket: String,
    pub claims: DaemonShareTicketClaimsDto,
    #[serde(rename = "revoked", default = "default_false")]
    pub is_revoked: bool,
}

/// Individual ticket record returned by `GET /share/tickets`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonShareTicketListEntryDto {
    pub claims: DaemonShareTicketClaimsDto,
    #[serde(rename = "revoked", default = "default_false")]
    pub is_revoked: bool,
}

/// Response body for `GET /share/tickets`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonListShareTicketsResponseDto {
    #[serde(default = "default_empty_vec")]
    pub tickets: Vec<DaemonShareTicketListEntryDto>,
}

/// Request body for `POST /share/tickets/revoke`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonRevokeShareTicketRequestDto {
    pub ticket_id: String,
}

/// Response body for `POST /share/tickets/revoke`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonRevokeShareTicketResponseDto {
    pub ticket_id: String,
    #[serde(rename = "revoked", default = "default_false")]
    pub is_revoked: bool,
}

/// Request body for `POST /share/verify`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonVerifyShareTicketRequestDto {
    pub ticket: String,
    pub action: DaemonShareTicketActionDto,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub now_epoch_secs: Option<u64>,
}

/// Response body for `POST /share/verify`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonVerifyShareTicketResponseDto {
    #[serde(rename = "allowed", default = "default_false")]
    pub is_allowed: bool,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub claims: Option<DaemonShareTicketClaimsDto>,
}

/// Request body for `POST /p2p/sync`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonP2pSyncRequestDto {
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

/// Response body for `POST /p2p/sync`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonP2pSyncResponseDto {
    #[serde(default = "default_empty_string")]
    pub schema_version: String,
    pub doc_id: String,
    #[serde(default = "default_empty_vec")]
    pub converged_heads_hex: Vec<String>,
    #[serde(default = "default_empty_string")]
    pub delta_base64: String,
    #[serde(default = "default_zero_u64")]
    pub change_count: u64,
}

/// Ephemeral peer/agent presence cursor payload (never written to Automerge history).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonPresenceCursorDto {
    pub peer_id: String,
    pub display_label: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(default = "default_false")]
    pub is_agent: bool,
    #[serde(default = "default_zero_u64")]
    pub updated_epoch_ms: u64,
}

/// Request body for `POST /p2p/presence`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonPublishPresenceRequestDto {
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

/// Response body for `POST /p2p/presence` and `GET /p2p/presence`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonPresenceResponseDto {
    #[serde(default = "default_empty_string")]
    pub doc_id: String,
    #[serde(default = "default_empty_vec")]
    pub active_peers: Vec<DaemonPresenceCursorDto>,
}
