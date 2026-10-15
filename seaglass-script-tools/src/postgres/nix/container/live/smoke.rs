const OPT_IN_ENV: &str = "SEAGLASS_POSTGRES_NIX_CONTAINER_LIVE_SMOKE";
const EVIDENCE_DIR_ENV: &str = "SEAGLASS_POSTGRES_NIX_CONTAINER_EVIDENCE_DIR";
const PSQL_LIVE_ENV: &str = "SEAGLASS_POSTGRES_LIVE_SMOKE";
const RUST_ADAPTER_LIVE_ENV: &str = "SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE";
const PSQL_RECEIPT_ENV: &str = "SEAGLASS_POSTGRES_LIVE_SMOKE_RECEIPT";
const RUST_ADAPTER_RECEIPT_ENV: &str = "SEAGLASS_POSTGRES_RUST_ADAPTER_RECEIPT";
const POSTGRES_CREDENTIAL_REF_ENV: &str = "SEAGLASS_POSTGRES_CREDENTIAL_REF";
const POSTGRES_SCHEMA_ENV: &str = "SEAGLASS_POSTGRES_ALLOWED_SCHEMA";
const POSTGRES_TABLE_ENV: &str = "SEAGLASS_POSTGRES_ALLOWED_TABLE";

const CONTAINER_NAME: &str = "seaglass-postgres-nix-container-live-smoke";
const IMAGE_NAME: &str = "seaglass-postgres-live-smoke";
const IMAGE_TAG: &str = "17-nix-live";
const LOOPBACK_ADDR: &str = "127.0.0.1";
const POSTGRES_CONTAINER_PORT: &str = "5432";
const POSTGRES_DATABASE: &str = "postgres";
const POSTGRES_USER: &str = "seaglass";
const POSTGRES_SCHEMA: &str = "live_evidence";
const POSTGRES_TABLE: &str = "customers";
const POSTGRES_CREDENTIAL_REF: &str = "cred_ref_postgres_local_container";
const CARGO_TARGET_BASENAME: &str = ".cargo-target-postgres-container";

const READY_ATTEMPTS: usize = 60;
const READY_SLEEP: std::time::Duration = std::time::Duration::from_secs(1);
const TEMP_ATTEMPTS: usize = 100;
const CERT_DAYS: &str = "1";
const KEY_BITS: &str = "2048";
const PASSWORD_HEX_BYTES: &str = "24";
const FAILURE_EXIT: i32 = 1;
const ARG_VALUE_WINDOW_WIDTH: usize = 2;
const REPO_ROOT_SEARCH_DEPTH: usize = 16;
#[cfg(unix)]
const WORLD_READABLE_FILE_MODE: u32 = 0o644;

#[derive(Debug)]
pub enum RailError {
    Message(String),
    Usage(String),
    Io(std::io::Error),
    CommandFailed { program: String, status: i32 },
}

impl std::fmt::Display for RailError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Message(message) | Self::Usage(message) => formatter.write_str(message),
            Self::Io(error) => write!(formatter, "io error: {error}"),
            Self::CommandFailed { program, status } => {
                write!(formatter, "command {program} failed with status {status}")
            }
        }
    }
}

impl std::error::Error for RailError {}

impl From<std::io::Error> for RailError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

type Result<T> = std::result::Result<T, RailError>;

#[derive(Debug, Clone, PartialEq, Eq)]
struct RailConfig {
    repo: std::path::PathBuf,
    evidence_dir: std::path::PathBuf,
    cargo_target_dir: std::path::PathBuf,
}

#[derive(Debug)]
struct TempDirGuard {
    path: std::path::PathBuf,
}

impl TempDirGuard {
    fn create() -> Result<Self> {
        let base = std::env::temp_dir();
        let process_id = std::process::id();
        for attempt in 0..TEMP_ATTEMPTS {
            let path = base.join(format!(
                "seaglass-postgres-nix-container-{process_id}-{attempt}"
            ));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.into()),
            }
        }
        Err(RailError::Message(
            "unable to allocate temporary directory for Postgres container smoke".to_string(),
        ))
    }

    fn path(&self) -> &std::path::Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[derive(Debug)]
struct ServiceGuard;

impl Drop for ServiceGuard {
    fn drop(&mut self) {
        let _ = std::process::Command::new("docker")
            .arg("rm")
            .arg("-f")
            .arg(CONTAINER_NAME)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

pub fn run(args: impl IntoIterator<Item = String>) -> Result<()> {
    debug_assert!(!OPT_IN_ENV.is_empty());
    debug_assert!(!EVIDENCE_DIR_ENV.is_empty());

    let args: Vec<String> = args.into_iter().collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{}", args::usage());
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--self-test") {
        selfcheck::run()?;
        println!("postgres nix-container live smoke self-test passed");
        return Ok(());
    }
    if std::env::var(OPT_IN_ENV).as_deref() != Ok("1") {
        println!(
            "postgres nix-container live smoke skipped: set {OPT_IN_ENV}=1 and {EVIDENCE_DIR_ENV}=<dir> to build a Nix Docker Postgres service and run live smokes"
        );
        return Ok(());
    }

    let config = args::parse(&args)?;
    flow::execute(&config)
}

#[path = "smoke/core/args.rs"]
mod args;
#[path = "smoke/core/assets.rs"]
mod assets;
#[path = "smoke/run/env.rs"]
mod env;
#[path = "smoke/run/flow.rs"]
mod flow;
#[path = "smoke/run/process.rs"]
mod process;
#[path = "smoke/core/selfcheck.rs"]
mod selfcheck;
#[path = "smoke/run/service.rs"]
mod service;
#[path = "smoke/run/setup.rs"]
mod setup;

#[cfg(test)]
#[path = "smoke/core/tests.rs"]
mod tests;
