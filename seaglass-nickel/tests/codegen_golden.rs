#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Golden-file tests for the codegen binary.
//!
//! Runs `seaglass-codegen-compat` and compares each generated file against
//! checked-in golden files in `tests/golden/`. This locks codegen output
//! so table-driven refactoring can verify byte-identical results.

use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

fn must_ok<T, E: Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn must_some<T>(option: Option<T>, context: &str) -> T {
    match option {
        Some(value) => value,
        None => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

fn project_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    must_some(
        manifest.parent(),
        "seaglass-nickel should live under workspace root",
    )
    .to_path_buf()
}

fn codegen_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn run_codegen() {
    let _guard = must_ok(codegen_lock().lock(), "lock codegen test runner");
    let root = project_root();
    let status = must_ok(
        Command::new(env!("CARGO_BIN_EXE_seaglass-codegen-compat"))
            .current_dir(&root)
            .status(),
        "run seaglass-codegen-compat",
    );
    assert!(
        status.success(),
        "seaglass-codegen-compat exited with failure"
    );
}

fn assert_golden(generated_path: &Path, golden_path: &Path) {
    debug_assert!(generated_path.is_file());
    debug_assert!(golden_path.is_file());
    let generated = must_ok(
        std::fs::read_to_string(generated_path),
        &format!("read generated {}", generated_path.display()),
    );
    let golden = must_ok(
        std::fs::read_to_string(golden_path),
        &format!("read golden {}", golden_path.display()),
    );

    if generated != golden {
        let generated_lines: Vec<&str> = generated.lines().collect();
        let golden_lines: Vec<&str> = golden.lines().collect();
        let mut first_diff_line = 0usize;
        for (index, (generated_line, golden_line)) in
            generated_lines.iter().zip(golden_lines.iter()).enumerate()
        {
            if generated_line != golden_line {
                first_diff_line = index.saturating_add(1);
                break;
            }
        }
        if first_diff_line == 0 && generated_lines.len() != golden_lines.len() {
            let shorter_len = generated_lines.len().min(golden_lines.len());
            first_diff_line = shorter_len.saturating_add(1);
        }
        let diff_index = first_diff_line.saturating_sub(1);
        let generated_preview = generated_lines.get(diff_index).unwrap_or(&"<EOF>");
        let golden_preview = golden_lines.get(diff_index).unwrap_or(&"<EOF>");
        let file_name = must_some(
            golden_path.file_name(),
            "golden file should have a file name",
        );

        assert!(
            false,
            "Golden file mismatch: {}\n  Generated: {} bytes, {} lines\n  Golden:    {} bytes, {} lines\n  First diff at line {}\n  Generated: {:?}\n  Golden:    {:?}",
            file_name.to_string_lossy(),
            generated.len(),
            generated_lines.len(),
            golden.len(),
            golden_lines.len(),
            first_diff_line,
            generated_preview,
            golden_preview,
        );
        std::process::abort();
    }
}

/// Run codegen once, then check all generated files against golden copies.
#[test]
fn codegen_output_matches_golden_files() {
    run_codegen();

    let root = project_root();
    let generated_dir = root.join("seaglass-constants/src/generated");
    let golden_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    debug_assert!(generated_dir.is_dir());
    debug_assert!(golden_dir.is_dir());

    let rust_files = [
        "colors.rs",
        "config_constants.rs",
        "data_constants.rs",
        "dimensions.rs",
        "error_messages.rs",
        "keybindings.rs",
        "mod.rs",
        "regex_patterns.rs",
        "spacing.rs",
        "ui_constants.rs",
    ];
    debug_assert!(rust_files.contains(&"mod.rs"));

    for file in &rust_files {
        assert_golden(&generated_dir.join(file), &golden_dir.join(file));
    }

    assert_golden(
        &root.join("seaglass-web/src/theme.ncl"),
        &golden_dir.join("theme.ncl"),
    );
}

/// Each golden file should be non-empty and contain the @generated marker.
#[test]
fn golden_files_have_generated_marker() {
    let golden_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let entries = must_ok(std::fs::read_dir(&golden_dir), "read golden dir");

    for entry_result in entries {
        let entry = must_ok(entry_result, "read golden dir entry");
        let content = must_ok(std::fs::read_to_string(entry.path()), "read golden file");
        let file_name = entry.file_name().to_string_lossy().to_string();
        assert!(!content.is_empty(), "Golden file {file_name} is empty");
        assert!(
            content.contains("@generated"),
            "Golden file {file_name} missing @generated marker"
        );
    }
}

fn generated_artifact_paths(root: &Path) -> Vec<PathBuf> {
    let generated_dir = root.join("seaglass-constants/src/generated");
    let mut paths = vec![
        generated_dir.join("colors.rs"),
        generated_dir.join("config_constants.rs"),
        generated_dir.join("data_constants.rs"),
        generated_dir.join("dimensions.rs"),
        generated_dir.join("error_messages.rs"),
        generated_dir.join("keybindings.rs"),
        generated_dir.join("mod.rs"),
        generated_dir.join("regex_patterns.rs"),
        generated_dir.join("spacing.rs"),
        generated_dir.join("ui_constants.rs"),
        root.join("seaglass-web/src/generated_vars.css"),
        root.join("seaglass-web/src/theme.ncl"),
    ];
    paths.sort();
    paths
}

fn read_artifact_snapshot(paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|path| must_ok(std::fs::read_to_string(path), "read generated artifact"))
        .collect()
}

#[test]
fn codegen_regeneration_is_byte_idempotent() {
    run_codegen();
    let root = project_root();
    let paths = generated_artifact_paths(&root);
    let first_snapshot = read_artifact_snapshot(&paths);

    run_codegen();
    let second_snapshot = read_artifact_snapshot(&paths);

    assert_eq!(first_snapshot, second_snapshot);
}

/// The generated mod.rs should list all expected modules.
#[test]
fn golden_mod_rs_lists_all_modules() {
    let golden_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let content = must_ok(
        std::fs::read_to_string(golden_dir.join("mod.rs")),
        "read golden mod.rs",
    );

    assert!(
        content.contains("@generated"),
        "golden mod.rs missing @generated marker"
    );

    let expected_modules = [
        "colors",
        "config_constants",
        "data_constants",
        "dimensions",
        "error_messages",
        "keybindings",
        "regex_patterns",
        "spacing",
        "ui_constants",
    ];
    for module in &expected_modules {
        assert!(
            content.contains(&format!("pub mod {module};")),
            "mod.rs missing module: {module}"
        );
    }
}
