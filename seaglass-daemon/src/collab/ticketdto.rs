//! DTOs for 3-scope signed, expiring, revocable P2P share tickets (`seaglass.p2p-share-ticket.v1`).

/// Canonical schema version for signed P2P share tickets.
pub const SHARE_TICKET_SCHEMA_VERSION: &str = "seaglass.p2p-share-ticket.v1";
/// Canonical prefix prepended to base64-encoded ticket envelopes.
pub const SHARE_TICKET_PREFIX: &str = "sgt1.";

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

/// Three capability-scoped tiers for P2P share tickets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShareTicketScope {
    ReadOnlyDashboard,
    InteractiveFilter,
    CollaboratorEdit,
}

impl ShareTicketScope {
    /// Exact canonical capability list permitted for this ticket scope.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "closed 3-scope share ticket contract"
        )
    )]
    pub fn canonical_capabilities(self) -> Vec<String> {
        match self {
            Self::ReadOnlyDashboard => vec!["read_dashboard".to_string()],
            Self::InteractiveFilter => vec![
                "read_dashboard".to_string(),
                "interactive_filter".to_string(),
            ],
            Self::CollaboratorEdit => vec![
                "read_dashboard".to_string(),
                "interactive_filter".to_string(),
                "collaborator_edit".to_string(),
            ],
        }
    }

    /// Return whether `action` is permitted by this scope (host connector is always denied).
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "closed 4-action share ticket policy"
        )
    )]
    pub const fn allows_action(self, action: ShareTicketAction) -> bool {
        match action {
            ShareTicketAction::Read => true,
            ShareTicketAction::Filter => {
                matches!(self, Self::InteractiveFilter | Self::CollaboratorEdit)
            }
            ShareTicketAction::Edit => matches!(self, Self::CollaboratorEdit),
            ShareTicketAction::HostConnector => false,
        }
    }
}

/// Action checked at the daemon admission boundary against a verified share ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShareTicketAction {
    Read,
    Filter,
    Edit,
    HostConnector,
}

/// Canonical claims payload sealed by the ticket's BLAKE3 keyed MAC.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShareTicketClaims {
    pub schema_version: String,
    pub ticket_id: String,
    pub doc_id: String,
    pub scope: ShareTicketScope,
    pub issued_epoch_secs: u64,
    pub expires_epoch_secs: u64,
    #[serde(default = "default_empty_vec")]
    pub allowed_capabilities: Vec<String>,
}

/// Signed envelope serialized to JSON and base64-encoded after [`SHARE_TICKET_PREFIX`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedShareTicketEnvelope {
    pub claims: ShareTicketClaims,
    pub mac_b3_hex: String,
}

/// Input parameters for minting a signed share ticket.
#[derive(Debug, Clone)]
pub struct MintTicketRequest {
    pub ticket_id: String,
    pub doc_id: String,
    pub scope: ShareTicketScope,
    pub issued_epoch_secs: u64,
    pub ttl_secs: u64,
}

/// Input parameters for verifying a signed share ticket against an action and clock.
#[derive(Debug, Clone)]
pub struct VerifyTicketRequest {
    pub ticket: String,
    pub action: ShareTicketAction,
    pub now_epoch_secs: u64,
}

/// Fail-closed authorization decision returned by ticket verification.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VerifyTicketDecision {
    pub allowed: bool,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub claims: Option<ShareTicketClaims>,
}
