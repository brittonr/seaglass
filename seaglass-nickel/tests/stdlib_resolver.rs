#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for stdlib_resolver — import resolution for Nickel stdlib files.

use seaglass_config_nickel::stdlib_resolver::{
    embedded_stdlib, preprocess_stdlib_imports, stdlib_filenames, STDLIB_FILENAMES,
};
use std::fmt::Display;

const STDLIB_INLINE_GROWTH_MIN_FACTOR: usize = 10;

fn must_ok<T, E: Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

// ---------------------------------------------------------------------------
// embedded_stdlib
// ---------------------------------------------------------------------------

#[test]
fn embedded_stdlib_contains_all_known_files() {
    let stdlib = embedded_stdlib();
    for filename in STDLIB_FILENAMES {
        assert!(
            stdlib.contains_key(filename),
            "missing stdlib file: {filename}"
        );
    }
}

#[test]
fn embedded_stdlib_files_are_nonempty() {
    let stdlib = embedded_stdlib();
    for (name, content) in &stdlib {
        assert!(!content.is_empty(), "stdlib file {name} is empty");
    }
}

#[test]
fn embedded_stdlib_count_matches_filenames() {
    let stdlib = embedded_stdlib();
    assert_eq!(stdlib.len(), STDLIB_FILENAMES.len());
}

#[test]
fn stdlib_filenames_returns_known_list() {
    let names = stdlib_filenames();
    assert_eq!(names.len(), STDLIB_FILENAMES.len());
    assert!(names.contains(&"common.ncl"));
    assert!(names.contains(&"transforms.ncl"));
    assert!(names.contains(&"patterns.ncl"));
    assert!(names.contains(&"validations.ncl"));
    assert!(names.contains(&"mappings.ncl"));
    assert!(names.contains(&"recipes.ncl"));
    assert!(names.contains(&"validations_finance.ncl"));
    assert!(names.contains(&"presets/data_cleaning.ncl"));
    assert!(names.contains(&"presets/csv_to_parquet.ncl"));
    assert!(names.contains(&"presets/field_mapping.ncl"));
    assert!(names.contains(&"environments/development.ncl"));
    assert!(names.contains(&"environments/production.ncl"));
}

// ---------------------------------------------------------------------------
// preprocess_stdlib_imports
// ---------------------------------------------------------------------------

#[test]
fn no_imports_returns_unchanged() {
    let source = "{ version = \"1.0\", pipeline = [] }";
    let result = preprocess_stdlib_imports(source);
    assert_eq!(result, source);
}

#[test]
fn unknown_import_left_untouched() {
    let source = r#"let X = import "custom_lib.ncl" in X"#;
    let result = preprocess_stdlib_imports(source);
    assert!(result.contains(r#"import "custom_lib.ncl""#));
}

#[test]
fn transforms_import_replaced() {
    let source = r#"let T = import "transforms.ncl" in T.upper "col""#;
    let result = preprocess_stdlib_imports(source);
    // The direct import should be replaced — result is much longer
    assert!(result.len() > source.len());
    // The first line should no longer start with the import
    let first_line = result.lines().next().unwrap_or("");
    assert!(!first_line.contains(r#"import "transforms.ncl""#));
}

#[test]
fn patterns_import_replaced() {
    let source = r#"let P = import "patterns.ncl" in P.pipeline "1" "desc" []"#;
    let result = preprocess_stdlib_imports(source);
    let first_line = result.lines().next().unwrap_or("");
    assert!(!first_line.contains(r#"import "patterns.ncl""#));
    assert!(result.len() > source.len());
}

#[test]
fn multiple_imports_replaced() {
    let source = "let T = import \"transforms.ncl\" in\nlet P = import \"patterns.ncl\" in\nP.pipeline \"1\" \"test\" [T.upper \"x\"]";
    let result = preprocess_stdlib_imports(source);
    // Both user-level imports should be resolved — the result is dominated
    // by inlined stdlib content. The user's original import lines should not
    // appear verbatim (they may appear in comments within inlined content).
    assert!(
        result.len() > source.len().saturating_mul(STDLIB_INLINE_GROWTH_MIN_FACTOR),
        "result should be much larger after inlining"
    );
    // The user's first two lines should not contain bare import statements
    let lines: Vec<&str> = result.lines().collect();
    assert!(!lines[0].trim_start().starts_with("let T = import"));
    assert!(!lines[1].trim_start().starts_with("let P = import"));
}

#[test]
fn comment_line_import_preserved() {
    let source = r#"# Usage: let T = import "transforms.ncl" in
{ version = "1.0", pipeline = [] }"#;
    let result = preprocess_stdlib_imports(source);
    // The comment should still contain the import text
    assert!(result.contains(r#"import "transforms.ncl""#));
}

#[test]
fn indented_comment_preserved() {
    let source = r#"  # let T = import "transforms.ncl" in
{ version = "1.0", pipeline = [] }"#;
    let result = preprocess_stdlib_imports(source);
    assert!(result.contains(r#"import "transforms.ncl""#));
}

#[test]
fn preprocessed_source_is_idempotent() {
    let source = r#"let T = import "transforms.ncl" in T.upper "col""#;
    let first = preprocess_stdlib_imports(source);
    let second = preprocess_stdlib_imports(&first);
    // After first pass, no stdlib imports remain, so second pass is a no-op
    assert_eq!(first, second);
}

// ---------------------------------------------------------------------------
// Native stdlib_dir
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::must_ok;
    use seaglass_config_nickel::stdlib_resolver::{materialize_stdlib_at, try_stdlib_dir};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn unique_temp_path(name: &str) -> std::path::PathBuf {
        let next = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "seaglass-stdlib-test-{}-{name}-{next}",
            std::process::id()
        ))
    }

    #[test]
    fn stdlib_dir_exists() {
        let dir = must_ok(try_stdlib_dir(), "materialize stdlib dir");
        let path = dir.path();
        assert!(path.exists(), "stdlib dir should exist: {}", path.display());
        assert!(path.is_dir());
    }

    #[test]
    fn stdlib_dir_contains_files() {
        let dir = must_ok(try_stdlib_dir(), "materialize stdlib dir");
        for filename in super::STDLIB_FILENAMES {
            let path = dir.path().join(filename);
            assert!(path.exists(), "missing: {}", path.display());
            let metadata = must_ok(std::fs::metadata(&path), "read stdlib file metadata");
            assert!(metadata.len() > 0, "{filename} should not be empty");
        }
    }

    #[test]
    fn stdlib_dir_is_removed_when_dropped() {
        let dir = must_ok(try_stdlib_dir(), "materialize stdlib dir");
        let path = dir.path().to_path_buf();
        assert!(
            path.is_dir(),
            "stdlib dir should exist while held: {}",
            path.display()
        );

        drop(dir);

        assert!(
            !path.exists(),
            "stdlib dir must not outlive its owner: {}",
            path.display()
        );
    }

    #[test]
    fn materialize_stdlib_at_writes_complete_tree() {
        let dir = unique_temp_path("complete");
        let result = materialize_stdlib_at(&dir);
        must_ok(result, "materialize stdlib fixture");

        for filename in super::STDLIB_FILENAMES {
            let path = dir.join(filename);
            assert!(path.exists(), "missing: {}", path.display());
            let metadata = must_ok(std::fs::metadata(&path), "read stdlib file metadata");
            assert!(metadata.len() > 0, "{filename} should not be empty");
        }

        if dir.exists() {
            must_ok(
                std::fs::remove_dir_all(&dir),
                "remove stdlib fixture directory",
            );
        }
    }

    #[test]
    fn materialize_stdlib_at_fails_when_target_is_file() {
        let target = unique_temp_path("not-dir");
        must_ok(
            std::fs::write(&target, b"not a directory"),
            "write fixture file",
        );

        let error = materialize_stdlib_at(&target).expect_err("file target must fail");
        let message = error.to_string();
        assert!(
            message.contains("create stdlib directory"),
            "message should identify operation: {message}"
        );
        assert!(
            message.contains(&target.display().to_string()),
            "message should include path: {message}"
        );

        if target.exists() {
            must_ok(std::fs::remove_file(&target), "remove stdlib fixture file");
        }
    }
}
