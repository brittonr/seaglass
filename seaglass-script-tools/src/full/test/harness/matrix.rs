#[path = "matrix/metadata.rs"]
mod metadata;
#[path = "matrix/model.rs"]
mod model;
#[path = "matrix/parse.rs"]
mod parse;
#[path = "matrix/render.rs"]
mod render;
#[path = "matrix/scan.rs"]
mod scan;
#[path = "matrix/strings.rs"]
mod strings;
#[path = "matrix/validate.rs"]
mod validate;

#[cfg(test)]
#[path = "matrix/tests.rs"]
mod tests;

use seaglass_content_identity::{
    fingerprint_contract_validated_artifact, ContractValidatedArtifactFingerprintInput,
    DomainSeparatedFingerprint, FingerprintDomain,
};

pub use model::{RailSelectionFact, RailSelectionModel};

const WORKSPACE_MANIFEST_PATH: &str = "Cargo.toml";
const MATRIX_POLICY_PATH: &str = "docs/full-test-harness.ncl";
const MATRIX_DOC_PATH: &str = "docs/full-test-harness.md";
const CHECK_SCRIPT_PATH: &str = "scripts/check-full-test-harness-matrix.sh";
const CHECK_BIN_PATH: &str = "seaglass-script-tools/src/bin/check-full-test-harness-matrix.rs";
const RELEASE_RAIL_SOURCE_PATH: &str =
    "seaglass-script-tools/src/dogfood/release/readiness/render.rs";
const RELEASE_DOC_PATH: &str = "docs/dogfood-release-readiness.md";
const SUPPORT_DOC_PATH: &str = "docs/dogfood-supported-surface.md";
const README_PATH: &str = "README.md";
const MATRIX_COMMAND: &str = "scripts/check-full-test-harness-matrix.sh";
const MATRIX_GATE_NAME: &str = "Full test harness matrix";
const MATRIX_CONTRACT_IDENTITY: &str = "docs/full-test-harness.ncl#FullTestHarnessMatrix";
const WORKSPACE_MEMBERS_FIELD: &str = "members =";
const WORKSPACE_AREAS_FIELD: &str = "workspace_areas =";
const CROSS_CUTTING_RAILS_FIELD: &str = "cross_cutting_rails =";
const AREA_FIELD: &str = "area =";
const MEMBERS_FIELD: &str = "members =";
const RAILS_FIELD: &str = "rails =";
const NAME_FIELD: &str = "name =";
const COMMAND_FIELD: &str = "command =";
const KIND_FIELD: &str = "kind =";
const DEFAULT_LOCAL_FIELD: &str = "default_local =";
const EVIDENCE_FIELD: &str = "evidence =";
const REQUIRED_COVERAGE_KINDS_FIELD: &str = "required_coverage_kinds =";
const POSITIVE_CASES_FIELD: &str = "positive_cases =";
const NEGATIVE_CASES_FIELD: &str = "negative_cases =";
const FAILURE_HANDOFF_FIELD: &str = "failure_handoff =";
const EXECUTE_PERMISSION_MASK: u32 = 0o111;
const NICKEL_BLOCK_CAPACITY: usize = 64;
const QUOTED_STRING_CAPACITY: usize = 32;
const RELIABLE_METADATA_DIRS: &[&str] = &[
    "seaglass-test-harness/tests",
    "seaglass-pipeline/tests",
    "seaglass-daemon/tests",
];
const RELIABLE_METADATA_FILES: &[&str] = &["seaglass-connector-postgres/src/lib.rs"];
const RUST_EXTENSION: &str = "rs";

const ALLOWED_COVERAGE_KINDS: &[&str] = &[
    "unit",
    "integration",
    "negative",
    "browser",
    "visual",
    "live",
    "property-stress",
    "release-readiness",
];
const EVIDENCE_PATH_REASON_BLANK: &str = "blank evidence path";
const EVIDENCE_PATH_REASON_ABSOLUTE: &str = "absolute evidence path";
const EVIDENCE_PATH_REASON_HOME_RELATIVE: &str = "home-relative evidence path";
const EVIDENCE_PATH_REASON_URL: &str = "URL-like evidence path";
const EVIDENCE_PATH_REASON_BACKSLASH: &str = "backslash evidence path";
const EVIDENCE_PATH_REASON_TRAVERSAL: &str = "parent-traversal evidence path";
const EVIDENCE_PATH_REASON_EMPTY_SEGMENT: &str = "empty path segment";
const EVIDENCE_PATH_REASON_CURRENT_SEGMENT: &str = "current-directory path segment";
const EVIDENCE_PATH_REASON_WHITESPACE: &str = "leading or trailing whitespace";
const URL_SCHEME_MARKER: &str = "://";
const CURRENT_DIRECTORY_SEGMENT: &str = ".";
const PARENT_DIRECTORY_SEGMENT: &str = "..";
const REQUIRED_MATRIX_TOKENS: &[&str] = &[
    "FullTestHarnessMatrix",
    "workspace_areas",
    "cross_cutting_rails",
    "positive_cases",
    "negative_cases",
    "failure_handoff",
    "command",
    "kind",
    "default_local",
    "evidence",
    "unit",
    "integration",
    "negative",
    "browser",
    "visual",
    "live",
    "property-stress",
    "release-readiness",
];

const REQUIRED_DOC_TOKENS: &[&str] = &[
    MATRIX_COMMAND,
    "scripts/check-full-test-harness-matrix.sh --model",
    "scripts/check-full-test-harness-matrix.sh --report",
    "unsupported rail kinds",
    "stale `Run with:` comments",
    "unclassified ignored tests",
    "cargo nextest run --workspace -P ci",
    "await runOmpBrowserRail()",
    "scripts/dogfood-release-readiness.sh",
    "Positive and negative coverage",
];

const REQUIRED_SCRIPT_TOKENS: &[&str] =
    &["check-full-test-harness-matrix", "seaglass-script-tools"];

const REQUIRED_RELEASE_TOKENS: &[&str] = &[MATRIX_GATE_NAME, MATRIX_COMMAND];
const REQUIRED_SUPPORT_TOKENS: &[&str] = &["Full test harness matrix", MATRIX_COMMAND];
const REQUIRED_README_TOKENS: &[&str] = &["docs/full-test-harness.md"];
const UI_WEB_PLATFORM_AREA: &str = "ui-web-platform-shell";
const UI_FAST_COMPONENT_ALLOCATION_TOKEN: &str = "fast component contracts";
const UI_BROWSER_INTEGRATION_ALLOCATION_TOKEN: &str = "browser integration";
const UI_COMPONENT_FAILURE_HANDOFF_TOKEN: &str = "component rail stdout";
const UI_BROWSER_FAILURE_HANDOFF_TOKEN: &str = "browser failure bundle";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    pub report: Report,
    pub selection_model: RailSelectionModel,
    pub policy_fingerprint: DomainSeparatedFingerprint,
}

struct ContractValidatedMatrix {
    matrix: parse::Matrix,
    canonical_json: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub workspace_members: usize,
    pub workspace_areas: usize,
    pub required_matrix_tokens: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: &'static str,
        source: std::io::Error,
    },
    #[error("workspace manifest has no members block")]
    EmptyWorkspaceMembers,
    #[error("full test harness matrix missing token in {artifact}: {token}")]
    MissingToken {
        artifact: &'static str,
        token: &'static str,
    },
    #[error("full test harness matrix has no workspace_areas entries")]
    EmptyWorkspaceAreas,
    #[error("full test harness matrix has no cross_cutting_rails entries")]
    EmptyCrossCuttingRails,
    #[error("full test harness matrix omits workspace member from workspace_areas: {member}")]
    MissingWorkspaceMember { member: String },
    #[error("full test harness matrix lists unknown workspace member {member} in {area}")]
    UnknownWorkspaceMember { area: String, member: String },
    #[error("full test harness matrix lists duplicate workspace member {member} in {areas}")]
    DuplicateWorkspaceMember { member: String, areas: String },
    #[error("full test harness matrix lists duplicate required coverage kind {kind}")]
    DuplicateRequiredCoverageKind { kind: String },
    #[error("full test harness matrix required coverage kind {kind} is unsupported")]
    UnsupportedRequiredCoverageKind { kind: String },
    #[error("full test harness matrix required coverage kind {kind} has no rail representation")]
    MissingCoverageKindRepresentation { kind: String },
    #[error("full test harness matrix lists duplicate rail name {name} in {contexts}")]
    DuplicateRailName { name: String, contexts: String },
    #[error("full test harness matrix evidence path {path} in {context} is invalid: {reason}")]
    InvalidEvidencePath {
        context: String,
        path: String,
        reason: &'static str,
    },
    #[error("full test harness matrix missing field {field} in {context}")]
    MissingField {
        context: String,
        field: &'static str,
    },
    #[error("full test harness matrix field {field} in {context} is empty")]
    EmptyField {
        context: String,
        field: &'static str,
    },
    #[error("full test harness matrix field {field} in {context} has unbalanced delimiters")]
    UnbalancedField {
        context: String,
        field: &'static str,
    },
    #[error("full test harness matrix field {field} in {context} is not a boolean")]
    InvalidBooleanField {
        context: String,
        field: &'static str,
    },
    #[error(
        "full test harness UI coverage allocation in {area} field {field} is missing token: {token}"
    )]
    MissingUiCoverageAllocation {
        area: String,
        field: &'static str,
        token: &'static str,
    },
    #[error(
        "full test harness rail kind {kind} in {context} is not listed in required_coverage_kinds"
    )]
    UnsupportedRailKind { context: String, kind: String },
    #[error("full test harness metadata drift:\n{summary}")]
    MetadataDrift { summary: String },
    #[error("full test harness rail command script is missing or not executable: {path}")]
    RailScriptNotExecutable { path: String },
    #[error("full test harness checker script is not executable: {path}")]
    ScriptNotExecutable { path: &'static str },
    #[error("full test harness matrix contract export failed for {path}: {source}")]
    PolicyContractExport {
        path: &'static str,
        source: seaglass_nickel_eval::NickelError,
    },
    #[error("full test harness matrix canonical JSON export failed for {path}: {source}")]
    PolicyCanonicalJson {
        path: &'static str,
        source: serde_json::Error,
    },
    #[error("full test harness matrix canonical schema export failed for {path}: {source}")]
    PolicyCanonicalSchema {
        path: &'static str,
        source: serde_json::Error,
    },
    #[error("full test harness matrix fingerprint material failed: {source}")]
    PolicyFingerprintMaterial {
        source: seaglass_content_identity::FingerprintMaterialError,
    },
    #[error("failed to read metadata directory {path}: {source}")]
    ReadMetadataDir {
        path: &'static str,
        source: std::io::Error,
    },
    #[error("failed to read metadata file {path}: {source}")]
    ReadMetadataFile {
        path: String,
        source: std::io::Error,
    },
}

type Result<T> = std::result::Result<T, Error>;

pub fn run_check(repo_root: &std::path::Path) -> Result<Report> {
    Ok(run_analysis(repo_root)?.report)
}

pub fn run_analysis(repo_root: &std::path::Path) -> Result<Analysis> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!WORKSPACE_MANIFEST_PATH.is_empty());

    let workspace_manifest = read_required_file(repo_root, WORKSPACE_MANIFEST_PATH)?;
    let matrix = read_required_file(repo_root, MATRIX_POLICY_PATH)?;
    let matrix_doc = read_required_file(repo_root, MATRIX_DOC_PATH)?;
    let check_script = read_required_file(repo_root, CHECK_SCRIPT_PATH)?;
    let check_bin = read_required_file(repo_root, CHECK_BIN_PATH)?;
    let release_source = read_required_file(repo_root, RELEASE_RAIL_SOURCE_PATH)?;
    let release_doc = read_required_file(repo_root, RELEASE_DOC_PATH)?;
    let surface_doc_text = read_required_file(repo_root, SUPPORT_DOC_PATH)?;
    let readme = read_required_file(repo_root, README_PATH)?;
    let metadata_files = read_metadata_files(repo_root)?;
    let contract_validated = load_contract_validated_matrix(repo_root)?;
    let policy_fingerprint = policy_fingerprint(&contract_validated.canonical_json)?;

    validate_script_executable(repo_root)?;
    let validated = validate::check_contract_validated_with_metadata(
        validate::Texts {
            workspace_manifest: &workspace_manifest,
            matrix: &matrix,
            matrix_doc: &matrix_doc,
            check_script: &check_script,
            check_bin: &check_bin,
            release_source: &release_source,
            release_doc: &release_doc,
            support_doc: &surface_doc_text,
            readme: &readme,
        },
        &metadata_files,
        contract_validated.matrix,
    )?;
    let rail_commands = model::rail_commands(&validated.selection_model);
    require_rail_scripts_exist(repo_root, &rail_commands)?;
    Ok(Analysis {
        report: validated.report,
        selection_model: validated.selection_model,
        policy_fingerprint,
    })
}

fn load_contract_validated_matrix(repo_root: &std::path::Path) -> Result<ContractValidatedMatrix> {
    let value = seaglass_nickel_eval::evaluate_file::<serde_json::Value>(
        &repo_root.join(MATRIX_POLICY_PATH),
    )
    .map_err(|source| Error::PolicyContractExport {
        path: MATRIX_POLICY_PATH,
        source,
    })?;
    let canonical_json =
        serde_json::to_vec(&value).map_err(|source| Error::PolicyCanonicalJson {
            path: MATRIX_POLICY_PATH,
            source,
        })?;
    let matrix = parse::matrix_from_canonical_value(value)?;
    Ok(ContractValidatedMatrix {
        matrix,
        canonical_json,
    })
}

fn policy_fingerprint(canonical_json: &[u8]) -> Result<DomainSeparatedFingerprint> {
    fingerprint_contract_validated_artifact(ContractValidatedArtifactFingerprintInput {
        contract_identity: MATRIX_CONTRACT_IDENTITY,
        domain: FingerprintDomain::FullTestHarnessMatrixPolicy,
        canonical_bytes: canonical_json,
    })
    .map_err(|source| Error::PolicyFingerprintMaterial { source })
}

pub fn render_selection_model(model: &RailSelectionModel) -> String {
    render::model_markdown(model)
}

pub fn render_selection_report(model: &RailSelectionModel) -> String {
    render::report_markdown(model)
}

fn read_metadata_files(repo_root: &std::path::Path) -> Result<Vec<metadata::MetadataFile>> {
    let mut paths = Vec::new();
    for directory in RELIABLE_METADATA_DIRS {
        collect_rust_files(repo_root, directory, &mut paths)?;
    }
    for path in RELIABLE_METADATA_FILES {
        paths.push((*path).to_string());
    }
    paths.sort();
    paths.dedup();

    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        let text = std::fs::read_to_string(repo_root.join(&path)).map_err(|source| {
            Error::ReadMetadataFile {
                path: path.clone(),
                source,
            }
        })?;
        files.push(metadata::MetadataFile { path, text });
    }
    Ok(files)
}

fn collect_rust_files(
    repo_root: &std::path::Path,
    relative_dir: &'static str,
    paths: &mut Vec<String>,
) -> Result<()> {
    let directory = repo_root.join(relative_dir);
    let entries = std::fs::read_dir(&directory).map_err(|source| Error::ReadMetadataDir {
        path: relative_dir,
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| Error::ReadMetadataDir {
            path: relative_dir,
            source,
        })?;
        let path = entry.path();
        if path.extension().and_then(std::ffi::OsStr::to_str) != Some(RUST_EXTENSION) {
            continue;
        }
        let Ok(relative) = path.strip_prefix(repo_root) else {
            continue;
        };
        paths.push(relative.to_string_lossy().replace('\\', "/"));
    }
    Ok(())
}

fn read_required_file(repo_root: &std::path::Path, path: &'static str) -> Result<String> {
    std::fs::read_to_string(repo_root.join(path)).map_err(|source| Error::ReadFile { path, source })
}

fn validate_script_executable(repo_root: &std::path::Path) -> Result<()> {
    let metadata =
        std::fs::metadata(repo_root.join(CHECK_SCRIPT_PATH)).map_err(|source| Error::ReadFile {
            path: CHECK_SCRIPT_PATH,
            source,
        })?;
    let mode = std::os::unix::fs::PermissionsExt::mode(&metadata.permissions());
    if mode & EXECUTE_PERMISSION_MASK == 0 {
        return Err(Error::ScriptNotExecutable {
            path: CHECK_SCRIPT_PATH,
        });
    }
    Ok(())
}

fn require_rail_scripts_exist(repo_root: &std::path::Path, commands: &[String]) -> Result<()> {
    for command in commands {
        let Some(script_path) = script_path_from_command(command) else {
            continue;
        };
        let path = script_path.to_string();
        let metadata = std::fs::metadata(repo_root.join(&path))
            .map_err(|_| Error::RailScriptNotExecutable { path: path.clone() })?;
        let mode = std::os::unix::fs::PermissionsExt::mode(&metadata.permissions());
        if mode & EXECUTE_PERMISSION_MASK == 0 {
            return Err(Error::RailScriptNotExecutable { path });
        }
    }
    Ok(())
}

fn script_path_from_command(command: &str) -> Option<&str> {
    let first_word = command.split_whitespace().next()?;
    if first_word.starts_with("scripts/") {
        Some(first_word)
    } else {
        None
    }
}
