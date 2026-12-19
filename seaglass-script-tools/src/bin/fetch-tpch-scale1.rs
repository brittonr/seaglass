#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Fetch, convert, and verify the pinned TPC-H scale-1 benchmark fixture set.
//!
//! Upstream Parquet tables are zstd-compressed, which the Seaglass patched
//! Polars stack cannot decode (zstd C libraries break wasm32 cross-compiles).
//! The harness therefore keeps two cache layers:
//!
//! - `upstream/`: raw downloads from the pinned Hugging Face revision,
//!   verified against upstream BLAKE3 digests in the checked-in manifest.
//! - `tables/`: snappy-compressed Parquet derived from the upstream files via
//!   a pinned `uv`-managed Python Polars converter, verified against derived
//!   BLAKE3 digests in the same manifest.
//!
//! Queries and reference answers are plain text and need no conversion.
//!
//! Run:
//!   cargo run -p seaglass-script-tools --bin fetch-tpch-scale1
//!   cargo run -p seaglass-script-tools --bin fetch-tpch-scale1 -- --verify-only
//!   cargo run -p seaglass-script-tools --bin fetch-tpch-scale1 -- --write-manifest

use seaglass_content_identity::fingerprint_canonical_bytes;
use seaglass_content_identity::FingerprintDomain;
use seaglass_script_tools::paths;

const GENERAL_FAILURE_EXIT_CODE: u8 = 1;
const WRITE_MANIFEST_FLAG: &str = "--write-manifest";
const VERIFY_ONLY_FLAG: &str = "--verify-only";
const CACHE_FLAG: &str = "--cache";
const HELP_FLAG: &str = "--help";
const HELP_SHORT_FLAG: &str = "-h";
const USAGE: &str = "usage: fetch-tpch-scale1 [--verify-only] [--write-manifest] [--cache DIR]";

const SOURCE_REVISION: &str = "9c4692152388c198138a865af044a1b3e86e07db";
const SOURCE_BASE_URL: &str =
    "https://huggingface.co/datasets/kunishou/tpch_tables_scale_1/resolve";
const UPSTREAM_TABLE_PREFIX: &str = "tables_scale_1";
const MANIFEST_SCHEMA: &str = "seaglass.benchmark-fixture-manifest.v2";
const MANIFEST_SOURCE_LABEL: &str = "hf-datasets-kunishou-tpch-tables-scale-1";
const DEFAULT_MANIFEST_RELPATH: &str = "docs/fixtures/tpch-scale1/manifest.json";
const DEFAULT_CACHE_RELPATH: &str = "target/benchmark-data/tpch-sf1";

const ROLE_UPSTREAM_TABLE: &str = "upstream-table";
const ROLE_TABLE: &str = "table";
const ROLE_QUERY: &str = "query";
const ROLE_ANSWER: &str = "answer";
const UPSTREAM_DIR_NAME: &str = "upstream";
const TABLES_DIR_NAME: &str = "tables";
const QUERIES_DIR_NAME: &str = "queries";
const ANSWERS_DIR_NAME: &str = "answers";
const TABLE_NAMES: [&str; 8] = [
    "customer", "lineitem", "nation", "orders", "part", "partsupp", "region", "supplier",
];
const QUERY_FIRST_ID: usize = 1;
const QUERY_LAST_ID: usize = 22;

const CONVERTER_TOOL: &str = "uv";
const CONVERTER_PINNED_POLARS: &str = "polars==1.32.0";
const CONVERTER_QUIET_FLAG: &str = "--quiet";
const CONVERTER_PROGRAM: &str = "import sys, polars as pl; \
 pl.read_parquet(sys.argv[1]).write_parquet(sys.argv[2], compression='snappy')";

const DOWNLOAD_TOOL: &str = "curl";
const CURL_RETRY_COUNT: &str = "3";
const CURL_RETRY_DELAY_SECS: &str = "2";
const CURL_CONNECT_TIMEOUT_SECS: &str = "30";
const CURL_MAX_TIME_SECS: &str = "900";
const PARTIAL_SUFFIX: &str = "part";

#[derive(serde::Serialize, serde::Deserialize)]
struct Manifest {
    schema: String,
    source: String,
    revision: String,
    converter: String,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    converted_from: Option<String>,
}

/// One fixture artifact to materialize: a cache-relative path plus its role.
struct FixtureFile {
    role: &'static str,
    rel_path: String,
    upstream_rel_path: Option<String>,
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
    let cache_override = cache_override(&args)?;

    let repo_root = paths::current_repo_root()?;
    let manifest_path = repo_root.join(DEFAULT_MANIFEST_RELPATH);
    let cache_dir = match cache_override {
        Some(dir) => std::path::PathBuf::from(dir),
        None => repo_root.join(DEFAULT_CACHE_RELPATH),
    };

    let fixtures = build_file_list();
    println!(
        "tpch-scale1: revision {SOURCE_REVISION}, {} files",
        fixtures.len()
    );

    if write_manifest {
        write_manifest_file(&manifest_path, &cache_dir, &fixtures)?;
        println!("tpch-scale1: wrote manifest {}", manifest_path.display());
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
            "tpch-scale1: verified {} files against {}",
            manifest.files.len(),
            manifest_path.display()
        );
        return Ok(std::process::ExitCode::SUCCESS);
    }
    for failure in &failures {
        eprintln!("tpch-scale1 failure: {failure}");
    }
    Err(format!(
        "{} of {} fixture files failed verification, download, or conversion",
        failures.len(),
        manifest.files.len()
    )
    .into())
}

fn cache_override(args: &[String]) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let mut index = 0usize;
    while index + 1 < args.len() {
        if args[index] == CACHE_FLAG {
            return Ok(Some(args[index + 1].clone()));
        }
        index += 1;
    }
    Ok(None)
}

fn build_file_list() -> Vec<FixtureFile> {
    let mut files = Vec::new();
    for name in TABLE_NAMES {
        files.push(FixtureFile {
            role: ROLE_UPSTREAM_TABLE,
            rel_path: format!("{UPSTREAM_DIR_NAME}/{name}.parquet"),
            upstream_rel_path: None,
        });
        files.push(FixtureFile {
            role: ROLE_TABLE,
            rel_path: format!("{TABLES_DIR_NAME}/{name}.parquet"),
            upstream_rel_path: Some(format!("{UPSTREAM_DIR_NAME}/{name}.parquet")),
        });
    }
    for id in QUERY_FIRST_ID..=QUERY_LAST_ID {
        files.push(FixtureFile {
            role: ROLE_QUERY,
            rel_path: format!("{QUERIES_DIR_NAME}/{id}.sql"),
            upstream_rel_path: None,
        });
        files.push(FixtureFile {
            role: ROLE_ANSWER,
            rel_path: format!("{ANSWERS_DIR_NAME}/q{id}.out"),
            upstream_rel_path: None,
        });
    }
    files
}

fn upstream_url(entry: &ManifestEntry) -> String {
    format!(
        "{SOURCE_BASE_URL}/{SOURCE_REVISION}/{}",
        upstream_path_for(entry)
    )
}

fn upstream_path_for(entry: &ManifestEntry) -> String {
    if entry.role == ROLE_UPSTREAM_TABLE {
        if let Some(name) = entry.path.strip_prefix(&format!("{UPSTREAM_DIR_NAME}/")) {
            return format!("{UPSTREAM_TABLE_PREFIX}/{name}");
        }
    }
    if let Some(name) = entry.path.strip_prefix(&format!("{QUERIES_DIR_NAME}/")) {
        return format!("tpch-dbgen/{QUERIES_DIR_NAME}/{name}");
    }
    if let Some(name) = entry.path.strip_prefix(&format!("{ANSWERS_DIR_NAME}/")) {
        return format!("tpch-dbgen/{ANSWERS_DIR_NAME}/{name}");
    }
    entry.path.clone()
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
    fixtures: &[FixtureFile],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut entries = Vec::with_capacity(fixtures.len());
    for fixture in fixtures {
        let cache_path = cache_dir.join(&fixture.rel_path);
        let (size, fingerprint) =
            hash_file(&cache_path).map_err(|error| format!("{}: {error}", fixture.rel_path))?;
        entries.push(ManifestEntry {
            path: fixture.rel_path.clone(),
            role: fixture.role.to_string(),
            bytes: size,
            algorithm: fingerprint.algorithm.clone(),
            canonicalization: fingerprint.canonicalization.clone(),
            digest: fingerprint.digest.clone(),
            converted_from: fixture.upstream_rel_path.clone(),
        });
    }
    let manifest = Manifest {
        schema: MANIFEST_SCHEMA.to_string(),
        source: MANIFEST_SOURCE_LABEL.to_string(),
        revision: SOURCE_REVISION.to_string(),
        converter: CONVERTER_PINNED_POLARS.to_string(),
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
    if manifest.converter != CONVERTER_PINNED_POLARS {
        return Err(format!(
            "manifest converter {} does not match pinned converter {CONVERTER_PINNED_POLARS}",
            manifest.converter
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
    if entry.role == ROLE_TABLE {
        let Some(upstream_rel_path) = &entry.converted_from else {
            return Err("table entry missing converted_from provenance".to_string());
        };
        let upstream_path = cache_dir.join(upstream_rel_path);
        if !cache_path.exists() {
            if verify_only {
                return Err("missing derived table (verify-only)".to_string());
            }
            convert_with_pinned_polars(&upstream_path, &cache_path)?;
        }
        return verify_digest(&cache_path, entry);
    }
    if !cache_path.exists() {
        if verify_only {
            return Err("missing (verify-only)".to_string());
        }
        let url = upstream_url(entry);
        download(&url, &cache_path).map_err(|error| format!("download: {error}"))?;
    }
    verify_digest(&cache_path, entry)
}

fn convert_with_pinned_polars(
    upstream: &std::path::Path,
    derived: &std::path::Path,
) -> Result<(), String> {
    if let Some(parent) = derived.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("create {}: {error}", parent.display()))?;
    }
    let partial = derived.with_extension(PARTIAL_SUFFIX);
    let status = std::process::Command::new(CONVERTER_TOOL)
        .args([
            CONVERTER_QUIET_FLAG,
            // `--with` belongs to `uv run`; without the subcommand uv only prints usage.
            "run",
            "--with",
            CONVERTER_PINNED_POLARS,
            "python",
            "-c",
            CONVERTER_PROGRAM,
        ])
        .arg(upstream)
        .arg(&partial)
        .status()
        .map_err(|error| {
            format!(
                "run {CONVERTER_TOOL} (is uv installed? the pinned {CONVERTER_PINNED_POLARS} converter is required): {error}"
            )
        })?;
    if !status.success() {
        return Err(format!("converter failed for {}", upstream.display()));
    }
    std::fs::rename(&partial, derived)
        .map_err(|error| format!("rename converted file: {error}"))?;
    Ok(())
}
