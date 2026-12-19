//! Automatic resolution of bundled Nickel stdlib files.
//!
//! On native: materializes embedded stdlib to a fresh private temp directory
//! that is removed when its owner drops, and exposes the path for Nickel's import
//! resolver.
//!
//! On WASM: preprocesses source strings to inline stdlib content in place
//! of `import "X.ncl"` expressions, since WASM has no filesystem.

struct ImportReplacement<'a> {
    source: &'a str,
    filename: &'a str,
    content: &'a str,
}

/// Known stdlib filenames in the order they appear in the stdlib module.
pub const STDLIB_FILENAMES: &[&str] = &[
    "common.ncl",
    "transforms.ncl",
    "patterns.ncl",
    "validations.ncl",
    "mappings.ncl",
    "recipes.ncl",
    "validations_finance.ncl",
    "presets/data_cleaning.ncl",
    "presets/csv_to_parquet.ncl",
    "presets/field_mapping.ncl",
    "environments/development.ncl",
    "environments/production.ncl",
];

/// Returns a map of stdlib filename → file content.
///
/// All content is compiled into the binary via `include_str!`.
/// Pure function — no I/O.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional core returns diagnostics while caller-owned tests assert outcomes"
    )
)]
pub fn embedded_stdlib() -> std::collections::HashMap<&'static str, &'static str> {
    let mut map = std::collections::HashMap::with_capacity(STDLIB_FILENAMES.len());
    map.insert("common.ncl", crate::contracts::COMMON);
    map.insert("transforms.ncl", crate::stdlib::TRANSFORMS);
    map.insert("patterns.ncl", crate::stdlib::PATTERNS);
    map.insert("validations.ncl", crate::stdlib::VALIDATIONS);
    map.insert("mappings.ncl", crate::stdlib::MAPPINGS);
    map.insert("recipes.ncl", crate::stdlib::RECIPES);
    map.insert(
        "validations_finance.ncl",
        crate::stdlib::VALIDATIONS_FINANCE,
    );
    map.insert(
        "presets/data_cleaning.ncl",
        crate::stdlib::PRESET_DATA_CLEANING,
    );
    map.insert(
        "presets/csv_to_parquet.ncl",
        crate::stdlib::PRESET_CSV_TO_PARQUET,
    );
    map.insert(
        "presets/field_mapping.ncl",
        crate::stdlib::PRESET_FIELD_MAPPING,
    );
    map.insert(
        "environments/development.ncl",
        crate::stdlib::ENV_DEVELOPMENT,
    );
    map.insert("environments/production.ncl", crate::stdlib::ENV_PRODUCTION);
    map
}

/// Returns the list of known stdlib filenames.
pub fn stdlib_filenames() -> &'static [&'static str] {
    STDLIB_FILENAMES
}

// ---------------------------------------------------------------------------
// Native: materialize stdlib to a temp directory
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
mod native;

/// Prefix of every materialized stdlib directory under the temp root.
pub const STDLIB_DIR_PREFIX: &str = "seaglass-config-nickel-stdlib-";

/// Number of seconds in one day (`24 * 60 * 60`).
const SECONDS_PER_DAY: u64 = 86_400;

/// Age after which an ownerless stdlib directory is treated as stale.
const STALE_STDLIB_DIR_AGE: std::time::Duration = std::time::Duration::from_secs(SECONDS_PER_DAY);

/// Best-effort sweep of stdlib directories whose owner never dropped.
///
/// A killed process (`SIGKILL`, `std::process::abort`, an OOM kill) skips `TempDir`'s
/// cleanup, and each evaluation materializes one directory, so a repeated test or batch
/// run can leave thousands behind and fill the temp filesystem. Only entries with the
/// stdlib prefix and an old modification time are removed; failures are ignored because
/// the sweep must never fail an evaluation.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "the temp root is process configuration owned by this shell boundary"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "stale-directory age needs the wall clock; it does not affect evaluation output"
    )
)]
fn sweep_stale_stdlib_dirs() {
    // One scan per process: every evaluation materializes a directory, and a repeated
    // scan of a large temp root would cost more than it saves.
    static SWEPT: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    SWEPT.get_or_init(|| {
        sweep_stale_stdlib_dirs_in(
            &std::env::temp_dir(),
            std::time::SystemTime::now(),
            STALE_STDLIB_DIR_AGE,
        );
    });
}

/// Functional core: remove `STDLIB_DIR_PREFIX` directories older than `max_age`.
fn sweep_stale_stdlib_dirs_in(
    base: &std::path::Path,
    now: std::time::SystemTime,
    max_age: std::time::Duration,
) {
    debug_assert!(
        !STDLIB_DIR_PREFIX.is_empty(),
        "stdlib directory prefix must not be empty"
    );
    debug_assert!(
        !base.as_os_str().is_empty(),
        "sweep base path must not be empty"
    );
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.starts_with(STDLIB_DIR_PREFIX) {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_dir() {
            continue;
        }
        let Ok(modified) = metadata.modified() else {
            continue;
        };
        let Ok(age) = now.duration_since(modified) else {
            continue;
        };
        if age < max_age {
            continue;
        }
        // Best effort: another process may be removing it, or the entry may be busy.
        let _swept = std::fs::remove_dir_all(entry.path());
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::{materialize_stdlib_at, try_stdlib_dir, StdlibDir};

// ---------------------------------------------------------------------------
// WASM: preprocess import statements by inlining stdlib content
// ---------------------------------------------------------------------------

/// Scan source for `import "X.ncl"` where X is a known stdlib file,
/// and replace each occurrence with `({file_content})`.
///
/// Unknown imports are left untouched — Nickel will report the error.
/// Comment lines (starting with `#`) are skipped — import tokens in
/// comments are documentation, not real imports.
///
/// Stdlib content that itself contains real `import` statements (e.g.,
/// `patterns.ncl` imports `transforms.ncl`) is resolved before inlining.
///
/// Pure function — no I/O.
pub fn preprocess_stdlib_imports(source: &str) -> String {
    debug_assert!(
        !STDLIB_FILENAMES.is_empty(),
        "stdlib file list should not be empty"
    );
    let bundled_files = embedded_stdlib();
    debug_assert_eq!(
        bundled_files.len(),
        STDLIB_FILENAMES.len(),
        "embedded stdlib should contain every known file"
    );
    let stdlib_file_count = bundled_files.len();

    // First, resolve inter-stdlib imports within the stdlib files.
    // E.g., patterns.ncl has `let T = import "transforms.ncl" in`.
    // We strip comment lines from stdlib content before resolving to
    // avoid replacing import tokens inside documentation comments.
    let mut resolved_stdlib: std::collections::HashMap<&str, String> =
        std::collections::HashMap::with_capacity(stdlib_file_count);
    for (filename, content) in &bundled_files {
        let mut resolved = content.to_string();
        for (inner_name, inner_content) in &bundled_files {
            if *inner_name == *filename {
                continue;
            }
            resolved = replace_imports_skip_comments(ImportReplacement {
                source: &resolved,
                filename: inner_name,
                content: inner_content,
            });
        }
        resolved_stdlib.insert(filename, resolved);
    }

    // Now replace imports in the user source with fully-resolved content.
    let mut result = source.to_string();
    for (filename, resolved_content) in &resolved_stdlib {
        result = replace_imports_skip_comments(ImportReplacement {
            source: &result,
            filename,
            content: resolved_content,
        });
    }

    result
}

/// Replace `import "filename"` with `({content})` on non-comment lines.
///
/// A line is considered a comment if its trimmed form starts with `#`.
/// This avoids replacing import tokens inside documentation comments
/// like `#   let T = import "transforms.ncl" in ...`.
fn replace_imports_skip_comments(input: ImportReplacement<'_>) -> String {
    debug_assert!(
        !input.filename.trim().is_empty(),
        "filename should not be empty"
    );
    debug_assert!(
        !input.content.is_empty(),
        "replacement content should not be empty"
    );
    let load_directive = format!("import \"{}\"", input.filename);

    if !input.source.contains(&load_directive) {
        return input.source.to_string();
    }

    let replacement = format!("({})", input.content);
    let source_size_bytes = input.source.len();
    let mut result = String::with_capacity(source_size_bytes);

    for line in input.source.lines() {
        if line.trim_start().starts_with('#') {
            // Comment line — preserve as-is
            result.push_str(line);
        } else {
            result.push_str(&line.replace(&load_directive, &replacement));
        }
        result.push('\n');
    }

    // Remove trailing newline if original didn't have one
    if !input.source.ends_with('\n') && result.ends_with('\n') {
        result.pop();
    }

    result
}

#[cfg(test)]
mod tests;
