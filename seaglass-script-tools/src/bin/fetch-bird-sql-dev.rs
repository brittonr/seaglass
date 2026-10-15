#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Fetch, convert, and verify the pinned BIRD-SQL dev `california_schools`
//! fixture subset.
//!
//! Upstream ships one large zip (`dev.zip`, cc-by-sa-4.0) containing the
//! question/SQL pairs and a nested zip with eleven SQLite databases. The
//! harness keeps these cache layers:
//!
//! - `upstream/`: the pinned download, two extracted members, and one
//!   extracted SQLite database, all verified against upstream BLAKE3 digests
//!   in the checked-in manifest.
//! - `tables/`: snappy Parquet converted from the SQLite database via a
//!   pinned `uv`-managed Python Polars converter.
//! - `answers/`: gold-query results sealed from SQLite itself at fetch time,
//!   so corpus, query set, and oracle share one verified manifest.
//!
//! Run:
//!   cargo run -p seaglass-script-tools --bin fetch-bird-sql-dev
//!   cargo run -p seaglass-script-tools --bin fetch-bird-sql-dev -- --verify-only
//!   cargo run -p seaglass-script-tools --bin fetch-bird-sql-dev -- --write-manifest

use seaglass_content_identity::fingerprint_canonical_bytes;
use seaglass_content_identity::FingerprintDomain;
use seaglass_script_tools::paths;

const GENERAL_FAILURE_EXIT_CODE: u8 = 1;
const WRITE_MANIFEST_FLAG: &str = "--write-manifest";
const VERIFY_ONLY_FLAG: &str = "--verify-only";
const CACHE_FLAG: &str = "--cache";
const HELP_FLAG: &str = "--help";
const HELP_SHORT_FLAG: &str = "-h";
const USAGE: &str = "usage: fetch-bird-sql-dev [--verify-only] [--write-manifest] [--cache DIR]";

const SOURCE_URL: &str = "https://bird-bench.oss-cn-beijing.aliyuncs.com/dev.zip";
/// Stable content label for the pinned 2024-06-27 BIRD-SQL dev snapshot.
const SOURCE_LABEL: &str = "bird-bench-oss-dev-20240627";
const MANIFEST_SCHEMA: &str = "seaglass.benchmark-fixture-manifest.v2";
const MANIFEST_SOURCE_LABEL: &str = "bird-sql-dev-california-schools";
const DEFAULT_MANIFEST_RELPATH: &str = "docs/fixtures/bird-sql-dev/manifest.json";
const DEFAULT_CACHE_RELPATH: &str = "target/benchmark-data/bird-sql-dev";

const ROLE_UPSTREAM_ZIP: &str = "upstream-zip";
const ROLE_UPSTREAM_PAIRS: &str = "upstream-pairs";
const ROLE_UPSTREAM_DB: &str = "upstream-db";
const ROLE_TABLE: &str = "table";
const ROLE_ANSWER: &str = "sealed-answer";
const UPSTREAM_DIR_NAME: &str = "upstream";
const TABLES_DIR_NAME: &str = "tables";
const ANSWERS_DIR_NAME: &str = "answers";

const OUTER_ZIP_NAME: &str = "dev.zip";
const PAIRS_MEMBER_PATH: &str = "dev_20240627/dev.json";
const INNER_ZIP_MEMBER_PATH: &str = "dev_20240627/dev_databases.zip";
const INNER_ZIP_NAME: &str = "dev_databases.zip";
const DB_MEMBER_PATH: &str = "dev_databases/california_schools/california_schools.sqlite";
const DB_NAME: &str = "california_schools.sqlite";
const PAIRS_EXTRACTED_NAME: &str = "pairs.json";

/// california_schools gold query ids for the bounded parity rail: simple
/// filters, joins, order/limit, distinct counts, group-by aggregates.
/// q30 is deferred (see tests/bird/SUPPORT_MATRIX.md) and stays unsealed.
const GOLD_QUERY_IDS: [u32; 13] = [1, 2, 3, 4, 5, 9, 14, 15, 16, 22, 29, 38, 40];
/// Tables converted from the database; every other table stays unmaterialized.
const CONVERTED_TABLES: [&str; 3] = ["frpm", "satscores", "schools"];

const CONVERTER_TOOL: &str = "uv";
const CONVERTER_PINNED_POLARS: &str = "polars==1.32.0";
const CONVERTER_QUIET_FLAG: &str = "--quiet";

const DOWNLOAD_TOOL: &str = "curl";
const CURL_RETRY_COUNT: &str = "3";
const CURL_RETRY_DELAY_SECS: &str = "2";
const CURL_CONNECT_TIMEOUT_SECS: &str = "30";
/// The upstream archive is roughly 330 MiB; allow a slow link to finish.
const CURL_MAX_TIME_SECS: &str = "1800";
const PARTIAL_SUFFIX: &str = "part";

/// Python program that converts the three admitted tables to snappy Parquet.
const TABLE_CONVERT_PROGRAM: &str = r#"
import sqlite3, sys, polars as pl
db = sqlite3.connect(sys.argv[1])
for name in sys.argv[2].split(","):
    rows = db.execute(f'SELECT * FROM "{name}"').fetchall()
    columns = [d[0] for d in db.execute(f'SELECT * FROM "{name}" LIMIT 0').description]
    frame = pl.from_dicts([dict(zip(columns, row)) for row in rows], infer_schema_length=1000)
    frame.write_parquet(f"{sys.argv[3]}/{name}.parquet", compression="snappy")
"#;

/// Python program that seals gold-query results from SQLite into JSON files.
const SEAL_ANSWERS_PROGRAM: &str = r#"
import json, sqlite3, sys
pairs_path, db_path, answers_dir = sys.argv[1], sys.argv[2], sys.argv[3]
ids = [int(v) for v in sys.argv[4].split(",")]
pairs = {r["question_id"]: r for r in json.load(open(pairs_path))}
db = sqlite3.connect(db_path)

def cell_to_json(value):
    if value is None:
        return None
    if isinstance(value, float):
        return repr(value)
    return value

for qid in ids:
    sql = pairs[qid]["SQL"]
    cur = db.execute(sql)
    columns = [d[0] for d in cur.description]
    rows = [[cell_to_json(v) for v in row] for row in cur.fetchall()]
    payload = {"question_id": qid, "sql": sql, "columns": columns, "rows": rows}
    with open(f"{answers_dir}/q{qid}.json", "w") as fh:
        json.dump(payload, fh)
"#;

#[derive(serde::Serialize, serde::Deserialize)]
struct Manifest {
    schema: String,
    source: String,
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
    derived_from: Option<String>,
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
        "bird-sql-dev: source {SOURCE_LABEL}, {} files",
        fixtures.len()
    );

    if write_manifest {
        write_manifest_file(&manifest_path, &cache_dir, &fixtures)?;
        println!("bird-sql-dev: wrote manifest {}", manifest_path.display());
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
            "bird-sql-dev: verified {} files against {}",
            manifest.files.len(),
            manifest_path.display()
        );
        return Ok(std::process::ExitCode::SUCCESS);
    }
    for failure in &failures {
        eprintln!("bird-sql-dev failure: {failure}");
    }
    Err(format!(
        "{} of {} fixture files failed verification, download, extraction, or sealing",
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
    let mut files = vec![
        FixtureFile {
            role: ROLE_UPSTREAM_ZIP,
            rel_path: format!("{UPSTREAM_DIR_NAME}/{OUTER_ZIP_NAME}"),
            derived_from: None,
        },
        FixtureFile {
            role: ROLE_UPSTREAM_PAIRS,
            rel_path: format!("{UPSTREAM_DIR_NAME}/{PAIRS_EXTRACTED_NAME}"),
            derived_from: Some(format!("{UPSTREAM_DIR_NAME}/{OUTER_ZIP_NAME}")),
        },
        FixtureFile {
            role: ROLE_UPSTREAM_DB,
            rel_path: format!("{UPSTREAM_DIR_NAME}/{DB_NAME}"),
            derived_from: Some(format!("{UPSTREAM_DIR_NAME}/{OUTER_ZIP_NAME}")),
        },
    ];
    for name in CONVERTED_TABLES {
        files.push(FixtureFile {
            role: ROLE_TABLE,
            rel_path: format!("{TABLES_DIR_NAME}/{name}.parquet"),
            derived_from: Some(format!("{UPSTREAM_DIR_NAME}/{DB_NAME}")),
        });
    }
    for id in GOLD_QUERY_IDS {
        files.push(FixtureFile {
            role: ROLE_ANSWER,
            rel_path: format!("{ANSWERS_DIR_NAME}/q{id}.json"),
            derived_from: Some(format!(
                "{UPSTREAM_DIR_NAME}/{PAIRS_EXTRACTED_NAME}+{UPSTREAM_DIR_NAME}/{DB_NAME}"
            )),
        });
    }
    files
}

fn extract_zip_member(
    tool: &str,
    archive: &std::path::Path,
    member: &str,
    dest: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = dest.with_extension(PARTIAL_SUFFIX);
    let output = std::process::Command::new(tool)
        .arg("-p")
        .arg(archive)
        .arg(member)
        .stdout(std::process::Stdio::from(std::fs::File::create(&partial)?))
        .stderr(std::process::Stdio::piped())
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "extract {member} from {}: {}",
            archive.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    std::fs::rename(&partial, dest)?;
    Ok(())
}

/// Extracts an inner-zip member by staging the inner archive first.
fn extract_nested_member(
    outer_zip: &std::path::Path,
    outer_member: &str,
    inner_archive_dest: &std::path::Path,
    inner_member: &str,
    final_dest: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    if !inner_archive_dest.exists() {
        extract_zip_member("unzip", outer_zip, outer_member, inner_archive_dest)?;
    }
    extract_zip_member("unzip", inner_archive_dest, inner_member, final_dest)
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
        if !cache_path.exists() {
            create_fixture(cache_dir, fixture.role, &cache_path)
                .map_err(|error| format!("{}: {error}", fixture.rel_path))?;
        }
        let (size, fingerprint) =
            hash_file(&cache_path).map_err(|error| format!("{}: {error}", fixture.rel_path))?;
        entries.push(ManifestEntry {
            path: fixture.rel_path.clone(),
            role: fixture.role.to_string(),
            bytes: size,
            algorithm: fingerprint.algorithm.clone(),
            canonicalization: fingerprint.canonicalization.clone(),
            digest: fingerprint.digest.clone(),
            converted_from: fixture.derived_from.clone(),
        });
    }
    let manifest = Manifest {
        schema: MANIFEST_SCHEMA.to_string(),
        source: MANIFEST_SOURCE_LABEL.to_string(),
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
    if manifest.source != MANIFEST_SOURCE_LABEL {
        return Err(format!(
            "manifest source {} does not match pinned source {MANIFEST_SOURCE_LABEL}; regenerate the manifest deliberately",
            manifest.source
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

fn run_python(program: &str, args: &[String]) -> Result<(), String> {
    let status = std::process::Command::new(CONVERTER_TOOL)
        .args([
            "run",
            CONVERTER_QUIET_FLAG,
            "--with",
            CONVERTER_PINNED_POLARS,
            "python",
            "-c",
            program,
        ])
        .args(args)
        .status()
        .map_err(|error| {
            format!(
                "run {CONVERTER_TOOL} (is uv installed? the pinned {CONVERTER_PINNED_POLARS} environment is required): {error}"
            )
        })?;
    if !status.success() {
        return Err("python step failed under the pinned converter".to_string());
    }
    Ok(())
}

fn convert_tables(cache_dir: &std::path::Path, db_path: &std::path::Path) -> Result<(), String> {
    let tables_dir = cache_dir.join(TABLES_DIR_NAME);
    std::fs::create_dir_all(&tables_dir).map_err(|error| format!("create tables dir: {error}"))?;
    let names = CONVERTED_TABLES.join(",");
    run_python(
        TABLE_CONVERT_PROGRAM,
        &[
            db_path.display().to_string(),
            names,
            tables_dir.display().to_string(),
        ],
    )
}

fn seal_answers(
    cache_dir: &std::path::Path,
    pairs: &std::path::Path,
    db: &std::path::Path,
) -> Result<(), String> {
    let answers_dir = cache_dir.join(ANSWERS_DIR_NAME);
    std::fs::create_dir_all(&answers_dir)
        .map_err(|error| format!("create answers dir: {error}"))?;
    let ids = GOLD_QUERY_IDS
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    run_python(
        SEAL_ANSWERS_PROGRAM,
        &[
            pairs.display().to_string(),
            db.display().to_string(),
            answers_dir.display().to_string(),
            ids,
        ],
    )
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
        create_fixture(cache_dir, &entry.role, &cache_path)?;
    }
    verify_digest(&cache_path, entry)
}

/// Creates one missing fixture artifact for its role.
fn create_fixture(
    cache_dir: &std::path::Path,
    role: &str,
    cache_path: &std::path::Path,
) -> Result<(), String> {
    match role {
        ROLE_UPSTREAM_ZIP => {
            download(SOURCE_URL, cache_path).map_err(|error| format!("download: {error}"))
        }
        ROLE_UPSTREAM_PAIRS => {
            let outer_zip = cache_dir.join(UPSTREAM_DIR_NAME).join(OUTER_ZIP_NAME);
            extract_zip_member("unzip", &outer_zip, PAIRS_MEMBER_PATH, cache_path)
                .map_err(|error| format!("extract: {error}"))
        }
        ROLE_UPSTREAM_DB => {
            let outer_zip = cache_dir.join(UPSTREAM_DIR_NAME).join(OUTER_ZIP_NAME);
            let inner_zip = cache_dir.join(UPSTREAM_DIR_NAME).join(INNER_ZIP_NAME);
            extract_nested_member(
                &outer_zip,
                INNER_ZIP_MEMBER_PATH,
                &inner_zip,
                DB_MEMBER_PATH,
                cache_path,
            )
            .map_err(|error| format!("extract: {error}"))
        }
        ROLE_TABLE => {
            let db_path = cache_dir.join(UPSTREAM_DIR_NAME).join(DB_NAME);
            convert_tables(cache_dir, &db_path)
        }
        ROLE_ANSWER => {
            let pairs = cache_dir.join(UPSTREAM_DIR_NAME).join(PAIRS_EXTRACTED_NAME);
            let db_path = cache_dir.join(UPSTREAM_DIR_NAME).join(DB_NAME);
            seal_answers(cache_dir, &pairs, &db_path)
        }
        other => Err(format!("unknown manifest role {other}")),
    }
}
