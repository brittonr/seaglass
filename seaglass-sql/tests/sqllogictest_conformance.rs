#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::underscore_in_module_filename,
        tigerstyle::missing_const_fn,
        tigerstyle::ambiguous_params,
        tigerstyle::unbounded_collection_growth,
        tigerstyle::assertion_density,
        tigerstyle::ambient_env,
        tigerstyle::excessive_file_length,
        tigerstyle::raw_arithmetic_overflow,
        tigerstyle::allocation_in_loop,
        tigerstyle::unbounded_loop,
        tigerstyle::borrowed_argument_types,
        tigerstyle::fragile_exhaustive_enum_match,
        tigerstyle::function_length,
        tigerstyle::nested_conditionals,
        tigerstyle::catch_all_on_enum,
        tigerstyle::foreign_enum_catch_all,
        tigerstyle::non_trait_imports,
        reason = "integration-test rail mirrors the upstream sqllogictest record model: bounded fixture parsing uses small index arithmetic and per-record allocation, classification dispatches flatly over the foreign non-exhaustive Record enum, and helper functions stay together so the conformance semantics remain reviewable in one place"
    )
)]
//! sqllogictest conformance corpus rail.
//!
//! Runs the pinned DataFusion `.slt` subset through the public SQL engine via
//! a `sqllogictest`-crate adapter, classifies every curated record as pass,
//! intentional error, or deferred, and reconciles the outcomes against the
//! checked-in support matrix. Skips with an explicit fetch diagnostic when
//! fixtures are absent unless SEAGLASS_SQLLOGICTEST_REQUIRE=1.
//!
//! Run:
//!   cargo run -p seaglass-script-tools --bin fetch-sqllogictest-corpus
//!   CARGO_TARGET_DIR=$PWD/target RUSTC_WRAPPER= cargo test -p seaglass-sql \
//!     --test sqllogictest_conformance -- --nocapture

use seaglass_sql::engine::SqlEngine;

const ENV_FIXTURE_DIR: &str = "SEAGLASS_SQLLOGICTEST_FIXTURE_DIR";
const ENV_REQUIRE_FIXTURES: &str = "SEAGLASS_SQLLOGICTEST_REQUIRE";
const REQUIRE_VALUE: &str = "1";
const ENV_WRITE_MATRIX: &str = "SEAGLASS_SQLLOGICTEST_WRITE_MATRIX";
const DEFAULT_CACHE_RELPATH: &str = "target/benchmark-data/sqllogictest";
const LIFECYCLE_MARKER_DIR: &str = ".cairn";

const RECORDS_DIR_NAME: &str = "records";
const MANIFEST_RELPATH: &str = "docs/fixtures/sqllogictest/manifest.json";
const SUPPORT_MATRIX_RELPATH: &str = "seaglass-sql/tests/sqllogictest/SUPPORT_MATRIX.md";

/// Curated upstream files; must match fetch-sqllogictest-corpus exactly.
const CURATED_RECORD_FILES: [&str; 5] = [
    "nvl2.slt",
    "nullif.slt",
    "intersection.slt",
    "join_only.slt",
    "same_column_name_cross_join.slt",
];

include!("sqllogictest/adapter.rs");
include!("sqllogictest/classify.rs");

fn main_result() -> Result<(), Box<dyn std::error::Error>> {
    let Some(repo_root) = find_repo_root() else {
        return Err("could not locate repository root (no .cairn ancestor)".into());
    };
    let Some(fixture_dir) = resolve_fixture_dir(&repo_root) else {
        return skip_or_require(&format!(
            "fixture cache missing (expected {} or ${ENV_FIXTURE_DIR}); \
             run: cargo run -p seaglass-script-tools --bin fetch-sqllogictest-corpus",
            repo_root.join(DEFAULT_CACHE_RELPATH).display()
        ));
    };

    verify_manifest_digests(&repo_root, &fixture_dir)?;
    let manifest_entries = read_manifest_paths(&repo_root)?;

    let mut engine = seaglass_sql::engine::create_engine();
    let mut outcomes: Vec<RecordOutcome> = Vec::new();
    for file_name in CURATED_RECORD_FILES {
        if !manifest_entries
            .iter()
            .any(|path| path.ends_with(file_name))
        {
            return Err(format!(
                "curated file {file_name} is missing from {MANIFEST_RELPATH}; regenerate the manifest"
            )
            .into());
        }
        let slt_path = fixture_dir.join(RECORDS_DIR_NAME).join(file_name);
        let records = parse_slt_file(&slt_path)?;
        for record in records {
            classify_record(&mut engine, file_name, record, &mut outcomes)?;
        }
    }

    let matrix_path = repo_root.join(SUPPORT_MATRIX_RELPATH);
    let is_write_matrix_mode =
        std::env::var(ENV_WRITE_MATRIX).is_ok_and(|value| value == REQUIRE_VALUE);
    reconcile_or_write_matrix(&matrix_path, &outcomes, is_write_matrix_mode)?;

    report_outcomes(&outcomes)
}

#[test]
fn sqllogictest_curated_records_match_support_matrix() -> Result<(), Box<dyn std::error::Error>> {
    main_result()
}

fn skip_or_require(reason: &str) -> Result<(), Box<dyn std::error::Error>> {
    let is_required = std::env::var(ENV_REQUIRE_FIXTURES).is_ok_and(|value| value == REQUIRE_VALUE);
    if is_required {
        return Err(reason.into());
    }
    println!("sqllogictest SKIP: {reason}");
    Ok(())
}

fn find_repo_root() -> Option<std::path::PathBuf> {
    let mut candidate = std::env::current_dir().ok()?;
    loop {
        if candidate.join(LIFECYCLE_MARKER_DIR).exists() {
            return Some(candidate);
        }
        if !candidate.pop() {
            return None;
        }
    }
}

fn resolve_fixture_dir(repo_root: &std::path::Path) -> Option<std::path::PathBuf> {
    if let Ok(from_env) = std::env::var(ENV_FIXTURE_DIR) {
        let dir = std::path::PathBuf::from(from_env);
        if dir.is_dir() {
            return Some(dir);
        }
    }
    let default_dir = repo_root.join(DEFAULT_CACHE_RELPATH);
    default_dir.is_dir().then_some(default_dir)
}

fn verify_manifest_digests(
    repo_root: &std::path::Path,
    fixture_dir: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let manifest_text = std::fs::read_to_string(repo_root.join(MANIFEST_RELPATH))
        .map_err(|error| format!("read {MANIFEST_RELPATH}: {error}"))?;
    let manifest: ManifestFile = serde_json::from_str(&manifest_text)
        .map_err(|error| format!("parse {MANIFEST_RELPATH}: {error}"))?;
    for entry in &manifest.files {
        let cache_path = fixture_dir.join(&entry.path);
        let bytes = std::fs::read(&cache_path).map_err(|error| {
            format!(
                "fixture {} missing or unreadable: {error}",
                cache_path.display()
            )
        })?;
        let digest = seaglass_content_identity::fingerprint_canonical_bytes(
            seaglass_content_identity::FingerprintDomain::Artifact,
            &bytes,
        )
        .digest;
        if digest != entry.digest {
            return Err(format!(
                "fixture {} BLAKE3 digest mismatch (expected {}); rerun fetch-sqllogictest-corpus",
                cache_path.display(),
                entry.digest
            )
            .into());
        }
    }
    Ok(())
}

fn read_manifest_paths(
    repo_root: &std::path::Path,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let manifest_text = std::fs::read_to_string(repo_root.join(MANIFEST_RELPATH))
        .map_err(|error| format!("read {MANIFEST_RELPATH}: {error}"))?;
    let manifest: ManifestFile = serde_json::from_str(&manifest_text)
        .map_err(|error| format!("parse {MANIFEST_RELPATH}: {error}"))?;
    Ok(manifest.files.into_iter().map(|file| file.path).collect())
}

#[derive(serde::Deserialize)]
struct ManifestFile {
    #[allow(dead_code)]
    schema: String,
    #[allow(dead_code)]
    source: String,
    #[allow(dead_code)]
    revision: String,
    files: Vec<ManifestEntryFile>,
}

#[derive(serde::Deserialize)]
struct ManifestEntryFile {
    path: String,
    #[allow(dead_code)]
    role: String,
    #[allow(dead_code)]
    bytes: u64,
    #[allow(dead_code)]
    algorithm: String,
    #[allow(dead_code)]
    canonicalization: String,
    digest: String,
}
