#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
use seaglass_fileio::path_utils::{normalize_path, safe_join, sanitize_filename};
use std::path::{Path, PathBuf};

// ── Generators ──────────────────────────────────────────────────────

fn safe_segment_gen() -> impl hegel::Generator<String> {
    // Path segments that won't cause issues
    sampled_from(vec![
        "data".to_string(),
        "output".to_string(),
        "files".to_string(),
        "test".to_string(),
        "report".to_string(),
    ])
}

fn filename_gen() -> impl hegel::Generator<String> {
    sampled_from(vec![
        "report.csv".to_string(),
        "data.json".to_string(),
        "output.parquet".to_string(),
        "results.xlsx".to_string(),
        "config.toml".to_string(),
        "test_file.txt".to_string(),
    ])
}

// ── Property Tests ──────────────────────────────────────────────────

#[hegel::test]
fn safe_join_rejects_parent_dir(tc: TestCase) {
    let base = tc.draw(safe_segment_gen());
    let attack = format!("../{}", tc.draw(safe_segment_gen()));

    let result = safe_join(&base, &attack);
    assert!(
        result.is_err(),
        "safe_join should reject '..' in relative path: {attack}"
    );
}

#[hegel::test]
fn safe_join_rejects_absolute_path(tc: TestCase) {
    let base = tc.draw(safe_segment_gen());
    let abs = format!("/{}", tc.draw(safe_segment_gen()));

    let result = safe_join(&base, &abs);
    assert!(
        result.is_err(),
        "safe_join should reject absolute relative path: {abs}"
    );
}

#[hegel::test]
fn safe_join_accepts_relative(tc: TestCase) {
    let base = tc.draw(safe_segment_gen());
    let relative = tc.draw(safe_segment_gen());

    let joined = match safe_join(&base, &relative) {
        Ok(path) => path,
        Err(error) => {
            assert!(
                false,
                "safe_join should accept simple relative path: {error:?}"
            );
            return;
        }
    };
    assert!(
        joined.starts_with(&base),
        "joined path should start with base"
    );
}

#[hegel::test]
fn normalize_removes_dots(_tc: TestCase) {
    let path = Path::new("a/./b/./c");
    let normalized = normalize_path(path);
    assert_eq!(
        normalized,
        PathBuf::from("a/b/c"),
        "normalize should remove '.' components"
    );
}

#[hegel::test]
fn normalize_resolves_parent(tc: TestCase) {
    let seg1 = tc.draw(safe_segment_gen());
    let seg2 = tc.draw(safe_segment_gen());

    let path_str = format!("{seg1}/{seg2}/..");
    let normalized = normalize_path(&path_str);

    assert_eq!(
        normalized,
        PathBuf::from(&seg1),
        "normalize should resolve '..' by removing parent"
    );
}

#[hegel::test]
fn normalize_idempotent(tc: TestCase) {
    let seg1 = tc.draw(safe_segment_gen());
    let seg2 = tc.draw(safe_segment_gen());
    let path = format!("{seg1}/{seg2}");

    let once = normalize_path(&path);
    let twice = normalize_path(&once);
    assert_eq!(once, twice, "normalize should be idempotent");
}

#[hegel::test]
fn sanitize_replaces_dangerous_chars(tc: TestCase) {
    let dangerous = tc.draw(sampled_from(vec![
        '/', '\\', ':', '*', '?', '"', '<', '>', '|',
    ]));
    let filename = format!("test{dangerous}file.csv");

    let sanitized = match sanitize_filename(&filename) {
        Ok(filename) => filename,
        Err(error) => {
            assert!(false, "sanitize should handle dangerous chars: {error:?}");
            return;
        }
    };
    assert!(
        !sanitized.contains(dangerous),
        "sanitized name should not contain '{dangerous}'"
    );
    assert!(
        sanitized.contains('_'),
        "dangerous chars should be replaced with '_'"
    );
}

#[hegel::test]
fn sanitize_preserves_safe_filenames(tc: TestCase) {
    let filename = tc.draw(filename_gen());
    let sanitized = match sanitize_filename(&filename) {
        Ok(filename) => filename,
        Err(error) => {
            assert!(false, "safe filename should sanitize cleanly: {error:?}");
            return;
        }
    };
    assert_eq!(
        sanitized, filename,
        "safe filenames should pass through unchanged"
    );
}

#[hegel::test]
fn sanitize_rejects_empty(_tc: TestCase) {
    let result = sanitize_filename("");
    assert!(result.is_err(), "empty filename should be rejected");
}

#[hegel::test]
fn sanitize_rejects_reserved_names(tc: TestCase) {
    let reserved = tc.draw(sampled_from(vec![
        "CON", "PRN", "AUX", "NUL", "COM1", "LPT1", "con", "prn", "aux", "nul", "com1", "lpt1",
    ]));

    let result = sanitize_filename(reserved);
    assert!(
        result.is_err(),
        "reserved name '{reserved}' should be rejected"
    );
}

#[hegel::test]
fn sanitize_output_nonempty(tc: TestCase) {
    let filename = tc.draw(filename_gen());
    let result = sanitize_filename(&filename);
    if let Ok(sanitized) = result {
        assert!(
            !sanitized.is_empty(),
            "sanitized output should never be empty"
        );
    }
}
