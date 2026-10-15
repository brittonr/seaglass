const READINESS_JSON: &str = "docs/dogfood-p2p-networking-readiness.json";
const SUPPORTED_SURFACE_DOC: &str = "docs/dogfood-supported-surface.md";
const SUMMARY_FILE: &str = "p2p-summary.json";
const TRANSCRIPT_FILE: &str = "p2p-transcript.json";
const LOG_FILE: &str = "p2p-harness.log";
const TARGET_BOUNDARY: &str = "local-iroh-two-peer-agent-rpc-no-relay";
const SUCCESS_PREFIX: &str = "dogfood p2p-networking harness ok";
const MIN_DIRECT_SERVER_ADDRESS_COUNT: i64 = 1;
const MISSING_DIRECT_SERVER_ADDRESS_COUNT: i64 = 0;

const REQUIRED_TOPOLOGY_FIELDS: &[&str] = &[
    "artifact_paths",
    "connection_mode",
    "distributed_execution",
    "nat_traversal",
    "peer_discovery",
    "relay_mode",
    "status",
    "target_boundary",
    "topology_id",
    "transport_path",
];

const UNSUPPORTED_TOPOLOGIES: &[&str] = &[
    "distributed-execution",
    "nat-traversal-public-internet",
    "public-peer-discovery",
    "relay-backed-public-peers",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub summary_path: std::path::PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("usage: {program} [--evidence-dir DIR]")]
    Usage { program: String },
    #[error(
        "p2p-networking profile requires SEAGLASS_P2P_NETWORKING_EVIDENCE_DIR or --evidence-dir"
    )]
    MissingEvidenceDir,
    #[error("missing or empty P2P evidence artifact: {path}")]
    MissingArtifact { path: std::path::PathBuf },
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to parse {path}: {source}")]
    ParseJson {
        path: std::path::PathBuf,
        source: serde_json::Error,
    },
    #[error("P2P topology schema required fields drifted")]
    TopologyFieldsDrift,
    #[error("P2P topology schema must keep {topology} unsupported")]
    UnsupportedTopologyMissing { topology: &'static str },
    #[error("P2P summary field mismatch for {field}: {actual:?}")]
    SummaryFieldMismatch {
        field: &'static str,
        actual: serde_json::Value,
    },
    #[error("P2P summary missing positive evidence")]
    MissingPositive,
    #[error("P2P positive path did not pass: {actual:?}")]
    PositiveStatus { actual: serde_json::Value },
    #[error("P2P positive path missing {field}")]
    PositiveMissing { field: &'static str },
    #[error("P2P positive reply request_id mismatch")]
    ReplyRequestIdMismatch,
    #[error("P2P positive path did not record a direct server address")]
    MissingDirectAddress,
    #[error("P2P positive path did not record clean shutdown")]
    PositiveCleanShutdown,
    #[error("P2P summary missing negative evidence")]
    MissingNegative,
    #[error("P2P malformed negative path did not pass: {actual:?}")]
    MalformedStatus { actual: serde_json::Value },
    #[error("P2P malformed negative path did not reject input")]
    MalformedRejected,
    #[error("P2P malformed negative path returned a passable reply")]
    MalformedReply,
    #[error("P2P malformed negative path did not report prerequisite")]
    MalformedPrerequisite,
    #[error("P2P disconnect negative path did not pass: {actual:?}")]
    DisconnectStatus { actual: serde_json::Value },
    #[error("P2P disconnect path did not record cleanup")]
    DisconnectCleanShutdown,
    #[error("P2P disconnect path left stale promotion evidence")]
    DisconnectStaleEvidence,
    #[error("P2P summary artifact refs are incomplete")]
    ArtifactRefs,
    #[error("P2P transcript missing {key}")]
    TranscriptMissing { key: &'static str },
    #[error("P2P harness log missing {phrase}")]
    LogMissing { phrase: &'static str },
    #[error("support matrix must name the bounded P2P target after promotion")]
    SupportTarget,
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn parse_evidence_dir<I, S>(
    program: &str,
    args: I,
    env_evidence: Option<S>,
) -> Result<std::path::PathBuf>
where
    I: IntoIterator<Item = String>,
    S: Into<std::path::PathBuf>,
{
    debug_assert!(!program.is_empty());
    debug_assert!(!SUMMARY_FILE.is_empty());

    let mut args = args.into_iter();
    let evidence_dir = match args.next() {
        Some(flag) if flag == "--evidence-dir" => args
            .next()
            .map(std::path::PathBuf::from)
            .ok_or_else(|| Error::Usage {
                program: program.to_owned(),
            })?,
        Some(_) => {
            return Err(Error::Usage {
                program: program.to_owned(),
            });
        }
        None => env_evidence
            .map(Into::into)
            .ok_or(Error::MissingEvidenceDir)?,
    };

    if args.next().is_some() {
        return Err(Error::Usage {
            program: program.to_owned(),
        });
    }

    Ok(evidence_dir)
}

pub fn check(repo_root: &std::path::Path, evidence_dir: &std::path::Path) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!evidence_dir.as_os_str().is_empty());

    let summary_path = evidence_dir.join(SUMMARY_FILE);
    let transcript_path = evidence_dir.join(TRANSCRIPT_FILE);
    let log_path = evidence_dir.join(LOG_FILE);
    for path in [&summary_path, &transcript_path, &log_path] {
        io::require_non_empty(path)?;
    }

    let summary = io::read_json(&summary_path)?;
    let transcript = io::read_json(&transcript_path)?;
    let log = io::read_text(&log_path)?;
    let readiness = io::read_json(&repo_root.join(READINESS_JSON))?;
    schema::validate(&readiness)?;
    summary::validate(&summary)?;
    transcript::validate_outputs(&transcript, &log)?;

    let surface_doc_text = io::read_text(&repo_root.join(SUPPORTED_SURFACE_DOC))?;
    if !surface_doc_text.contains(TARGET_BOUNDARY) {
        return Err(Error::SupportTarget);
    }

    Ok(Report { summary_path })
}

pub fn success_line(summary_path: &std::path::Path) -> String {
    format!("{SUCCESS_PREFIX}: {}", summary_path.display())
}

pub fn exit_code_for_error(error: &Error) -> std::process::ExitCode {
    match error {
        Error::Usage { .. } => std::process::ExitCode::from(64),
        Error::MissingEvidenceDir => std::process::ExitCode::from(127),
        _ => std::process::ExitCode::from(1),
    }
}

#[path = "harness/io.rs"]
mod io;
#[path = "harness/schema.rs"]
mod schema;
#[path = "harness/summary.rs"]
mod summary;
#[path = "harness/transcript.rs"]
mod transcript;

#[cfg(test)]
#[path = "harness/tests.rs"]
mod tests;
