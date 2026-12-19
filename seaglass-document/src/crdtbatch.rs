//! Durable Automerge CRDT sync batch exchange and non-persistent ephemeral presence framing.
//!
//! Durable document updates travel in [`SyncBatchEnvelope`] and merge into Automerge
//! (`AutoCommit::load_incremental`). Ephemeral collaborator/agent presence travels in
//! [`EphemeralPresenceFrame`] and is strictly kept out of Automerge change history.

/// Canonical schema version for durable Automerge sync batch envelopes.
pub const SYNC_BATCH_ENVELOPE_VERSION: &str = "seaglass.crdt-sync-batch.v1";
/// Maximum Automerge delta payload size accepted by a single sync batch (16 MiB).
pub const MAX_SYNC_BATCH_BYTES: usize = 16_777_216;
/// Maximum number of Automerge head hashes carried in a sync batch envelope.
pub const MAX_SYNC_HEADS: usize = 1_024;
/// Maximum peer/document identifier length.
const MAX_ID_LEN: usize = 128;
const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_false() -> bool {
    false
}

/// Parameters for exporting a durable Automerge sync batch from a local document.
#[derive(Debug, Clone, Copy)]
pub struct SyncExportRequest<'a> {
    pub doc_id: &'a str,
    pub peer_id: &'a str,
    pub since_heads: &'a [automerge::ChangeHash],
}

/// Durable Automerge CRDT sync batch exchanged between peers.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SyncBatchEnvelope {
    pub schema_version: String,
    pub doc_id: String,
    pub peer_id: String,
    #[serde(default = "default_empty_vec")]
    pub heads_hex: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub delta_bytes: Vec<u8>,
}

/// Result of applying a durable [`SyncBatchEnvelope`] to a local Automerge document.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SyncApplyOutcome {
    pub applied_ops: usize,
    #[serde(default = "default_empty_vec")]
    pub converged_heads_hex: Vec<String>,
    pub change_count: usize,
}

/// Ephemeral cursor/selection/agent presence frame (strictly excluded from Automerge history).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EphemeralPresenceFrame {
    pub doc_id: String,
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

/// Encode Automerge change hashes into sorted canonical 64-character lowercase hex strings.
pub fn heads_to_hex(heads: &[automerge::ChangeHash]) -> Vec<String> {
    let mut encoded: Vec<String> = heads.iter().map(change_hash_to_hex).collect();
    encoded.sort();
    debug_assert_eq!(encoded.len(), heads.len());
    encoded
}

/// Decode 64-character lowercase hex strings into Automerge [`automerge::ChangeHash`] values.
pub fn hex_to_heads(
    hex_heads: &[String],
) -> Result<Vec<automerge::ChangeHash>, crate::common::error::DocumentError> {
    if hex_heads.len() > MAX_SYNC_HEADS {
        return Err(crate::common::error::DocumentError::CapacityExceeded(
            format!(
                "sync envelope carries {} heads, limit is {MAX_SYNC_HEADS}",
                hex_heads.len()
            ),
        ));
    }
    let mut out = Vec::with_capacity(hex_heads.len());
    for hex in hex_heads {
        out.push(parse_change_hash_hex(hex)?);
    }
    debug_assert_eq!(out.len(), hex_heads.len());
    Ok(out)
}

/// Export a durable Automerge sync batch from `doc`, containing changes after `since_heads`
/// (or a full save when `since_heads` is empty).
pub fn export_sync_batch(
    doc: &mut automerge::AutoCommit,
    request: SyncExportRequest<'_>,
) -> Result<SyncBatchEnvelope, crate::common::error::DocumentError> {
    validate_identifier(request.doc_id)?;
    validate_identifier(request.peer_id)?;
    let heads = doc.get_heads();
    let delta_bytes = if request.since_heads.is_empty() {
        doc.save()
    } else {
        doc.save_after(request.since_heads)
    };
    if delta_bytes.len() > MAX_SYNC_BATCH_BYTES {
        return Err(crate::common::error::DocumentError::CapacityExceeded(
            format!(
                "sync batch is {} bytes, limit is {MAX_SYNC_BATCH_BYTES}",
                delta_bytes.len()
            ),
        ));
    }
    let heads_hex = heads_to_hex(&heads);
    debug_assert!(delta_bytes.len() <= MAX_SYNC_BATCH_BYTES);
    Ok(SyncBatchEnvelope {
        schema_version: SYNC_BATCH_ENVELOPE_VERSION.to_string(),
        doc_id: request.doc_id.to_string(),
        peer_id: request.peer_id.to_string(),
        heads_hex,
        delta_bytes,
    })
}

/// Apply a durable [`SyncBatchEnvelope`] to a local `AutoCommit` document and report the new heads.
pub fn apply_sync_update(
    doc: &mut automerge::AutoCommit,
    envelope: &SyncBatchEnvelope,
) -> Result<SyncApplyOutcome, crate::common::error::DocumentError> {
    validate_envelope(envelope)?;
    let applied_ops = if envelope.delta_bytes.is_empty() {
        0
    } else {
        doc.load_incremental(&envelope.delta_bytes)
            .map_err(|error| {
                crate::common::error::DocumentError::MergeError(format!(
                    "automerge sync apply failed: {error}"
                ))
            })?
    };
    let heads = doc.get_heads();
    if heads.len() > MAX_SYNC_HEADS {
        return Err(crate::common::error::DocumentError::CapacityExceeded(
            format!(
                "converged document has {} heads, limit is {MAX_SYNC_HEADS}",
                heads.len()
            ),
        ));
    }
    let converged_heads_hex = heads_to_hex(&heads);
    let change_count = doc.get_changes(&[]).len();
    debug_assert_eq!(converged_heads_hex.len(), heads.len());
    Ok(SyncApplyOutcome {
        applied_ops,
        converged_heads_hex,
        change_count,
    })
}

/// Export a durable sync batch from a typed [`crate::pipeline::PipelineDocument`].
pub fn export_pipeline_sync_batch(
    doc: &mut crate::pipeline::PipelineDocument,
    request: SyncExportRequest<'_>,
) -> Result<SyncBatchEnvelope, crate::common::error::DocumentError> {
    doc.mutate_raw_for_storage(|raw| export_sync_batch(raw, request))
}

/// Apply a durable sync batch into a typed [`crate::pipeline::PipelineDocument`], invalidating cache.
pub fn apply_pipeline_sync_update(
    doc: &mut crate::pipeline::PipelineDocument,
    envelope: &SyncBatchEnvelope,
) -> Result<SyncApplyOutcome, crate::common::error::DocumentError> {
    doc.mutate_raw_for_storage(|raw| apply_sync_update(raw, envelope))
}

fn validate_envelope(
    envelope: &SyncBatchEnvelope,
) -> Result<(), crate::common::error::DocumentError> {
    debug_assert_ne!(SYNC_BATCH_ENVELOPE_VERSION, "");
    if envelope.schema_version != SYNC_BATCH_ENVELOPE_VERSION {
        return Err(crate::common::error::DocumentError::ValidationError(
            format!(
                "unsupported sync schema_version '{}'",
                envelope.schema_version
            ),
        ));
    }
    validate_identifier(&envelope.doc_id)?;
    validate_identifier(&envelope.peer_id)?;
    if envelope.heads_hex.len() > MAX_SYNC_HEADS {
        return Err(crate::common::error::DocumentError::CapacityExceeded(
            format!(
                "sync envelope carries {} heads, limit is {MAX_SYNC_HEADS}",
                envelope.heads_hex.len()
            ),
        ));
    }
    if envelope.delta_bytes.len() > MAX_SYNC_BATCH_BYTES {
        return Err(crate::common::error::DocumentError::CapacityExceeded(
            format!(
                "sync batch is {} bytes, limit is {MAX_SYNC_BATCH_BYTES}",
                envelope.delta_bytes.len()
            ),
        ));
    }
    debug_assert!(envelope.delta_bytes.len() <= MAX_SYNC_BATCH_BYTES);
    Ok(())
}

fn validate_identifier(value: &str) -> Result<(), crate::common::error::DocumentError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_ID_LEN || trimmed.chars().any(char::is_control) {
        return Err(crate::common::error::DocumentError::ValidationError(
            format!("sync identifier must be 1..={MAX_ID_LEN} printable characters"),
        ));
    }
    debug_assert_ne!(trimmed, "");
    Ok(())
}

fn change_hash_to_hex(hash: &automerge::ChangeHash) -> String {
    let mut out = String::with_capacity(64);
    for byte in hash.0 {
        out.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(HEX_DIGITS[usize::from(byte & 0x0f)]));
    }
    debug_assert_eq!(out.len(), 64);
    out
}

fn parse_change_hash_hex(
    hex: &str,
) -> Result<automerge::ChangeHash, crate::common::error::DocumentError> {
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(crate::common::error::DocumentError::ValidationError(
            format!("invalid 64-char hex change hash '{hex}'"),
        ));
    }
    let mut bytes = [0_u8; 32];
    for (idx, pair) in hex.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let hi = decode_hex_nibble(pair[0])?;
        let lo = decode_hex_nibble(pair[1])?;
        bytes[idx] = (hi << 4) | lo;
    }
    Ok(automerge::ChangeHash(bytes))
}

const fn hex_nibble_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte.wrapping_sub(b'0')),
        b'a'..=b'f' => Some(byte.wrapping_sub(b'a').wrapping_add(10)),
        b'A'..=b'F' => Some(byte.wrapping_sub(b'A').wrapping_add(10)),
        _ => None,
    }
}

fn decode_hex_nibble(byte: u8) -> Result<u8, crate::common::error::DocumentError> {
    match hex_nibble_value(byte) {
        Some(nibble) => Ok(nibble),
        None => Err(crate::common::error::DocumentError::ValidationError(
            "invalid hex nibble".to_string(),
        )),
    }
}
