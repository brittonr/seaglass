static TEMP_WORKSPACE_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const INPUT_FIXTURE: &str = "examples/audit-receipts/input.csv";
const SUCCESS_MESSAGE: &str = "dogfood native CLI subcommands passed: new validate list/list-alias/ls-alias contracts convert-stdio";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub templates_created: Vec<&'static str>,
    pub aliases_checked: Vec<&'static str>,
    pub contracts_checked: bool,
    pub stdio_convert_checked: bool,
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
    #[error("seaglass-cli stdin pipe was unavailable")]
    CliStdinUnavailable,
    #[error("failed to write stdin to seaglass-cli: {source}")]
    WriteStdin { source: std::io::Error },
    #[error("failed to parse JSON pipeline {path}: {source}")]
    ParseJson {
        path: std::path::PathBuf,
        source: serde_json::Error,
    },
    #[error("expected non-empty file: {path}")]
    MissingArtifact { path: std::path::PathBuf },
    #[error("expected {path} to contain {expected:?}")]
    MissingText {
        path: std::path::PathBuf,
        expected: String,
    },
    #[error("expected JSON pipeline {path} to contain a pipeline marker")]
    MissingPipelineMarker { path: std::path::PathBuf },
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
struct Output {
    status: Option<i32>,
    stdout: String,
    stderr: String,
}

pub fn run(repo_root: &std::path::Path, _args: &[String]) -> Result<Report> {
    let workspace = files::TempWorkspace::create()?;
    files::copy_fixture(repo_root, INPUT_FIXTURE, &workspace.path.join("input.csv"))?;

    cases::run(repo_root, &workspace.path)?;

    println!("{SUCCESS_MESSAGE}");
    Ok(Report {
        templates_created: vec!["basic", "composed", "parameterized"],
        aliases_checked: vec!["list-transformations", "list", "ls"],
        contracts_checked: true,
        stdio_convert_checked: true,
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

#[path = "subcommands/cases.rs"]
mod cases;
#[path = "subcommands/files.rs"]
mod files;
#[path = "subcommands/process.rs"]
mod process;

#[cfg(test)]
#[path = "subcommands/tests.rs"]
mod tests;
