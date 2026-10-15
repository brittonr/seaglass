#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Fetch and verify the pinned DataFusion sqllogictest conformance subset.
//!
//! The rail curates a bounded subset of Apache DataFusion `.slt` files so the
//! Seaglass SQL engine can be probed with third-party records without pulling
//! in the whole upstream tree. Every file is pinned behind a checked-in
//! BLAKE3 manifest; tampered or truncated artifacts fail closed with the
//! offending path named.
//!
//! Run:
//!   cargo run -p seaglass-script-tools --bin fetch-sqllogictest-corpus
//!   cargo run -p seaglass-script-tools --bin fetch-sqllogictest-corpus -- --verify-only
//!   cargo run -p seaglass-script-tools --bin fetch-sqllogictest-corpus -- --write-manifest

use seaglass_content_identity::fingerprint_canonical_bytes;
use seaglass_content_identity::FingerprintDomain;
use seaglass_script_tools::paths;

const GENERAL_FAILURE_EXIT_CODE: u8 = 1;
const WRITE_MANIFEST_FLAG: &str = "--write-manifest";
const VERIFY_ONLY_FLAG: &str = "--verify-only";
const HELP_FLAG: &str = "--help";
const HELP_SHORT_FLAG: &str = "-h";
const USAGE: &str = "usage: fetch-sqllogictest-corpus [--verify-only] [--write-manifest]";

const SOURCE_REVISION: &str = "c6999963455dae90f11130031ce8ee7d6add2c32";
const SOURCE_BASE_URL: &str = "https://raw.githubusercontent.com/apache/datafusion";
const SOURCE_LABEL: &str = "github-apache-datafusion-sqllogictest-test-files";
const UPSTREAM_DIR_RELPATH: &str = "datafusion/sqllogictest/test_files";
const MANIFEST_SCHEMA: &str = "seaglass.benchmark-fixture-manifest.v2";
const DEFAULT_MANIFEST_RELPATH: &str = "docs/fixtures/sqllogictest/manifest.json";
const DEFAULT_CACHE_RELPATH: &str = "target/benchmark-data/sqllogictest";

const ROLE_RECORDS: &str = "sqllogictest-records";

/// Curated upstream `.slt` files. Keep this list bounded: every file here is
/// classified record-by-record by the conformance rail, so growth must be a
/// deliberate curation decision.
const CURATED_RECORD_FILES: [&str; 5] = [
    "nvl2.slt",
    "nullif.slt",
    "intersection.slt",
    "join_only.slt",
    "same_column_name_cross_join.slt",
];

const RECORDS_DIR_NAME: &str = "records";

const DOWNLOAD_TOOL: &str = "curl";
const CURL_RETRY_COUNT: &str = "3";
const CURL_RETRY_DELAY_SECS: &str = "2";
const CURL_CONNECT_TIMEOUT_SECS: &str = "30";
const CURL_MAX_TIME_SECS: &str = "120";
const PARTIAL_SUFFIX: &str = "part";

#[derive(serde::Serialize, serde::Deserialize)]
struct Manifest {
    schema: String,
    source: String,
    revision: String,
    files: Vec<ManifestEntry>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct ManifestEntry {
    path: String,
    role: String,
    bytes: u64,
    algorithm: String,
    canonicalization: String,
    digest: String,
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(exit_code) => exit_code,
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::from(GENERAL_FAILURE_EXIT_CODE)
        }
    }
}

fn run() -> Result<std::process::ExitCode, Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args
        .iter()
        .any(|arg| arg == HELP_FLAG || arg == HELP_SHORT_FLAG)
    {
        println!("{USAGE}");
        return Ok(std::process::ExitCode::SUCCESS);
    }
    let write_manifest = args.iter().any(|arg| arg == WRITE_MANIFEST_FLAG);
    let verify_only = args.iter().any(|arg| arg == VERIFY_ONLY_FLAG);

    let repo_root = paths::current_repo_root()?;
    let manifest_path = repo_root.join(DEFAULT_MANIFEST_RELPATH);
    let cache_dir = repo_root.join(DEFAULT_CACHE_RELPATH);

    println!(
        "sqllogictest: revision {SOURCE_REVISION}, {} curated files",
        CURATED_RECORD_FILES.len()
    );

    if !manifest_path.exists() {
        if verify_only {
            return Err(format!(
                "manifest {} missing; cannot verify without it",
                manifest_path.display()
            )
            .into());
        }
        println!(
            "sqllogictest: manifest missing; bootstrapping downloads and writing {DEFAULT_MANIFEST_RELPATH}"
        );
        for (rel_path, _) in build_file_list() {
            let cache_path = cache_dir.join(&rel_path);
            let url = upstream_url(&rel_path);
            download(&url, &cache_path)
                .map_err(|error| format!("{rel_path}: download: {error}"))?;
        }
        write_manifest_file(&manifest_path, &cache_dir)?;
        println!("sqllogictest: wrote manifest {}", manifest_path.display());
        return Ok(std::process::ExitCode::SUCCESS);
    }

    if write_manifest {
        write_manifest_file(&manifest_path, &cache_dir)?;
        println!("sqllogictest: wrote manifest {}", manifest_path.display());
        return Ok(std::process::ExitCode::SUCCESS);
    }

    let manifest_bytes = std::fs::read(&manifest_path).map_err(|error| {
        format!(
            "read manifest {}: {error}; the pinned manifest must exist before fetching",
            manifest_path.display()
        )
    })?;
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|error| format!("parse manifest {}: {error}", manifest_path.display()))?;
    verify_manifest_header(&manifest)?;

    let mut failures = Vec::new();
    for entry in &manifest.files {
        if let Err(reason) = materialize_entry(&cache_dir, entry, verify_only) {
            failures.push(format!("{}: {reason}", entry.path));
        }
    }

    if failures.is_empty() {
        println!(
            "sqllogictest: verified {} files against {}",
            manifest.files.len(),
            manifest_path.display()
        );
        return Ok(std::process::ExitCode::SUCCESS);
    }
    for failure in &failures {
        eprintln!("sqllogictest failure: {failure}");
    }
    Err(format!(
        "{} of {} fixture files failed verification or download",
        failures.len(),
        manifest.files.len()
    )
    .into())
}

fn build_file_list() -> Vec<(String, &'static str)> {
    CURATED_RECORD_FILES
        .iter()
        .map(|name| (format!("{RECORDS_DIR_NAME}/{name}"), ROLE_RECORDS))
        .collect()
}

fn upstream_url(rel_path: &str) -> String {
    let file_name = rel_path
        .strip_prefix(&format!("{RECORDS_DIR_NAME}/"))
        .unwrap_or(rel_path);
    format!("{SOURCE_BASE_URL}/{SOURCE_REVISION}/{UPSTREAM_DIR_RELPATH}/{file_name}")
}

fn download(url: &str, dest: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = dest.with_extension(PARTIAL_SUFFIX);
    let status = std::process::Command::new(DOWNLOAD_TOOL)
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--retry",
            CURL_RETRY_COUNT,
            "--retry-delay",
            CURL_RETRY_DELAY_SECS,
            "--connect-timeout",
            CURL_CONNECT_TIMEOUT_SECS,
            "--max-time",
            CURL_MAX_TIME_SECS,
            "-o",
        ])
        .arg(&partial)
        .arg(url)
        .status()?;
    if !status.success() {
        return Err(format!("download command failed for {url}").into());
    }
    std::fs::rename(&partial, dest)?;
    Ok(())
}

fn hash_file(
    path: &std::path::Path,
) -> Result<(u64, seaglass_content_identity::DomainSeparatedFingerprint), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let size = bytes
        .len()
        .try_into()
        .map_err(|error| format!("size {}: {error}", path.display()))?;
    let fingerprint = fingerprint_canonical_bytes(FingerprintDomain::Artifact, &bytes);
    Ok((size, fingerprint))
}

fn write_manifest_file(
    manifest_path: &std::path::Path,
    cache_dir: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut entries = Vec::with_capacity(CURATED_RECORD_FILES.len());
    for (rel_path, role) in build_file_list() {
        let cache_path = cache_dir.join(&rel_path);
        let (size, fingerprint) =
            hash_file(&cache_path).map_err(|error| format!("{rel_path}: {error}"))?;
        entries.push(ManifestEntry {
            path: rel_path,
            role: role.to_string(),
            bytes: size,
            algorithm: fingerprint.algorithm.clone(),
            canonicalization: fingerprint.canonicalization.clone(),
            digest: fingerprint.digest.clone(),
        });
    }
    let manifest = Manifest {
        schema: MANIFEST_SCHEMA.to_string(),
        source: SOURCE_LABEL.to_string(),
        revision: SOURCE_REVISION.to_string(),
        files: entries,
    };
    if let Some(parent) = manifest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_vec_pretty(&manifest)?;
    std::fs::write(manifest_path, json)?;
    Ok(())
}

fn verify_manifest_header(manifest: &Manifest) -> Result<(), Box<dyn std::error::Error>> {
    if manifest.revision != SOURCE_REVISION {
        return Err(format!(
            "manifest revision {} does not match pinned revision {SOURCE_REVISION}; regenerate the manifest deliberately",
            manifest.revision
        )
        .into());
    }
    Ok(())
}

fn verify_digest(cache_path: &std::path::Path, entry: &ManifestEntry) -> Result<(), String> {
    let (size, fingerprint) = hash_file(cache_path)?;
    if size != entry.bytes {
        return Err(format!("byte size {} != expected {}", size, entry.bytes));
    }
    if fingerprint.digest != entry.digest {
        return Err("BLAKE3 digest mismatch".to_string());
    }
    Ok(())
}

fn materialize_entry(
    cache_dir: &std::path::Path,
    entry: &ManifestEntry,
    verify_only: bool,
) -> Result<(), String> {
    let cache_path = cache_dir.join(&entry.path);
    if !cache_path.exists() {
        if verify_only {
            return Err("missing (verify-only)".to_string());
        }
        let url = upstream_url(&entry.path);
        download(&url, &cache_path).map_err(|error| format!("download: {error}"))?;
    } else if let Err(tamper_reason) = verify_digest(&cache_path, entry) {
        if verify_only {
            return Err(tamper_reason);
        }
        // A present-but-invalid artifact is re-fetched once from upstream so
        // a corrupted cache self-heals instead of failing forever.
        eprintln!(
            "sqllogictest: {} failed verification ({tamper_reason}); re-downloading",
            entry.path
        );
        std::fs::remove_file(&cache_path)
            .map_err(|error| format!("remove stale {}: {error}", cache_path.display()))?;
        let url = upstream_url(&entry.path);
        download(&url, &cache_path).map_err(|error| format!("download: {error}"))?;
    }
    verify_digest(&cache_path, entry)
}
