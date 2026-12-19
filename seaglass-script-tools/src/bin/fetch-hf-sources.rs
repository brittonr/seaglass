#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Fetch, verify, and optionally slice the curated Hugging Face source set.
//!
//! This harness materializes the real-world datasets that feed Seaglass
//! examples, SQL correctness work, and scale stress. Every download is
//! verified against a checked-in BLAKE3 manifest. Examples and fixture slices
//! stay in the repository; the larger scale files land in the local cache.
//!
//! Verified 2026-09-03. Sources and licenses:
//!
//! - `gretelai/synthetic_pii_finance_multilingual` (Apache-2.0)
//! - `gretelai/symptom_to_diagnosis` (Apache-2.0)
//! - `rasinmuhammed/ecommerce-analytics-sql-evaluation` (MIT)
//! - `mindweave/bank-transactions-us` (CC BY-NC 4.0)
//! - `t4tiana/store-sales-time-series-forecasting` (Kaggle)
//! - `electricsheepafrica/Nigerian-Financial-Transactions-and-Fraud-Detection-Dataset`
//!   (upstream license; XL)
//! - `kevykibbz/ecommerce-behavior-data-from-multi-category-store_oct-nov_2019`
//!   (XL)
//!
//! XL entries are skipped unless `--include-xl` is passed, so a default run
//! never pulls the ~15 GB behavior file.
//!
//! Run:
//!   cargo run -p seaglass-script-tools --bin fetch-hf-sources
//!   cargo run -p seaglass-script-tools --bin fetch-hf-sources -- --verify-only
//!   cargo run -p seaglass-script-tools --bin fetch-hf-sources -- --write-manifest
//!   cargo run -p seaglass-script-tools --bin fetch-hf-sources -- --include-xl

use seaglass_content_identity::fingerprint_canonical_bytes;
use seaglass_content_identity::FingerprintDomain;
use seaglass_script_tools::paths;

const GENERAL_FAILURE_EXIT_CODE: u8 = 1;
const WRITE_MANIFEST_FLAG: &str = "--write-manifest";
const VERIFY_ONLY_FLAG: &str = "--verify-only";
const CACHE_FLAG: &str = "--cache";
const INCLUDE_XL_FLAG: &str = "--include-xl";
const HELP_FLAG: &str = "--help";
const HELP_SHORT_FLAG: &str = "-h";
const USAGE: &str =
    "usage: fetch-hf-sources [--verify-only] [--write-manifest] [--include-xl] [--cache DIR]";

const SOURCE_LABEL: &str = "hf-sources-curated-20260903";
const MANIFEST_SCHEMA: &str = "seaglass.benchmark-fixture-manifest.v2";
const DEFAULT_MANIFEST_RELPATH: &str = "docs/fixtures/hf-sources/manifest.json";
const DEFAULT_CACHE_RELPATH: &str = "target/benchmark-data/hf-sources";
const CONVERTER_PINNED_POLARS: &str = "polars==1.32.0";

const DOWNLOAD_TOOL: &str = "curl";
const CURL_RETRY_COUNT: &str = "3";
const CURL_RETRY_DELAY_SECS: &str = "2";
const CURL_CONNECT_TIMEOUT_SECS: &str = "30";
/// The Nigerian fraud V2 file is ~1.9 GB; allow a slow link to finish.
const CURL_MAX_TIME_SECS: &str = "3600";
const PARTIAL_SUFFIX: &str = "part";

/// A curated source file. `xl` entries are skipped unless explicitly enabled.
struct SourceMeta {
    role: &'static str,
    rel_path: &'static str,
    /// Hub-relative segment appended to the datasets base, e.g.
    /// `gretelai/synthetic_pii_finance_multilingual/resolve/main/data/…`.
    url_segment: &'static str,
    xl: bool,
}

const HUB_DATASETS: &str = "https://huggingface.co/datasets";

const SOURCES: &[SourceMeta] = &[
    SourceMeta {
        role: "pii-finance-parquet",
        rel_path: "pii-finance/English_train-00000-of-00001.parquet",
        url_segment: "gretelai/synthetic_pii_finance_multilingual/resolve/main/data/English_train-00000-of-00001.parquet",
        xl: false,
    },
    SourceMeta {
        role: "pii-finance-parquet",
        rel_path: "pii-finance/English_test-00000-of-00001.parquet",
        url_segment: "gretelai/synthetic_pii_finance_multilingual/resolve/main/data/English_test-00000-of-00001.parquet",
        xl: false,
    },
    SourceMeta {
        role: "sql-eval-table",
        rel_path: "sql-eval/customers.csv",
        url_segment: "rasinmuhammed/ecommerce-analytics-sql-evaluation/resolve/main/tables/customers.csv",
        xl: false,
    },
    SourceMeta {
        role: "sql-eval-table",
        rel_path: "sql-eval/orders.csv",
        url_segment: "rasinmuhammed/ecommerce-analytics-sql-evaluation/resolve/main/tables/orders.csv",
        xl: false,
    },
    SourceMeta {
        role: "sql-eval-questions",
        rel_path: "sql-eval/questions.jsonl",
        url_segment: "rasinmuhammed/ecommerce-analytics-sql-evaluation/resolve/main/questions.jsonl",
        xl: false,
    },
    SourceMeta {
        role: "sql-eval-manifest",
        rel_path: "sql-eval/upstream-manifest.json",
        url_segment: "rasinmuhammed/ecommerce-analytics-sql-evaluation/resolve/main/manifest.json",
        xl: false,
    },
    SourceMeta {
        role: "sql-eval-schema",
        rel_path: "sql-eval/schema.misata.yaml",
        url_segment: "rasinmuhammed/ecommerce-analytics-sql-evaluation/resolve/main/schema.misata.yaml",
        xl: false,
    },
    SourceMeta {
        role: "bank-us-table",
        rel_path: "bank-us/companies.csv",
        url_segment: "mindweave/bank-transactions-us/resolve/main/data/companies.csv",
        xl: false,
    },
    SourceMeta {
        role: "bank-us-table",
        rel_path: "bank-us/bank_accounts.csv",
        url_segment: "mindweave/bank-transactions-us/resolve/main/data/bank_accounts.csv",
        xl: false,
    },
    SourceMeta {
        role: "bank-us-table",
        rel_path: "bank-us/bank_statements.csv",
        url_segment: "mindweave/bank-transactions-us/resolve/main/data/bank_statements.csv",
        xl: false,
    },
    SourceMeta {
        role: "bank-us-table",
        rel_path: "bank-us/bank_transactions.csv",
        url_segment: "mindweave/bank-transactions-us/resolve/main/data/bank_transactions.csv",
        xl: false,
    },
    SourceMeta {
        role: "bank-us-table",
        rel_path: "bank-us/bank_reconciliations.csv",
        url_segment: "mindweave/bank-transactions-us/resolve/main/data/bank_reconciliations.csv",
        xl: false,
    },
    SourceMeta {
        role: "symptom-jsonl",
        rel_path: "symptom-diagnosis/train.jsonl",
        url_segment: "gretelai/symptom_to_diagnosis/resolve/main/train.jsonl",
        xl: false,
    },
    SourceMeta {
        role: "symptom-jsonl",
        rel_path: "symptom-diagnosis/test.jsonl",
        url_segment: "gretelai/symptom_to_diagnosis/resolve/main/test.jsonl",
        xl: false,
    },
    SourceMeta {
        role: "store-sales-table",
        rel_path: "store-sales/train.csv",
        url_segment: "t4tiana/store-sales-time-series-forecasting/resolve/main/train.csv",
        xl: false,
    },
    SourceMeta {
        role: "store-sales-table",
        rel_path: "store-sales/oil.csv",
        url_segment: "t4tiana/store-sales-time-series-forecasting/resolve/main/oil.csv",
        xl: false,
    },
    SourceMeta {
        role: "store-sales-table",
        rel_path: "store-sales/stores.csv",
        url_segment: "t4tiana/store-sales-time-series-forecasting/resolve/main/stores.csv",
        xl: false,
    },
    SourceMeta {
        role: "store-sales-table",
        rel_path: "store-sales/holidays_events.csv",
        url_segment: "t4tiana/store-sales-time-series-forecasting/resolve/main/holidays_events.csv",
        xl: false,
    },
    SourceMeta {
        role: "store-sales-table",
        rel_path: "store-sales/transactions.csv",
        url_segment: "t4tiana/store-sales-time-series-forecasting/resolve/main/transactions.csv",
        xl: false,
    },
    SourceMeta {
        role: "store-sales-table",
        rel_path: "store-sales/test.csv",
        url_segment: "t4tiana/store-sales-time-series-forecasting/resolve/main/test.csv",
        xl: false,
    },
    SourceMeta {
        role: "ngn-fraud-csv",
        rel_path: "ngn-fraud/V2-nigerian-financial-transactions-and-fraud.csv",
        url_segment: "electricsheepafrica/Nigerian-Financial-Transactions-and-Fraud-Detection-Dataset/resolve/main/V2-nigerian-financial-transactions-and-fraud-detection-dataset-for-model-training.csv",
        xl: true,
    },
    SourceMeta {
        role: "ecommerce-behavior-csv",
        rel_path: "ecommerce-behavior/ecommerce-behavior-data.csv",
        url_segment: "kevykibbz/ecommerce-behavior-data-from-multi-category-store_oct-nov_2019/resolve/main/ecommerce-behavior-data-from-multi-category-store_oct-nov_2019.csv",
        xl: true,
    },
];

fn source_url(meta: &SourceMeta) -> String {
    format!("{HUB_DATASETS}/{}", meta.url_segment)
}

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
    let include_xl = args.iter().any(|arg| arg == INCLUDE_XL_FLAG);
    let cache_override = cache_override(&args)?;

    let repo_root = paths::current_repo_root()?;
    let manifest_path = repo_root.join(DEFAULT_MANIFEST_RELPATH);
    let cache_dir = match cache_override {
        Some(dir) => std::path::PathBuf::from(dir),
        None => repo_root.join(DEFAULT_CACHE_RELPATH),
    };

    let active = sources_active(include_xl);
    println!(
        "hf-sources: source {SOURCE_LABEL}, {} active files",
        active.len()
    );

    if write_manifest {
        write_manifest_file(&manifest_path, &cache_dir, &active)?;
        println!("hf-sources: wrote manifest {}", manifest_path.display());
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
    if manifest.schema != MANIFEST_SCHEMA || manifest.source != SOURCE_LABEL {
        return Err(format!(
            "manifest header does not match pinned {SOURCE_LABEL}/{MANIFEST_SCHEMA}; regenerate the manifest deliberately"
        )
        .into());
    }

    let mut failures = Vec::new();
    for entry in &manifest.files {
        if let Err(reason) = materialize_entry(&cache_dir, entry, verify_only) {
            failures.push(format!("{}: {reason}", entry.path));
        }
    }

    if failures.is_empty() {
        println!(
            "hf-sources: verified {} files against {}",
            manifest.files.len(),
            manifest_path.display()
        );
        return Ok(std::process::ExitCode::SUCCESS);
    }
    for failure in &failures {
        eprintln!("hf-sources failure: {failure}");
    }
    Err(format!(
        "{} of {} source files failed verification or download",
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

fn sources_active(include_xl: bool) -> Vec<&'static SourceMeta> {
    SOURCES
        .iter()
        .filter(|source| include_xl || !source.xl)
        .collect()
}

fn materialize_entry(
    cache_dir: &std::path::Path,
    entry: &ManifestEntry,
    verify_only: bool,
) -> Result<(), String> {
    let cache_path = cache_dir.join(&entry.path);
    if verify_only {
        verify_digest(&cache_path, entry)?;
        return Ok(());
    }
    if cache_path.exists() {
        let result = verify_digest(&cache_path, entry);
        match result {
            Ok(()) => {
                println!("hf-sources: fresh {}", entry.path);
                return Ok(());
            }
            Err(reason) => {
                eprintln!(
                    "hf-sources: stale {} ({reason}); re-downloading",
                    entry.path
                );
                let _ = std::fs::remove_file(&cache_path);
            }
        }
    }
    let source = SOURCES
        .iter()
        .find(|source| source.rel_path == entry.path)
        .ok_or_else(|| format!("no source registered for {}", entry.path))?;
    let url = source_url(source);
    download(&url, &cache_path)?;
    verify_digest(&cache_path, entry)?;
    println!("hf-sources: fetched {}", entry.path);
    Ok(())
}

fn download(url: &str, dest: &std::path::Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("create {}: {error}", parent.display()))?;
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
        .status()
        .map_err(|error| format!("run {DOWNLOAD_TOOL} for {url}: {error}"))?;
    if !status.success() {
        return Err(format!("download command failed for {url}"));
    }
    std::fs::rename(&partial, dest).map_err(|error| {
        format!(
            "rename {} to {}: {error}",
            partial.display(),
            dest.display()
        )
    })?;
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
    fixtures: &[&'static SourceMeta],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut entries = Vec::with_capacity(fixtures.len());
    for fixture in fixtures {
        let cache_path = cache_dir.join(fixture.rel_path);
        if !cache_path.exists() {
            let url = source_url(fixture);
            download(&url, &cache_path)
                .map_err(|error| format!("{}: {error}", fixture.rel_path))?;
        }
        let (size, fingerprint) =
            hash_file(&cache_path).map_err(|error| format!("{}: {error}", fixture.rel_path))?;
        entries.push(ManifestEntry {
            path: fixture.rel_path.to_string(),
            role: fixture.role.to_string(),
            bytes: size,
            algorithm: fingerprint.algorithm.clone(),
            canonicalization: fingerprint.canonicalization.clone(),
            digest: fingerprint.digest.clone(),
        });
    }
    let manifest = Manifest {
        schema: MANIFEST_SCHEMA.to_string(),
        source: SOURCE_LABEL.to_string(),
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
