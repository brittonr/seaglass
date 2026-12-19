//! Unit tests for deterministic `.ncl` minimal line diff, patch verification, and Studio mapping.

#[test]
fn minimal_diff_returns_empty_for_identical_sources() {
    let src = "{\n  version = \"0.1.0\",\n  pipeline = [],\n}\n";
    let patches = super::compute_minimal_line_diff(src, src);
    assert_eq!(patches.len(), 0);
}

#[test]
fn minimal_diff_isolates_multiple_non_adjacent_hunks_and_roundtrips() {
    let before = "\
{
  version = \"0.1.0\",
  metadata = {
    name = \"Draft Pipeline\",
    description = \"Initial\",
  },
  pipeline = [
    { id = \"node-1\", name = \"Trim\" },
  ],
}
";
    let after = "\
{
  version = \"0.1.0\",
  metadata = {
    name = \"Verified Pipeline\",
    description = \"Initial\",
  },
  pipeline = [
    { id = \"node-1\", name = \"Trim\" },
    { id = \"node-2\", name = \"Uppercase\" },
  ],
}
";
    let patches = super::compute_minimal_line_diff(before, after);
    assert_eq!(patches.len(), 2);
    assert_eq!(patches[0].line_start, 4);
    assert_eq!(patches[0].line_end, 4);
    assert_eq!(
        patches[0].before_lines,
        vec!["    name = \"Draft Pipeline\","]
    );
    assert_eq!(
        patches[0].after_lines,
        vec!["    name = \"Verified Pipeline\","]
    );
    assert_eq!(patches[0].digest_b3.len(), 64);

    assert_eq!(patches[1].line_start, 9);
    assert_eq!(patches[1].before_lines.len(), 0);
    assert_eq!(
        patches[1].after_lines,
        vec!["    { id = \"node-2\", name = \"Uppercase\" },"]
    );

    let applied = super::apply_nickel_sync_patches(before, &patches).expect("patch apply succeeds");
    assert_eq!(applied, after);

    let unified = super::format_unified_diff(&patches);
    assert!(unified.contains("@@ -4,1 +4,1 @@"));
    assert!(unified.contains("-    name = \"Draft Pipeline\","));
    assert!(unified.contains("+    name = \"Verified Pipeline\","));
    assert!(unified.contains("+    { id = \"node-2\", name = \"Uppercase\" },"));
}

#[test]
fn apply_nickel_sync_patches_fails_closed_on_tampered_digest_or_stale_buffer() {
    let before = "line1\nline2\nline3\n";
    let after = "line1\nline2_edited\nline3\n";
    let mut patches = super::compute_minimal_line_diff(before, after);
    assert_eq!(patches.len(), 1);

    let stale = super::apply_nickel_sync_patches("line1\nother\nline3\n", &patches)
        .expect_err("stale buffer must fail closed");
    assert!(matches!(
        stale,
        super::NickelSyncError::BeforeLinesMismatch { line_start: 2 }
    ));

    patches[0].digest_b3 = "0".repeat(64);
    let tampered = super::apply_nickel_sync_patches(before, &patches)
        .expect_err("tampered digest must fail closed");
    assert!(matches!(
        tampered,
        super::NickelSyncError::DigestMismatch { .. }
    ));
}

#[test]
fn studio_patch_preview_mapping_counts_lines_and_preserves_digest() {
    let before = "a\nb\nc\n";
    let after = "a\nb2\nb3\nc\n";
    let patches = super::compute_minimal_line_diff(before, after);
    let preview = super::map_nickel_patches_to_studio(super::NickelPatchProjection {
        direction: "visual_to_nickel",
        target_source: after,
        patches: &patches,
        has_unapplied_changes: true,
    });
    assert_eq!(preview.direction, "visual_to_nickel");
    assert_eq!(preview.hunks.len(), 1);
    assert_eq!(preview.removed_line_count, 1);
    assert_eq!(preview.added_line_count, 2);
    assert_eq!(preview.total_changed_lines(), 3);
    assert!(preview.has_unapplied_changes);
    assert!(preview.source_digest_prefix().is_some());
}
