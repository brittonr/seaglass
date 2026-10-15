#[path = "ratchet/json.rs"]
mod json;
#[path = "ratchet/policy.rs"]
mod policy;
#[path = "ratchet/validate.rs"]
mod validate;

#[cfg(test)]
#[path = "ratchet/tests.rs"]
mod tests;

const POLICY_PATH: &str = "docs/code-coverage-ratchet.ncl";
const FULL_HARNESS_PATH: &str = "docs/full-test-harness.ncl";
const FULL_HARNESS_DOC_PATH: &str = "docs/full-test-harness.md";
const CHECK_SCRIPT_PATH: &str = "scripts/check-code-coverage-ratchet.sh";
const CHECK_BIN_PATH: &str = "seaglass-script-tools/src/bin/check-code-coverage-ratchet.rs";
const DEFAULT_SUMMARY_PATH: &str = "target/coverage/summary.json";
const LINE_THRESHOLD_FIELD: &str = "lines_percent";
const FUNCTION_THRESHOLD_FIELD: &str = "functions_percent";
const REGION_THRESHOLD_FIELD: &str = "regions_percent";
const EXECUTE_PERMISSION_MASK: u32 = 0o111;
const PERCENT_MINIMUM: f64 = 0.0;
const PERCENT_MAXIMUM: f64 = 100.0;

const REQUIRED_POLICY_TOKENS: &[&str] = &[
    "CoverageRatchetPolicy",
    "CoverageThresholds",
    "measurement_command",
    "thresholds",
    "ratchet_rule",
    CHECK_SCRIPT_PATH,
];

const REQUIRED_HARNESS_TOKENS: &[&str] = &[CHECK_SCRIPT_PATH, "code coverage ratchet"];
const REQUIRED_HARNESS_DOC_TOKENS: &[&str] =
    &[CHECK_SCRIPT_PATH, "cargo llvm-cov nextest", "ratchet"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    pub lines_percent: f64,
    pub functions_percent: f64,
    pub regions_percent: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Observed {
    pub lines_percent: f64,
    pub functions_percent: f64,
    pub regions_percent: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Report {
    pub thresholds: Thresholds,
    pub observed: Option<Observed>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    #[error("coverage ratchet policy missing token: {token}")]
    MissingPolicyToken { token: &'static str },
    #[error("coverage ratchet docs missing token in {path}: {token}")]
    MissingDocToken {
        path: &'static str,
        token: &'static str,
    },
    #[error("coverage ratchet policy missing numeric field: {field}")]
    MissingThreshold { field: &'static str },
    #[error("coverage ratchet policy has invalid numeric field {field}: {value}")]
    InvalidThreshold { field: &'static str, value: String },
    #[error("coverage ratchet policy field {field} offset overflowed")]
    ThresholdOffsetOverflow { field: &'static str },
    #[error("coverage ratchet threshold {field} outside 0..=100: {value}")]
    ThresholdOutOfRange { field: &'static str, value: f64 },
    #[error("coverage ratchet checker script is missing or not executable: {path}")]
    ScriptNotExecutable { path: &'static str },
    #[error("coverage summary JSON is invalid: {source}")]
    InvalidSummaryJson { source: serde_json::Error },
    #[error("coverage summary JSON has no data entries")]
    EmptySummary,
    #[error(
        "coverage summary is below ratchet threshold for {metric}: observed {observed:.2}% < required {required:.2}%"
    )]
    BelowThreshold {
        metric: &'static str,
        observed: f64,
        required: f64,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn policy_check(repo_root: &std::path::Path) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());

    let texts = policy::read_texts(repo_root)?;
    let thresholds = validate::metadata(repo_root, &texts)?;
    Ok(Report {
        thresholds,
        observed: None,
    })
}

pub fn check_summary(
    repo_root: &std::path::Path,
    summary_path: &std::path::Path,
) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!summary_path.as_os_str().is_empty());

    let policy_state = policy_check(repo_root)?;
    let summary = read_arbitrary_file(summary_path)?;
    let observed = json::observed(&summary)?;
    validate::observed_against_thresholds(observed, policy_state.thresholds)?;
    Ok(Report {
        thresholds: policy_state.thresholds,
        observed: Some(observed),
    })
}

pub fn default_summary_path(repo_root: &std::path::Path) -> std::path::PathBuf {
    debug_assert!(!repo_root.as_os_str().is_empty());
    repo_root.join(DEFAULT_SUMMARY_PATH)
}

fn read_repo_file(repo_root: &std::path::Path, path: &'static str) -> Result<String> {
    std::fs::read_to_string(repo_root.join(path)).map_err(|source| Error::ReadFile {
        path: path.to_string(),
        source,
    })
}

fn read_arbitrary_file(path: &std::path::Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.display().to_string(),
        source,
    })
}
