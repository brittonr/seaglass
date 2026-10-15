const SUPPORT_DOC: &str = "docs/dogfood-supported-surface.md";
const RELEASE_READINESS_DOC: &str = "docs/dogfood-release-readiness.md";
const READINESS_PROFILE_MANIFEST: &str = "docs/dogfood-readiness-profiles.json";
const RELEASE_RAIL: &str = "scripts/dogfood-release-readiness.sh";
const RELEASE_RAIL_SOURCE: &str = "seaglass-script-tools/src/dogfood/release/readiness.rs";
const RELEASE_RAIL_RENDER_SOURCE: &str =
    "seaglass-script-tools/src/dogfood/release/readiness/render.rs";
const RELEASE_RAIL_GATES_SOURCE: &str =
    "seaglass-script-tools/src/dogfood/release/readiness/gates.rs";
const RELEASE_RAIL_SOURCE_PATHS: &[&str] = &[
    RELEASE_RAIL_SOURCE,
    RELEASE_RAIL_RENDER_SOURCE,
    RELEASE_RAIL_GATES_SOURCE,
];
const README: &str = "README.md";
const MATRIX_START: &str = "<!-- dogfood-support-matrix:start -->";
const MATRIX_END: &str = "<!-- dogfood-support-matrix:end -->";
const BACKTICK_WIDTH: usize = 1;
const SUPPORT_PATH_TOKEN_CAPACITY: usize = 32;

const VALID_LABELS: &[&str] = &["supported", "preview", "experimental", "unsupported"];
const REQUIRED_SURFACE_FRAGMENTS: &[&str] = &[
    "Headless `seaglass-run` batch workflow",
    "Audit receipts and report JSON",
    "Booted VM/app matrix",
    "Browser dogfood UI smoke",
    "Public production deployment/SLA/customer release",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub row_count: usize,
    pub supported_count: usize,
    pub default_local_profile_checked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SupportRow {
    surface: String,
    label: String,
    evidence: String,
    handoff: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("missing dogfood supported-surface document: {path}")]
    MissingSupportDoc { path: &'static str },
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: &'static str,
        source: std::io::Error,
    },
    #[error("support matrix start marker missing")]
    MissingStartMarker,
    #[error("support matrix end marker missing")]
    MissingEndMarker,
    #[error("support matrix markers missing")]
    MatrixMarkersMissing,
    #[error("malformed support matrix row: {line}")]
    MalformedRow { line: String },
    #[error("support matrix has no rows")]
    EmptyMatrix,
    #[error("unknown support label {label:?} for {surface:?}")]
    UnknownLabel { label: String, surface: String },
    #[error("supported surface lacks evidence: {surface}")]
    MissingEvidence { surface: String },
    #[error("supported surface lacks handoff: {surface}")]
    MissingHandoff { surface: String },
    #[error("supported surface evidence is not linked to a gate/doc/archive: {surface}")]
    UnlinkedEvidence { surface: String },
    #[error("supported surface evidence path does not exist: {path} ({surface})")]
    MissingEvidencePath { path: String, surface: String },
    #[error("supported surface script evidence is not executable: {path} ({surface})")]
    ScriptEvidenceNotExecutable { path: String, surface: String },
    #[error("supported surface cites archived evidence but no matching archive exists: {surface}")]
    MissingArchiveEvidence { surface: String },
    #[error("missing required surface row containing: {fragment}")]
    MissingRequiredSurface { fragment: &'static str },
    #[error("README must link to dogfood supported-surface matrix")]
    ReadmeMissingSupportLink,
    #[error("dogfood release-readiness docs must link to supported-surface matrix")]
    ReadinessMissingSupportLink,
    #[error("missing dogfood readiness profile manifest")]
    MissingProfileManifest,
    #[error("support matrix must link dogfood readiness profile manifest")]
    SupportMissingProfileManifestLink,
    #[error("dogfood release-readiness docs must mention readiness profile checker")]
    ReadinessMissingProfileChecker,
    #[error("release rail summary must stop listing supported-surface matrix as unsupported")]
    ReleaseRailMissingUnsupportedNoneMarker,
    #[error("release rail gate inventory must not contain stale unsupported-in-this-rail entries")]
    ReleaseRailContainsStaleUnsupported,
    #[error("release rail must include readiness promotion profile gate")]
    ReleaseRailMissingReadinessProfile,
    #[error("default-local readiness profile failed\n{source}")]
    DefaultLocalProfileFailed { source: crate::command::Error },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn check(repo_root: &std::path::Path, run_default_local_profile: bool) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!VALID_LABELS.is_empty());

    let doc_path = repo_root.join(SUPPORT_DOC);
    if !doc_path.is_file() {
        return Err(Error::MissingSupportDoc { path: SUPPORT_DOC });
    }

    let doc = read_repo_file(repo_root, SUPPORT_DOC)?;
    if !doc.contains(MATRIX_START) {
        return Err(Error::MissingStartMarker);
    }
    if !doc.contains(MATRIX_END) {
        return Err(Error::MissingEndMarker);
    }

    let rows = parse::rows(&doc)?;
    rules::rows(repo_root, &rows)?;
    rules::required_fragments(&rows)?;
    docs::cross(repo_root, &doc)?;

    if run_default_local_profile {
        crate::command::Spec::new("scripts/check-dogfood-readiness-profile.sh")
            .arg("--profile")
            .arg("default-local")
            .current_dir(repo_root)
            .output_limit_bytes(64 * 1024)
            .run()
            .map_err(|source| Error::DefaultLocalProfileFailed { source })?;
    }

    Ok(Report {
        row_count: rows.len(),
        supported_count: rows.iter().filter(|row| row.label == "supported").count(),
        default_local_profile_checked: run_default_local_profile,
    })
}

fn read_repo_file(repo_root: &std::path::Path, path: &'static str) -> Result<String> {
    std::fs::read_to_string(repo_root.join(path)).map_err(|source| Error::ReadFile { path, source })
}

#[path = "surface/docs.rs"]
mod docs;
#[path = "surface/parse.rs"]
mod parse;
#[path = "surface/rules.rs"]
mod rules;

#[cfg(test)]
#[path = "surface/tests.rs"]
mod tests;
