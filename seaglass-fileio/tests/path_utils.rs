#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use std::fmt::Debug;
use std::path::PathBuf;

use seaglass_fileio::path_utils::*;

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T>
where
    E: Debug,
{
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn temp_dir_or_return(context: &str) -> Option<tempfile::TempDir> {
    ok_or_return(tempfile::TempDir::new(), context)
}

// --- safe_join ---

#[test]
fn safe_join_valid() {
    let Some(result) = ok_or_return(safe_join("/base", "sub/file.txt"), "safe join valid path")
    else {
        return;
    };
    assert_eq!(result, PathBuf::from("/base/sub/file.txt"));
}

#[test]
fn safe_join_parent_dir_fails() {
    assert!(safe_join("/base", "../escape").is_err());
}

#[test]
fn safe_join_absolute_relative_fails() {
    assert!(safe_join("/base", "/etc/passwd").is_err());
}

// --- normalize_path ---

#[test]
fn normalize_removes_dot() {
    let result = normalize_path("a/./b/c");
    assert_eq!(result, PathBuf::from("a/b/c"));
}

#[test]
fn normalize_resolves_parent() {
    let result = normalize_path("a/b/../c");
    assert_eq!(result, PathBuf::from("a/c"));
}

#[test]
fn normalize_simple_path_unchanged() {
    let result = normalize_path("a/b/c");
    assert_eq!(result, PathBuf::from("a/b/c"));
}

// --- get_file_stem ---

#[test]
fn file_stem_basic() {
    assert_eq!(get_file_stem("data.csv"), Some("data".to_string()));
}

#[test]
fn file_stem_no_extension() {
    assert_eq!(get_file_stem("readme"), Some("readme".to_string()));
}

#[test]
fn file_stem_nested_path() {
    assert_eq!(
        get_file_stem("/path/to/file.json"),
        Some("file".to_string())
    );
}

// --- sanitize_filename ---

#[test]
fn sanitize_valid_filename() {
    let Some(result) = ok_or_return(sanitize_filename("report.csv"), "sanitize valid filename")
    else {
        return;
    };
    assert_eq!(result, "report.csv");
}

#[test]
fn sanitize_strips_path_separators() {
    let Some(result) = ok_or_return(
        sanitize_filename("../etc/passwd"),
        "sanitize filename with separators",
    ) else {
        return;
    };
    assert!(!result.contains('/'));
    assert!(!result.contains('\\'));
}

#[test]
fn sanitize_empty_fails() {
    assert!(sanitize_filename("").is_err());
}

// --- create_backup_filename_at ---

#[test]
fn backup_filename_includes_original_name() {
    let result = create_backup_filename_at("data.csv", 1_711_500_000);
    let name = result.to_string_lossy().to_string();
    assert!(name.contains("data.csv"));
    assert!(name.contains(".backup."));
    assert!(name.contains("1711500000"));
}

// --- is_path_within ---

#[test]
fn path_within_dir() {
    let Some(dir) = temp_dir_or_return("create temp dir for path_within_dir") else {
        return;
    };
    let file_path = dir.path().join("test.txt");
    let Some(()) = ok_or_return(
        std::fs::write(&file_path, "x"),
        "write path_within probe file",
    ) else {
        return;
    };
    let result = is_path_within(&file_path, dir.path());
    assert!(result.is_ok());
}
