//! Ephemeral in-memory collaborator and agent presence tracking.
//!
//! Presence cursors live strictly in memory and are NEVER persisted to Automerge
//! document history.

/// Default maximum tracked peers in a single ephemeral presence registry.
pub const DEFAULT_MAX_PRESENCE_PEERS: u32 = 64;
/// Hard cap on tracked peers to keep presence memory strictly bounded.
pub const HARD_MAX_PRESENCE_PEERS: u32 = 256;
/// Default ephemeral cursor stale TTL in milliseconds (30 seconds).
pub const DEFAULT_PRESENCE_TTL_MS: u64 = 30_000;
/// Maximum display label or identifier length.
const MAX_TEXT_LEN: usize = 128;

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_false() -> bool {
    false
}

/// Ephemeral cursor / selection focus for one human collaborator or AI agent peer.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PresenceCursor {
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

/// Explicit clock and TTL window for stale presence pruning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresenceWindow {
    pub now_epoch_ms: u64,
    pub ttl_ms: u64,
}

/// Bounded in-memory registry of active collaborator/agent cursors.
///
/// Intentionally has no Automerge persistence methods so presence jitter never
/// enters durable CRDT history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenceRegistry {
    max_peers: usize,
    cursors: std::collections::BTreeMap<String, PresenceCursor>,
}

impl Default for PresenceRegistry {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_PRESENCE_PEERS)
    }
}

impl PresenceRegistry {
    /// Create a bounded ephemeral presence registry.
    pub fn new(max_peers: u32) -> Self {
        let clamped_peers = max_peers.clamp(1, HARD_MAX_PRESENCE_PEERS);
        let max_peer_count = match usize::try_from(clamped_peers) {
            Ok(count) => count,
            Err(_) => usize::MAX,
        };
        debug_assert!((1..=HARD_MAX_PRESENCE_PEERS).contains(&clamped_peers));
        Self {
            max_peers: max_peer_count,
            cursors: std::collections::BTreeMap::new(),
        }
    }

    /// Insert or refresh a peer cursor after validating printable bounded text.
    pub fn upsert(&mut self, cursor: PresenceCursor) -> Result<(), String> {
        let sanitized = sanitize_cursor(cursor)?;
        let is_existing = self.cursors.contains_key(&sanitized.peer_id);
        if !is_existing && self.cursors.len() >= self.max_peers {
            self.evict_oldest_peer();
        }
        self.cursors.insert(sanitized.peer_id.clone(), sanitized);
        debug_assert!(self.cursors.len() <= self.max_peers);
        debug_assert_ne!(self.cursors.len(), 0);
        Ok(())
    }

    /// Remove a peer cursor explicitly (e.g., on disconnect).
    pub fn remove(&mut self, peer_id: &str) -> Option<PresenceCursor> {
        self.cursors.remove(peer_id)
    }

    /// Remove all cursors older than `window.ttl_ms` relative to `window.now_epoch_ms`.
    pub fn prune_stale(&mut self, window: PresenceWindow) -> u32 {
        let before = self.cursors.len();
        self.cursors.retain(|_, cursor| {
            window.now_epoch_ms.saturating_sub(cursor.updated_epoch_ms) <= window.ttl_ms
        });
        let removed = before.saturating_sub(self.cursors.len());
        debug_assert!(self.cursors.len() <= before);
        count_u32(removed)
    }

    /// Return deterministically ordered active cursors within `window`.
    pub fn active_cursors(&self, window: PresenceWindow) -> Vec<PresenceCursor> {
        let active: Vec<PresenceCursor> = self
            .cursors
            .values()
            .filter(|cursor| {
                window.now_epoch_ms.saturating_sub(cursor.updated_epoch_ms) <= window.ttl_ms
            })
            .cloned()
            .collect();
        debug_assert!(active.len() <= self.cursors.len());
        active
    }

    /// Return all currently stored cursors without pruning.
    pub fn snapshot(&self) -> Vec<PresenceCursor> {
        self.cursors.values().cloned().collect()
    }

    /// Number of currently tracked peers.
    pub fn len(&self) -> u32 {
        count_u32(self.cursors.len())
    }

    /// Whether no peers are currently tracked.
    pub fn is_empty(&self) -> bool {
        self.cursors.is_empty()
    }

    /// Drop all ephemeral cursors.
    pub fn clear(&mut self) {
        self.cursors.clear();
        debug_assert_eq!(self.cursors.len(), 0);
    }

    fn evict_oldest_peer(&mut self) {
        let oldest_key = self
            .cursors
            .iter()
            .min_by_key(|(peer_id, cursor)| (cursor.updated_epoch_ms, peer_id.as_str()))
            .map(|(peer_id, _)| peer_id.clone());
        if let Some(key) = oldest_key {
            self.cursors.remove(&key);
        }
    }
}

pub(crate) struct TextField<'a> {
    name: &'a str,
    value: &'a str,
}

pub(crate) fn count_u32(value: usize) -> u32 {
    match u32::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u32::MAX,
    }
}

fn sanitize_cursor(cursor: PresenceCursor) -> Result<PresenceCursor, String> {
    let peer_id = sanitize_required(TextField {
        name: "peer_id",
        value: &cursor.peer_id,
    })?;
    let display_label = sanitize_required(TextField {
        name: "display_label",
        value: &cursor.display_label,
    })?;
    let node_id = match cursor.node_id.as_deref() {
        Some(raw) => Some(sanitize_required(TextField {
            name: "node_id",
            value: raw,
        })?),
        None => None,
    };
    let column = match cursor.column.as_deref() {
        Some(raw) => Some(sanitize_required(TextField {
            name: "column",
            value: raw,
        })?),
        None => None,
    };
    debug_assert_ne!(peer_id, "");
    debug_assert_ne!(display_label, "");
    Ok(PresenceCursor {
        peer_id,
        display_label,
        node_id,
        column,
        is_agent: cursor.is_agent,
        updated_epoch_ms: cursor.updated_epoch_ms,
    })
}

pub(crate) fn sanitize_required(field: TextField<'_>) -> Result<String, String> {
    let trimmed = field.value.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_TEXT_LEN || trimmed.chars().any(char::is_control) {
        return Err(format!(
            "{} must be 1..={MAX_TEXT_LEN} printable characters",
            field.name
        ));
    }
    debug_assert_ne!(trimmed, "");
    Ok(trimmed.to_string())
}
