//! Canonical data model for `seaglass.p2p-share-ticket.v1` tickets.

/// Stable schema version for P2P share tickets (1:1 parity with `seaglass-daemon`).
pub const TICKET_SCHEMA_VERSION: &str = "seaglass.p2p-share-ticket.v1";

/// Prefix for encoded ticket tokens.
pub const TICKET_PREFIX: &str = "sgt1.";

/// Maximum permitted signing key length in bytes.
pub const MAX_KEY_BYTES: u32 = 4096;

/// Maximum permitted TTL in seconds (30 days, matching `seaglass-daemon`).
pub const MAX_TTL_SECS: u64 = 2_592_000;

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_none<T>() -> Option<T> {
    None
}

/// Scope controlling permitted peer capabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TicketScope {
    ReadOnlyDashboard,
    InteractiveFilter,
    CollaboratorEdit,
}

impl TicketScope {
    /// Parse a CLI kebab-case or wire snake_case scope name.
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "read-only-dashboard" | "read_only_dashboard" => Ok(Self::ReadOnlyDashboard),
            "interactive-filter" | "interactive_filter" => Ok(Self::InteractiveFilter),
            "collaborator-edit" | "collaborator_edit" => Ok(Self::CollaboratorEdit),
            other => Err(format!(
                "invalid scope '{other}': expected read-only-dashboard, interactive-filter, or collaborator-edit"
            )),
        }
    }

    /// Canonical wire string for this scope.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "closed 3-tier ticket scope protocol enum"
        )
    )]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReadOnlyDashboard => "read_only_dashboard",
            Self::InteractiveFilter => "interactive_filter",
            Self::CollaboratorEdit => "collaborator_edit",
        }
    }

    /// Canonical capability list bound to this scope.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "closed 3-tier ticket scope protocol enum"
        )
    )]
    pub fn allowed_capabilities(self) -> Vec<String> {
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

    /// Fail-closed capability check. `HostConnector` is unconditionally denied for all scopes.
    pub const fn permits_action(self, action: TicketAction) -> bool {
        match (self, action) {
            (_, TicketAction::HostConnector) => false,
            (
                Self::ReadOnlyDashboard | Self::InteractiveFilter | Self::CollaboratorEdit,
                TicketAction::Read,
            ) => true,
            (Self::InteractiveFilter | Self::CollaboratorEdit, TicketAction::Filter) => true,
            (Self::CollaboratorEdit, TicketAction::Edit) => true,
            (Self::ReadOnlyDashboard, TicketAction::Filter | TicketAction::Edit)
            | (Self::InteractiveFilter, TicketAction::Edit) => false,
        }
    }
}

/// Peer action verified against a ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TicketAction {
    Read,
    Filter,
    Edit,
    HostConnector,
}

impl TicketAction {
    /// Parse a CLI kebab-case or wire snake_case action name.
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "read" => Ok(Self::Read),
            "filter" => Ok(Self::Filter),
            "edit" => Ok(Self::Edit),
            "host-connector" | "host_connector" => Ok(Self::HostConnector),
            other => Err(format!(
                "invalid action '{other}': expected read, filter, edit, or host-connector"
            )),
        }
    }

    /// Canonical wire string for this action.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "closed 4-action ticket verification protocol enum"
        )
    )]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Filter => "filter",
            Self::Edit => "edit",
            Self::HostConnector => "host_connector",
        }
    }
}

/// Canonical ticket claims (field order matches `seaglass-daemon` 1:1).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TicketClaims {
    pub schema_version: String,
    pub ticket_id: String,
    pub doc_id: String,
    pub scope: TicketScope,
    pub issued_epoch_secs: u64,
    pub expires_epoch_secs: u64,
    #[serde(default = "default_empty_vec")]
    pub allowed_capabilities: Vec<String>,
}

/// Signed envelope carried inside `sgt1.<base64>`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedTicketEnvelope {
    pub claims: TicketClaims,
    pub mac_b3_hex: String,
}

/// Parameters for minting a signed ticket.
#[derive(Debug, Clone)]
pub struct MintTicketParams<'a> {
    pub doc_id: &'a str,
    pub scope: TicketScope,
    pub ttl_secs: u64,
    pub now_epoch_secs: u64,
    pub ticket_id: Option<&'a str>,
    pub key: &'a [u8],
}

/// Result of inspecting and verifying a ticket.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InspectReport {
    pub schema_version: String,
    pub valid: bool,
    pub expired: bool,
    pub revoked: bool,
    pub action_allowed: bool,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub checked_action: Option<TicketAction>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub denial_reason: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub claims: Option<TicketClaims>,
}

/// Explicit expected/actual pair for constant-time hex comparison.
pub struct HexCompare<'a> {
    pub expected: &'a str,
    pub actual: &'a str,
}

/// Validate a non-empty identifier (`1..=128` ASCII `[A-Za-z0-9_.-]`).
pub fn validate_identifier(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() || bytes.len() > 128 {
        return Err("ticket identifier must be 1..=128 characters".to_string());
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'_' | b'-' | b'.'))
    {
        return Err(
            "ticket identifier contains invalid characters (allowed: A-Z, a-z, 0-9, '_', '-', '.')"
                .to_string(),
        );
    }
    Ok(trimmed.to_string())
}

/// Validate signing key bytes without ever echoing them in error strings.
pub fn validate_key_bytes(key: &[u8]) -> Result<(), String> {
    let max_len = usize::try_from(MAX_KEY_BYTES)
        .map_err(|_| "max key size exceeds platform usize".to_string())?;
    if key.is_empty() || key.len() > max_len {
        return Err(format!("signing key must be 1..={MAX_KEY_BYTES} bytes"));
    }
    Ok(())
}

/// Constant-time comparison of two 64-character hex MAC strings.
pub fn constant_time_eq_hex(pair: HexCompare<'_>) -> bool {
    const BLAKE3_HEX_LEN: usize = 64;
    let lb = pair.expected.as_bytes();
    let rb = pair.actual.as_bytes();
    if lb.len() != BLAKE3_HEX_LEN || rb.len() != BLAKE3_HEX_LEN {
        return false;
    }
    let mut diff: u8 = 0;
    for (a, b) in lb.iter().zip(rb.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}
