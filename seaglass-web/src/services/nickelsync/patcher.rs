//! Fail-closed `.ncl` patch digest verification and sequential hunk application.

/// Verify digests and context lines, then apply patches cleanly to `before`.
pub fn apply_nickel_sync_patches(
    before: &str,
    patches: &[super::NickelSyncPatch],
) -> Result<String, super::NickelSyncError> {
    let source_lines = super::split_source_lines(before);
    let line_count = super::usize_to_u32(source_lines.len());
    let mut output: Vec<String> = Vec::with_capacity(source_lines.len());
    let mut cursor: usize = 0;

    for patch in patches {
        verify_patch_digest(patch)?;
        let start_idx = super::u32_to_usize(patch.line_start.saturating_sub(1));
        if start_idx < cursor {
            return Err(super::NickelSyncError::OverlappingPatch {
                line_start: patch.line_start,
                cursor_line: super::usize_to_u32(cursor.saturating_add(1)),
            });
        }
        let end_idx = start_idx.saturating_add(patch.before_lines.len());
        if start_idx > source_lines.len() || end_idx > source_lines.len() {
            return Err(super::NickelSyncError::LineRangeOutOfBounds {
                line_start: patch.line_start,
                line_end: patch.line_end,
                line_count,
            });
        }
        debug_assert!(cursor <= start_idx);
        debug_assert!(end_idx <= source_lines.len());
        output.extend(
            source_lines[cursor..start_idx]
                .iter()
                .map(|s| (*s).to_string()),
        );
        let expected_slice = &source_lines[start_idx..end_idx];
        let is_matching = expected_slice
            .iter()
            .zip(patch.before_lines.iter())
            .all(|(actual, expected)| *actual == expected.as_str());
        if !is_matching {
            return Err(super::NickelSyncError::BeforeLinesMismatch {
                line_start: patch.line_start,
            });
        }
        output.extend(patch.after_lines.iter().cloned());
        cursor = end_idx;
    }

    output.extend(source_lines[cursor..].iter().map(|s| (*s).to_string()));
    let mut joined = output.join("\n");
    if before.ends_with('\n') && !joined.is_empty() {
        joined.push('\n');
    }
    Ok(joined)
}

pub(super) fn verify_patch_digest(
    patch: &super::NickelSyncPatch,
) -> Result<(), super::NickelSyncError> {
    let span = super::PatchLineSpan {
        line_start: patch.line_start,
        line_end: patch.line_end,
    };
    let actual = super::compute_patch_digest(span, &patch.before_lines, &patch.after_lines);
    if actual != patch.digest_b3 {
        return Err(super::NickelSyncError::DigestMismatch {
            expected: patch.digest_b3.clone(),
            actual,
        });
    }
    Ok(())
}
