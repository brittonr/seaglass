const READINESS_PROFILES: &str = "docs/dogfood-readiness-profiles.json";
const BROWSER_MATRIX_CONFIG: &str = "docs/dogfood-browser-matrix-readiness.json";
const VM_EVIDENCE_ENV: &str = "SEAGLASS_VM_APP_EVIDENCE_DIR";
const BROWSER_EVIDENCE_ENV: &str = "SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR";
const CHILDREN: &[&str] = &["vm-app-matrix", "browser-matrix"];
const SELF_TEST_DIR_ATTEMPTS: u16 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    SelfTestPassed,
    AggregatePassed,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("usage: scripts/check-dogfood-optional-expensive.sh [--self-test]")]
    Usage,
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: &'static str,
        source: std::io::Error,
    },
    #[error("failed to parse {path}: {source}")]
    ParseJson {
        path: &'static str,
        source: serde_json::Error,
    },
    #[error("optional-expensive blocked: unsupported children={children:?}")]
    UnsupportedChildren { children: Vec<String> },
    #[error("optional-expensive blocked: missing evidence env {missing:?}")]
    MissingEvidenceEnv { missing: Vec<&'static str> },
    #[error("failed to create self-test directory {path}: {source}")]
    CreateTempDir {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to serialize browser matrix self-test summary: {source}")]
    SerializeBrowserSummary { source: serde_json::Error },
    #[error("failed to write self-test file {path}: {source}")]
    WriteSelfTestFile {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to remove self-test directory {path}: {source}")]
    RemoveTempDir {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("child gate {gate} failed with status {status:?}")]
    ChildGateFailed {
        gate: &'static str,
        status: Option<i32>,
    },
    #[error("failed to run child gate {gate}: {source}")]
    ChildGateSpawn {
        gate: &'static str,
        source: std::io::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, serde::Deserialize)]
struct ReadinessManifest {
    profiles: std::collections::BTreeMap<String, ReadinessProfile>,
}

#[derive(Debug, serde::Deserialize)]
struct ReadinessProfile {
    status: String,
}

#[derive(Debug, serde::Deserialize)]
struct BrowserMatrixConfig {
    configured_targets: Vec<BrowserTarget>,
}

#[derive(Debug, serde::Deserialize)]
struct BrowserTarget {
    name: String,
    browser: String,
    device: String,
    viewport: String,
}

#[derive(Debug, serde::Serialize)]
struct BrowserSummary<'a> {
    ok: bool,
    targets: Vec<BrowserSummaryTarget<'a>>,
}

#[derive(Debug, serde::Serialize)]
struct BrowserSummaryTarget<'a> {
    name: &'a str,
    browser: &'a str,
    device: &'a str,
    viewport: &'a str,
    dom_artifact: String,
    screenshot_artifact: String,
    log_artifact: &'static str,
    visual_editor: &'static str,
}

pub fn run(repo_root: &std::path::Path, args: &[String]) -> Result<Outcome> {
    match args {
        [] => run_aggregate(repo_root),
        [flag] if flag == "--self-test" => selftest::run_self_test(repo_root),
        _ => Err(Error::Usage),
    }
}

pub fn run_aggregate(repo_root: &std::path::Path) -> Result<Outcome> {
    rules::validate_supported_children(repo_root)?;
    child::require_evidence_envs()?;
    child::run_gate(repo_root, "scripts/check-dogfood-vm-app-matrix.sh")?;
    child::run_gate(repo_root, "scripts/check-dogfood-browser-matrix.sh")?;
    println!("dogfood optional-expensive aggregate passed: vm-app-matrix browser-matrix");
    Ok(Outcome::AggregatePassed)
}

#[path = "expensive/child.rs"]
mod child;
#[path = "expensive/io.rs"]
mod io;
#[path = "expensive/rules.rs"]
mod rules;
#[path = "expensive/selftest.rs"]
mod selftest;

#[cfg(test)]
#[path = "expensive/tests.rs"]
mod tests;
