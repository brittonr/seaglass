pub(super) const EVIDENCE_ENV: &str = "SEAGLASS_VM_APP_EVIDENCE_DIR";
pub(super) const SUMMARY_FILE: &str = "vm-app-smoke.json";
pub(super) const REQUIRED_ARTIFACTS: &[&str] = &[
    "artifacts/vm-boot.log",
    "artifacts/dx-serve.log",
    "artifacts/app-root.html",
];
pub(super) const VALID_TARGET_NAME: &str = "nixos-app-http-smoke";
pub(super) const SELF_TEST_TEMP_PREFIX: &str = "seaglass-vm-app-self-test";
pub(super) const USAGE_EXIT_CODE: u8 = 64;
pub(super) const GENERAL_FAILURE_EXIT_CODE: u8 = 1;
pub(super) const MISSING_EVIDENCE_EXIT_CODE: u8 = 127;
pub(super) const EMPTY_FILE_BYTES: u64 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Checked { target_count: usize },
    FailClosedSelfTestPassed,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("usage: scripts/check-dogfood-vm-app-matrix.sh [--self-test|--self-test-fail-closed]")]
    Usage,
    #[error("vm/app matrix blocked: set SEAGLASS_VM_APP_EVIDENCE_DIR to captured VM boot and HTTP app evidence")]
    MissingEvidenceDir,
    #[error("missing vm-app-smoke.json in evidence directory")]
    MissingSummary,
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to inspect {path}: {source}")]
    ReadMetadata {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to write {path}: {source}")]
    WriteFile {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to create {path}: {source}")]
    CreateDir {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to remove directory {path}: {source}")]
    RemoveDir {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to remove file {path}: {source}")]
    RemoveFile {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to parse {path}: {source}")]
    ParseJson {
        path: std::path::PathBuf,
        source: serde_json::Error,
    },
    #[error("failed to serialize vm/app summary fixture: {source}")]
    SerializeJson { source: serde_json::Error },
    #[error("vm/app summary ok must be true")]
    SummaryNotOk,
    #[error("vm/app summary must list at least one target")]
    MissingTargets,
    #[error("vm/app target must have a name")]
    TargetMissingName,
    #[error("vm/app target must be {expected}, found {actual}")]
    TargetUnexpectedName {
        expected: &'static str,
        actual: String,
    },
    #[error("target {name} missing true {field}")]
    TargetMissingTrue { name: String, field: &'static str },
    #[error("target {name} must list artifacts")]
    TargetMissingArtifacts { name: String },
    #[error("target {name} must list required VM/app artifact: {artifact}")]
    TargetMissingRequiredArtifact { name: String, artifact: &'static str },
    #[error("target {name} artifact missing or empty: {artifact}")]
    MissingArtifact {
        name: String,
        artifact: std::path::PathBuf,
    },
    #[error("vm/app matrix unexpectedly passed without evidence")]
    FailClosedUnexpectedPass,
    #[error("vm/app matrix fail-closed exit code was {actual}, want 127")]
    FailClosedWrongExit { actual: u8 },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub(super) struct Summary {
    pub(super) ok: bool,
    pub(super) targets: Vec<Target>,
}

#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub(super) struct Target {
    pub(super) name: String,
    pub(super) vm_booted: bool,
    pub(super) app_ready: bool,
    pub(super) artifacts: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum TargetFlag {
    VmBooted,
    AppReady,
}

pub(super) const REQUIRED_TARGET_FLAGS: &[TargetFlag] = &[TargetFlag::VmBooted, TargetFlag::AppReady];

impl TargetFlag {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::VmBooted => "vm_booted",
            Self::AppReady => "app_ready",
        }
    }

    pub(super) fn value(self, target: &Target) -> bool {
        match self {
            Self::VmBooted => target.vm_booted,
            Self::AppReady => target.app_ready,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ArtifactCheck<'a> {
    pub(super) evidence_dir: &'a std::path::Path,
    pub(super) target_name: &'a str,
    pub(super) artifact: &'a str,
}
