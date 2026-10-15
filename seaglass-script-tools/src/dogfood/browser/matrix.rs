const EVIDENCE_ENV: &str = "SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR";
const CONFIG_PATH: &str = "docs/dogfood-browser-matrix-readiness.json";
const SUMMARY_FILE: &str = "browser-matrix-summary.json";
const SUCCESS_PREFIX: &str = "dogfood browser matrix passed";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Checked { target_names: Vec<String> },
    FailClosedSelfTestPassed,
    UnsupportedTargetSelfTestPassed,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "usage: scripts/check-dogfood-browser-matrix.sh [--self-test|--self-test-fail-closed|--self-test-unsupported-target]"
    )]
    Usage,
    #[error(
        "browser matrix blocked: set SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR to captured per-target browser artifacts"
    )]
    MissingEvidenceDir,
    #[error("missing browser-matrix-summary.json in evidence directory")]
    MissingSummary,
    #[error("missing browser matrix readiness config")]
    MissingConfig,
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
    #[error("failed to create {path}: {source}")]
    CreateDir {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to remove {path}: {source}")]
    RemoveDir {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to parse {path}: {source}")]
    ParseJson {
        path: std::path::PathBuf,
        source: serde_json::Error,
    },
    #[error("browser matrix readiness config must include desktop-omp-1280x800")]
    MissingPrimaryTarget,
    #[error("browser matrix support rule must be true: {rule}")]
    SupportRule { rule: &'static str },
    #[error("browser matrix summary ok must be true")]
    SummaryNotOk,
    #[error("browser matrix summary must list targets")]
    MissingTargets,
    #[error("browser matrix target must have a name")]
    TargetMissingName,
    #[error("browser matrix target is not configured/supported: {name}")]
    UnsupportedTarget { name: String },
    #[error("target {name} missing {field}")]
    TargetMissingField { name: String, field: &'static str },
    #[error("target {name} {field} does not match readiness config")]
    TargetFieldMismatch { name: String, field: &'static str },
    #[error("target {name} visual_editor must be passed")]
    VisualEditorNotPassed { name: String },
    #[error("target {name} missing {artifact_key}")]
    TargetMissingArtifactRef { name: String, artifact_key: String },
    #[error("target {name} artifact missing or empty: {artifact}")]
    MissingArtifact {
        name: String,
        artifact: std::path::PathBuf,
    },
    #[error("target {name} DOM contains placeholder marker: {marker}")]
    PlaceholderDom { name: String, marker: &'static str },
    #[error("target {name} DOM does not look like a Seaglass app capture")]
    NonSeaglassDom { name: String },
    #[error("browser matrix missing configured target(s): {targets}")]
    MissingConfiguredTargets { targets: String },
    #[error("browser matrix unexpectedly passed without evidence")]
    FailClosedUnexpectedPass,
    #[error("browser matrix fail-closed exit code was {actual}, want 127")]
    FailClosedWrongExit { actual: u8 },
    #[error("browser matrix unexpectedly passed unsupported target evidence")]
    UnsupportedTargetUnexpectedPass,
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, serde::Deserialize)]
struct ReadinessConfig {
    configured_targets: Vec<ConfiguredTarget>,
    support_rules: SupportRules,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct ConfiguredTarget {
    name: String,
    browser: String,
    device: String,
    viewport: String,
    required_artifacts: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
struct SupportRules {
    only_configured_targets_may_pass: bool,
    missing_evidence_fails_closed: bool,
    partial_target_failure_fails_profile: bool,
    unlisted_browsers_and_devices_remain_unclaimed: bool,
}

#[derive(Debug, serde::Deserialize, serde::Serialize)]
struct Summary {
    ok: bool,
    targets: Vec<SummaryTarget>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
struct SummaryTarget {
    name: String,
    browser: String,
    device: String,
    viewport: String,
    dom_artifact: String,
    screenshot_artifact: String,
    log_artifact: String,
    visual_editor: String,
}

pub fn run(repo_root: &std::path::Path, args: &[String]) -> Result<Outcome> {
    match args {
        [] => {
            let evidence_dir = std::env::var_os(EVIDENCE_ENV)
                .map(std::path::PathBuf::from)
                .filter(|path| path.is_dir())
                .ok_or(Error::MissingEvidenceDir)?;
            check(repo_root, &evidence_dir)
        }
        [flag] if flag == "--self-test" => selftest::run_self_test(repo_root),
        [flag] if flag == "--self-test-fail-closed" => {
            selftest::run_fail_closed_self_test(repo_root)
        }
        [flag] if flag == "--self-test-unsupported-target" => {
            selftest::run_unsupported_target_self_test(repo_root)
        }
        _ => Err(Error::Usage),
    }
}

pub fn check(repo_root: &std::path::Path, evidence_dir: &std::path::Path) -> Result<Outcome> {
    let summary_path = evidence_dir.join(SUMMARY_FILE);
    if !summary_path.exists() {
        return Err(Error::MissingSummary);
    }
    let config_path = repo_root.join(CONFIG_PATH);
    if !config_path.exists() {
        return Err(Error::MissingConfig);
    }

    let config: ReadinessConfig = io::read_json(&config_path)?;
    let summary: Summary = io::read_json(&summary_path)?;
    rules::validate_config(&config)?;
    let target_names = rules::validate_summary(evidence_dir, &config, &summary)?;
    Ok(Outcome::Checked { target_names })
}

pub fn success_line(outcome: &Outcome) -> Option<String> {
    match outcome {
        Outcome::Checked { target_names } => Some(format!(
            "{SUCCESS_PREFIX}: {} configured target(s): {}",
            target_names.len(),
            target_names.join(", ")
        )),
        Outcome::FailClosedSelfTestPassed => {
            Some("dogfood browser matrix fail-closed ok".to_owned())
        }
        Outcome::UnsupportedTargetSelfTestPassed => {
            Some("dogfood browser matrix unsupported-target fail-closed ok".to_owned())
        }
    }
}

pub fn exit_code_for_error(error: &Error) -> std::process::ExitCode {
    match error {
        Error::Usage => std::process::ExitCode::from(64),
        Error::MissingEvidenceDir => std::process::ExitCode::from(127),
        _ => std::process::ExitCode::from(1),
    }
}

#[path = "matrix/io.rs"]
mod io;
#[path = "matrix/rules.rs"]
mod rules;
#[path = "matrix/selftest.rs"]
mod selftest;

#[cfg(test)]
#[path = "matrix/tests.rs"]
mod tests;
