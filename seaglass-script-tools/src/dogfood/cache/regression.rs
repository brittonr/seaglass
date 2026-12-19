static TEMP_WORKSPACE_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const INPUT_FIXTURE: &str = "examples/audit-receipts/input.csv";
const PIPELINE_FIXTURE: &str = "examples/audit-receipts/pipeline.ncl";
const EXECUTION_TIMESTAMP: &str = "2026-05-05T00:00:00Z";
const SUCCESS_MESSAGE: &str = "dogfood cache regression passed: fresh-miss warm-hit invalidation disabled-cache skip-unchanged";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("usage: scripts/check-dogfood-cache-regression.sh")]
    Usage,
    #[error("failed to create temporary directory {path}: {source}")]
    CreateTempDir {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to remove temporary directory {path}: {source}")]
    RemoveTempDir {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to copy {from} to {to}: {source}")]
    CopyFixture {
        from: std::path::PathBuf,
        to: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to remove {path}: {source}")]
    RemoveFile {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to write {path}: {source}")]
    WriteFile {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to parse receipt {path}: {source}")]
    ParseReceipt {
        path: std::path::PathBuf,
        source: serde_json::Error,
    },
    #[error("receipt {path} expected cache_hits={expected}, got {actual}")]
    CacheHits {
        path: std::path::PathBuf,
        expected: u64,
        actual: u64,
    },
    #[error("receipt {path} expected cache_misses={expected}, got {actual}")]
    CacheMisses {
        path: std::path::PathBuf,
        expected: u64,
        actual: u64,
    },
    #[error("receipt {path} expected enable_cache={expected}, got {actual}")]
    CacheEnabled {
        path: std::path::PathBuf,
        expected: bool,
        actual: bool,
    },
    #[error("receipt {path} expected schema_version={expected}, got {actual}")]
    SchemaVersion {
        path: std::path::PathBuf,
        expected: u64,
        actual: u64,
    },
    #[error("receipt {path} missing non-empty pipeline_digest.hex")]
    PipelineDigest { path: std::path::PathBuf },
    #[error("expected transformed output {path} to contain {expected:?}")]
    OutputMissing {
        path: std::path::PathBuf,
        expected: String,
    },
    #[error("failed to run seaglass-cli: {source}")]
    CliSpawn { source: std::io::Error },
    #[error("seaglass-cli failed with status {status:?}\nstdout:\n{stdout}\nstderr:\n{stderr}")]
    CliFailed {
        status: Option<i32>,
        stdout: String,
        stderr: String,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub fresh_miss: ReceiptExpectation,
    pub warm_hit: ReceiptExpectation,
    pub invalidation: ReceiptExpectation,
    pub disabled_cache: ReceiptExpectation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReceiptExpectation {
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub cache_enabled: bool,
}

#[derive(Debug, serde::Deserialize)]
struct AuditReceipt {
    schema_version: u64,
    cache_hits: u64,
    cache_misses: u64,
    options: ReceiptOptions,
    pipeline_digest: PipelineDigest,
}

#[derive(Debug, serde::Deserialize)]
struct ReceiptOptions {
    enable_cache: bool,
}

#[derive(Debug, serde::Deserialize)]
struct PipelineDigest {
    hex: String,
}

pub fn run(repo_root: &std::path::Path, args: &[String]) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!INPUT_FIXTURE.is_empty());

    if !args.is_empty() {
        return Err(Error::Usage);
    }

    let workspace = files::TempWorkspace::create()?;
    files::copy_fixture(repo_root, INPUT_FIXTURE, &workspace.path.join("input.csv"))?;
    files::copy_fixture(
        repo_root,
        PIPELINE_FIXTURE,
        &workspace.path.join("pipeline.ncl"),
    )?;

    cases::replay_case(repo_root, &workspace.path)?;
    cases::disabled_case(repo_root, &workspace.path)?;
    cases::skip_unchanged_case(repo_root, &workspace.path)?;

    println!("{SUCCESS_MESSAGE}");
    Ok(Report {
        fresh_miss: ReceiptExpectation {
            cache_hits: 0,
            cache_misses: 1,
            cache_enabled: true,
        },
        warm_hit: ReceiptExpectation {
            cache_hits: 1,
            cache_misses: 0,
            cache_enabled: true,
        },
        invalidation: ReceiptExpectation {
            cache_hits: 0,
            cache_misses: 1,
            cache_enabled: true,
        },
        disabled_cache: ReceiptExpectation {
            cache_hits: 0,
            cache_misses: 0,
            cache_enabled: false,
        },
    })
}

pub fn success_message() -> &'static str {
    SUCCESS_MESSAGE
}

pub fn exit_code_for_error(error: &Error) -> std::process::ExitCode {
    match error {
        Error::CliFailed {
            status: Some(code), ..
        } => u8::try_from(*code)
            .map(std::process::ExitCode::from)
            .unwrap_or(std::process::ExitCode::FAILURE),
        _ => std::process::ExitCode::FAILURE,
    }
}

#[path = "regression/cases.rs"]
mod cases;
#[path = "regression/files.rs"]
mod files;

#[cfg(test)]
#[path = "regression/tests.rs"]
mod tests;
