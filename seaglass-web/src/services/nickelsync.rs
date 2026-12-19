//! Pure deterministic span-preserving `.ncl` line diff and patch verification engine.

pub mod hunks;
pub mod patcher;

#[cfg(test)]
mod tests;

pub use hunks::{compute_minimal_line_diff, format_unified_diff};
pub use patcher::apply_nickel_sync_patches;

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

/// Inclusive 1-based line span for a minimal `.ncl` patch hunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatchLineSpan {
    pub line_start: u32,
    pub line_end: u32,
}

/// Minimal line-level patch between two `.ncl` source snapshots with a BLAKE3 integrity digest.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NickelSyncPatch {
    pub line_start: u32,
    pub line_end: u32,
    #[serde(default = "default_empty_vec")]
    pub before_lines: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub after_lines: Vec<String>,
    pub digest_b3: String,
}

/// Errors produced when verifying or applying a [`NickelSyncPatch`] sequence.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NickelSyncError {
    #[error("patch digest mismatch: expected {expected}, computed {actual}")]
    DigestMismatch { expected: String, actual: String },
    #[error("patch line range {line_start}..={line_end} is out of bounds for {line_count} lines")]
    LineRangeOutOfBounds {
        line_start: u32,
        line_end: u32,
        line_count: u32,
    },
    #[error("patch lines at line {line_start} do not match current .ncl buffer")]
    BeforeLinesMismatch { line_start: u32 },
    #[error("overlapping or unsorted patch at line {line_start} (cursor at line {cursor_line})")]
    OverlappingPatch { line_start: u32, cursor_line: u32 },
}

/// Structured projection inputs for converting `.ncl` sync patches into Studio preview state.
#[derive(Debug, Clone, Copy)]
pub struct NickelPatchProjection<'a> {
    pub direction: &'a str,
    pub target_source: &'a str,
    pub patches: &'a [NickelSyncPatch],
    pub has_unapplied_changes: bool,
}

/// Compute a canonical BLAKE3 hex digest over a single `.ncl` patch hunk.
pub fn compute_patch_digest(
    span: PatchLineSpan,
    before_lines: &[String],
    after_lines: &[String],
) -> String {
    let mut material = DigestMaterial::with_capacity(64);
    material
        .bytes
        .extend_from_slice(b"seaglass.nickel-sync-patch.v1\0");
    material
        .bytes
        .extend_from_slice(&span.line_start.to_le_bytes());
    material
        .bytes
        .extend_from_slice(&span.line_end.to_le_bytes());
    material.push_lines(before_lines);
    material.push_lines(after_lines);
    seaglass_registry_model::process_port_blake3_hex(&material.bytes)
}

/// Compute a canonical BLAKE3 hex digest for a full `.ncl` source text.
pub fn compute_nickel_source_digest(source: &str) -> String {
    seaglass_registry_model::process_port_blake3_hex(source.as_bytes())
}

/// Map minimal `.ncl` sync patches into a `seaglass-ui` Studio patch preview DTO.
pub fn map_nickel_patches_to_studio(
    projection: NickelPatchProjection<'_>,
) -> seaglass_ui::components::studio::NickelPatchPreviewDto {
    let mut added_count: usize = 0;
    let mut removed_count: usize = 0;
    let mut hunks = Vec::with_capacity(projection.patches.len());
    for patch in projection.patches {
        added_count = added_count.saturating_add(patch.after_lines.len());
        removed_count = removed_count.saturating_add(patch.before_lines.len());
        hunks.push(seaglass_ui::components::studio::NickelPatchHunkDto {
            line_start: patch.line_start,
            line_end: patch.line_end,
            before_lines: patch.before_lines.clone(),
            after_lines: patch.after_lines.clone(),
            digest_b3: patch.digest_b3.clone(),
        });
    }
    debug_assert_eq!(hunks.len(), projection.patches.len());
    let digest = compute_nickel_source_digest(projection.target_source);
    debug_assert_eq!(digest.len(), 64);
    seaglass_ui::components::studio::NickelPatchPreviewDto {
        direction: projection.direction.to_string(),
        hunks,
        added_line_count: usize_to_u32(added_count),
        removed_line_count: usize_to_u32(removed_count),
        source_digest_b3: Some(digest),
        has_unapplied_changes: projection.has_unapplied_changes,
    }
}

pub(crate) fn split_source_lines(source: &str) -> Vec<&str> {
    if source.is_empty() {
        Vec::new()
    } else {
        source.lines().collect()
    }
}

pub(crate) fn usize_to_u32(value: usize) -> u32 {
    match u32::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u32::MAX,
    }
}

pub(crate) fn usize_to_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}

pub(crate) fn u32_to_usize(value: u32) -> usize {
    match usize::try_from(value) {
        Ok(converted) => converted,
        Err(_) => usize::MAX,
    }
}

struct DigestMaterial {
    bytes: Vec<u8>,
}

impl DigestMaterial {
    fn with_capacity(capacity_bytes: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(capacity_bytes),
        }
    }

    fn push_lines(&mut self, lines: &[String]) {
        let count = usize_to_u64(lines.len());
        self.bytes.extend_from_slice(&count.to_le_bytes());
        for line in lines {
            let len = usize_to_u64(line.len());
            self.bytes.extend_from_slice(&len.to_le_bytes());
            self.bytes.extend_from_slice(line.as_bytes());
        }
    }
}
