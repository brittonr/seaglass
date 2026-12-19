//! Ephemeral collaborator/agent presence pills, share ticket badges, and reactive chart studio state.

/// Maximum collaborator/agent presence pills retained in UI state.
pub const MAX_PRESENCE_BADGES: u32 = 16;
/// Maximum display characters retained per collaborator/agent presence label.
pub const MAX_PRESENCE_LABEL_CHARS: u32 = 32;

const MAX_PRESENCE_BADGES_USIZE: usize = 16;
const MAX_PRESENCE_LABEL_CHARS_USIZE: usize = 32;
const MAX_PRESENCE_SCAN_ITEMS: usize = 256;
const MAX_PEER_ID_CHARS: usize = 48;
const REDACTED_LABEL: &str = "[redacted]";

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_false() -> bool {
    false
}

const fn default_zero_u64() -> u64 {
    0
}

/// Ephemeral collaborator or agent cursor presence badge (bounded and redacted).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PresenceBadge {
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

impl PresenceBadge {
    /// Build a bounded, secret/PII-redacted presence pill from raw peer metadata.
    pub fn sanitized(raw: &Self) -> Self {
        let peer_id = truncate_clean(&raw.peer_id, MAX_PEER_ID_CHARS);
        let display_label = sanitize_display_label(&raw.display_label);
        let node_id = raw
            .node_id
            .as_deref()
            .map(|val| truncate_clean(val, MAX_PEER_ID_CHARS))
            .filter(|val| !val.is_empty());
        let column = raw
            .column
            .as_deref()
            .map(|val| truncate_clean(val, MAX_PEER_ID_CHARS))
            .filter(|val| !val.is_empty());
        Self {
            peer_id,
            display_label,
            node_id,
            column,
            is_agent: raw.is_agent,
            updated_epoch_ms: raw.updated_epoch_ms,
        }
    }
}

/// Capability scope surfaced on share-ticket badges in the collaboration studio.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShareTicketScopeView {
    #[default]
    ReadOnlyDashboard,
    InteractiveFilter,
    CollaboratorEdit,
}

impl ShareTicketScopeView {
    /// Short badge text for UI status pills.
    pub const fn label(self) -> &'static str {
        match self {
            Self::ReadOnlyDashboard => "Read-Only Dashboard",
            Self::InteractiveFilter => "Interactive Filter",
            Self::CollaboratorEdit => "Collaborator Edit",
        }
    }
}

/// Compact share ticket summary badge (never contains raw signing keys or secrets).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ShareTicketBadge {
    pub ticket_id: String,
    pub doc_id: String,
    pub scope: ShareTicketScopeView,
    pub expires_epoch_secs: u64,
    #[serde(default = "default_false")]
    pub is_revoked: bool,
}

/// Complete reactive UI state for the chart + brush cross-filter + P2P presence panel.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartStudioState {
    pub spec: super::model::ChartSpec,
    pub series: super::model::ChartSeriesData,
    pub brush: Option<super::model::ChartBrushState>,
    pub promoted_filter: Option<super::model::PromotedFilterPredicate>,
    pub vega_lite_json: Option<String>,
    pub should_show_vega_lite: bool,
    pub presence: Vec<PresenceBadge>,
    pub share_tickets: Vec<ShareTicketBadge>,
    pub active_ticket_scope: Option<ShareTicketScopeView>,
    pub sync_heads_count: u32,
    pub is_loading: bool,
    pub status_message: Option<String>,
}

impl ChartStudioState {
    /// Switch chart type and refresh the cached Vega-Lite export if currently open.
    pub fn set_kind(&mut self, kind: super::model::ChartKind) {
        self.spec.kind = kind;
        if self.should_show_vega_lite {
            self.vega_lite_json = Some(super::vegalite::build_vega_lite_json(
                &self.spec,
                &self.series,
            ));
        }
    }

    /// Update the active brush selection and synchronize linked filter preview state.
    pub fn apply_brush(&mut self, brush: super::model::ChartBrushState) {
        if brush.is_active {
            self.promoted_filter = brush.promote_to_filter();
            self.brush = Some(brush);
        } else {
            self.clear_brush();
        }
    }

    /// Clear any active brush selection and pending promoted filter.
    pub fn clear_brush(&mut self) {
        self.brush = None;
        self.promoted_filter = None;
    }

    /// Emit and retain a typed `PromotedFilterPredicate` for the current active brush.
    pub fn promote_active_brush(&mut self) -> Option<super::model::PromotedFilterPredicate> {
        let promoted = self
            .brush
            .as_ref()
            .and_then(super::model::ChartBrushState::promote_to_filter);
        self.promoted_filter = promoted.clone();
        promoted
    }

    /// Toggle Vega-Lite JSON export drawer and populate deterministic JSON when opening.
    pub fn toggle_vega_lite_export(&mut self) {
        self.should_show_vega_lite = !self.should_show_vega_lite;
        if self.should_show_vega_lite {
            self.vega_lite_json = Some(super::vegalite::build_vega_lite_json(
                &self.spec,
                &self.series,
            ));
        }
    }

    /// Replace ephemeral presence badges using deterministic bounding and redaction.
    pub fn set_presence(&mut self, badges: &[PresenceBadge]) {
        self.presence = sanitize_presence_badges(badges);
    }

    /// Render the current chart spec, series, and brush overlay into deterministic SVG.
    pub fn render_svg(&self) -> String {
        super::render::render_chart_svg(&self.spec, &self.series, self.brush.as_ref())
    }
}

/// Deduplicate, redact, sort deterministically, and cap collaborator/agent presence badges.
pub fn sanitize_presence_badges(raw: &[PresenceBadge]) -> Vec<PresenceBadge> {
    debug_assert!(MAX_PRESENCE_BADGES_USIZE > 0);
    debug_assert!(MAX_PRESENCE_SCAN_ITEMS >= MAX_PRESENCE_BADGES_USIZE);
    let mut by_peer: std::collections::BTreeMap<String, PresenceBadge> =
        std::collections::BTreeMap::new();
    for entry in raw.iter().take(MAX_PRESENCE_SCAN_ITEMS) {
        let clean = PresenceBadge::sanitized(entry);
        if clean.peer_id.is_empty() {
            continue;
        }
        let should_replace = by_peer
            .get(&clean.peer_id)
            .is_none_or(|prev| clean.updated_epoch_ms >= prev.updated_epoch_ms);
        if should_replace && by_peer.len() < MAX_PRESENCE_SCAN_ITEMS {
            by_peer.insert(clean.peer_id.clone(), clean);
        }
    }
    let mut ordered: Vec<PresenceBadge> = by_peer.into_values().collect();
    ordered.sort_by(|left, right| {
        right
            .updated_epoch_ms
            .cmp(&left.updated_epoch_ms)
            .then_with(|| left.peer_id.cmp(&right.peer_id))
    });
    ordered.truncate(MAX_PRESENCE_BADGES_USIZE);
    ordered
}

fn sanitize_display_label(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "anonymous".to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    let has_sensitive_marker = trimmed.contains('@')
        || lower.contains("bearer ")
        || lower.contains("token=")
        || lower.contains("secret=")
        || lower.contains("sk-")
        || lower.contains("password=");
    if has_sensitive_marker {
        return REDACTED_LABEL.to_string();
    }
    truncate_clean(trimmed, MAX_PRESENCE_LABEL_CHARS_USIZE)
}

fn truncate_clean(raw: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(max_chars);
    for ch in raw.chars() {
        if ch.is_control() {
            continue;
        }
        if out.chars().count() >= max_chars {
            break;
        }
        out.push(ch);
    }
    out.trim().to_string()
}
