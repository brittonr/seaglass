//! Automatic resolution of bundled Nickel stdlib files.
//!
//! On native: materializes embedded stdlib to a temp directory (once per
//! process) and returns the path for Nickel's import resolver.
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
mod native {
    use super::*;
    static STDLIB_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    static STDLIB_INIT: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn io_error(operation: &str, path: &std::path::Path, error: std::io::Error) -> std::io::Error {
        std::io::Error::new(
            error.kind(),
            format!("{operation} '{}': {error}", path.display()),
        )
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambient_env,
            reason = "native stdlib materialization shell owns host temporary-directory discovery"
        )
    )]
    fn default_stdlib_dir() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "seaglass-config-nickel-stdlib-{}",
            std::process::id()
        ))
    }

    /// Materialize every embedded stdlib file under `dir`.
    ///
    /// The caller should only publish/cache `dir` after this function returns
    /// success; failures include the operation and path that failed.
    pub fn materialize_stdlib_at(dir: &std::path::Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)
            .map_err(|error| io_error("create stdlib directory", dir, error))?;

        let bundled_files = embedded_stdlib();
        for (filename, content) in &bundled_files {
            let path = dir.join(filename);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| io_error("create stdlib parent directory", parent, error))?;
            }
            std::fs::write(&path, content)
                .map_err(|error| io_error("write stdlib file", &path, error))?;
        }

        Ok(())
    }

    /// Returns a directory containing the stdlib `.ncl` files.
    ///
    /// Lazily initialized — first successful call writes files, subsequent
    /// calls return the cached path. Failed materialization is not cached.
    /// Thread-safe via `OnceLock`.
    pub fn try_stdlib_dir() -> std::io::Result<std::path::PathBuf> {
        if let Some(dir) = STDLIB_DIR.get() {
            return Ok(dir.clone());
        }
        let _init_guard = STDLIB_INIT.lock().map_err(|error| {
            std::io::Error::other(format!("lock stdlib materialization: {error}"))
        })?;
        if let Some(dir) = STDLIB_DIR.get() {
            return Ok(dir.clone());
        }
        let dir = default_stdlib_dir();
        materialize_stdlib_at(&dir)?;

        match STDLIB_DIR.set(dir.clone()) {
            Ok(()) => Ok(dir),
            Err(existing) => Ok(existing),
        }
    }

    /// Compatibility wrapper for callers that import `stdlib_dir` directly.
    pub fn stdlib_dir() -> std::io::Result<std::path::PathBuf> {
        try_stdlib_dir()
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::{materialize_stdlib_at, stdlib_dir, try_stdlib_dir};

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
