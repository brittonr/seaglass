static TEMP_WORKSPACE_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const INPUT_FIXTURE: &str = "examples/audit-receipts/input.csv";
const PIPELINE_FIXTURE: &str = "examples/audit-receipts/pipeline.ncl";
const SUCCESS_MESSAGE: &str =
    "dogfood file-format matrix passed: json parquet xml xlsx compat-json compat-sg";
const REPLAYABLE_AUDIT_RECEIPT_TIMESTAMP: &str = "2026-05-21T00:00:00Z";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Json,
    Parquet,
    Xml,
    Xlsx,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Parquet => "parquet",
            Self::Xml => "xml",
            Self::Xlsx => "xlsx",
        }
    }

    fn pipeline_format(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Parquet => "parquet",
            Self::Xml => "xml",
            Self::Xlsx => "excel",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub output_formats: Vec<Kind>,
    pub compat_json_checked: bool,
    pub compat_sg_checked: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to create temporary directory {path}: {source}")]
    CreateTempDir {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to copy {from} to {to}: {source}")]
    CopyFixture {
        from: std::path::PathBuf,
        to: std::path::PathBuf,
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
    #[error("failed to parse JSON output {path}: {source}")]
    ParseJson {
        path: std::path::PathBuf,
        source: serde_json::Error,
    },
    #[error("unsupported format case: {0}")]
    UnsupportedFormat(String),
    #[error("expected output artifact {path} to exist and be non-empty")]
    MissingArtifact { path: std::path::PathBuf },
    #[error("expected transformed output {path} to contain {expected:?}")]
    OutputMissing {
        path: std::path::PathBuf,
        expected: String,
    },
    #[error("expected parquet output {path} to start and end with PAR1 magic bytes")]
    ParquetMagic { path: std::path::PathBuf },
    #[error("expected XML output {path} to contain parseable-looking XML")]
    XmlShape { path: std::path::PathBuf },
    #[error("failed to run {program}: {source}")]
    CommandSpawn {
        program: &'static str,
        source: std::io::Error,
    },
    #[error("{program} failed with status {status:?}\nstdout:\n{stdout}\nstderr:\n{stderr}")]
    CommandFailed {
        program: &'static str,
        status: Option<i32>,
        stdout: String,
        stderr: String,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn run(repo_root: &std::path::Path, _args: &[String]) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!INPUT_FIXTURE.is_empty());

    let workspace = files::TempWorkspace::create()?;
    files::copy_fixture(repo_root, INPUT_FIXTURE, &workspace.path.join("input.csv"))?;
    files::copy_fixture(
        repo_root,
        PIPELINE_FIXTURE,
        &workspace.path.join("pipeline.ncl"),
    )?;

    for format in [Kind::Json, Kind::Parquet, Kind::Xml, Kind::Xlsx] {
        cases::output_case(repo_root, &workspace.path, format)?;
    }
    cases::compat_case(repo_root, &workspace.path)?;

    println!("{SUCCESS_MESSAGE}");
    Ok(Report {
        output_formats: vec![Kind::Json, Kind::Parquet, Kind::Xml, Kind::Xlsx],
        compat_json_checked: true,
        compat_sg_checked: true,
    })
}

pub fn success_message() -> &'static str {
    SUCCESS_MESSAGE
}

pub fn exit_code_for_error(error: &Error) -> std::process::ExitCode {
    match error {
        Error::UnsupportedFormat(_) => std::process::ExitCode::from(64),
        Error::CommandFailed {
            status: Some(code), ..
        } => u8::try_from(*code)
            .map(std::process::ExitCode::from)
            .unwrap_or(std::process::ExitCode::FAILURE),
        _ => std::process::ExitCode::FAILURE,
    }
}

#[path = "matrix/cases.rs"]
mod cases;
#[path = "matrix/files.rs"]
mod files;

#[cfg(test)]
#[path = "matrix/tests.rs"]
mod tests;
