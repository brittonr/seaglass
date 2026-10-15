const DEFAULT_PROFILE: &str = "default-local";
const SUMMARY_SCOPE: &str = "internal dogfood readiness only; not public production readiness";
const OPTIONAL_EXPENSIVE_EXCLUSION: &str = "Booted VM/app matrix";
const ARG_STEP: usize = 1;
const USAGE: &str = "usage: dogfood-release-readiness [--allow-dirty] [--report-dir DIR] [--summary-json PATH] [--validate-summary-json PATH] [--profile NAME] [--self-test-summary]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub allow_dirty: bool,
    pub report_dir: Option<std::path::PathBuf>,
    pub summary_json: Option<std::path::PathBuf>,
    pub validate_summary_json_path: Option<std::path::PathBuf>,
    pub readiness_profile: String,
    pub summary_self_test: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            allow_dirty: false,
            report_dir: None,
            summary_json: None,
            validate_summary_json_path: None,
            readiness_profile: DEFAULT_PROFILE.to_string(),
            summary_self_test: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub report: std::path::PathBuf,
    pub log_dir: std::path::PathBuf,
    pub status: Status,
    pub failures: usize,
    pub blocked: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    Fail,
    Blocked,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Blocked => "blocked",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SummaryJson {
    pub status: Status,
    pub required_gates_failed: usize,
    pub blocked_gates_count: usize,
    pub failed_gates: Vec<String>,
    pub blocked_gates: Vec<String>,
    pub optional_expensive_not_run: Vec<String>,
    pub report: String,
    pub logs: String,
    pub scope: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{USAGE}")]
    Usage,
    #[error("missing value for {flag}\n{USAGE}")]
    MissingValue { flag: String },
    #[error("failed to create {path}: {source}")]
    CreateDir {
        path: String,
        source: std::io::Error,
    },
    #[error("failed to write {path}: {source}")]
    WriteFile {
        path: String,
        source: std::io::Error,
    },
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    #[error("failed to parse {path}: {source}")]
    JsonParse {
        path: String,
        source: serde_json::Error,
    },
    #[error("failed to serialize summary JSON: {0}")]
    JsonSerialize(#[from] serde_json::Error),
    #[error("command {program} failed to spawn: {source}")]
    Spawn {
        program: String,
        source: std::io::Error,
    },
    #[error("command {program} produced invalid utf-8: {source}")]
    Utf8 {
        program: String,
        source: std::string::FromUtf8Error,
    },
    #[error("summary JSON contract invalid: {0}")]
    InvalidSummary(String),
    #[error("summary self-test failed: expected {expected:?} in output\n{output}")]
    SummarySelfTestMissing { expected: String, output: String },
    #[error("summary JSON fixture mismatch for {fixture}")]
    SummaryFixtureMismatch { fixture: String },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn parse_args(args: &[String]) -> Result<Options> {
    debug_assert!(!DEFAULT_PROFILE.is_empty());
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));

    let mut options = Options::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--allow-dirty" => options.allow_dirty = true,
            "--self-test-summary" => options.summary_self_test = true,
            "--report-dir" => {
                index = index.saturating_add(ARG_STEP);
                options.report_dir = Some(next_value(args, index, "--report-dir")?.into());
            }
            "--summary-json" => {
                index = index.saturating_add(ARG_STEP);
                options.summary_json = Some(next_value(args, index, "--summary-json")?.into());
            }
            "--validate-summary-json" => {
                index = index.saturating_add(ARG_STEP);
                options.validate_summary_json_path =
                    Some(next_value(args, index, "--validate-summary-json")?.into());
            }
            "--profile" => {
                index = index.saturating_add(ARG_STEP);
                options.readiness_profile = next_value(args, index, "--profile")?;
            }
            _ => return Err(Error::Usage),
        }
        index = index.saturating_add(ARG_STEP);
    }
    Ok(options)
}

pub fn run(repo_root: &std::path::Path, options: &Options) -> Result<Outcome> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!options.readiness_profile.is_empty());

    if let Some(path) = &options.validate_summary_json_path {
        summary::validate_file(path)?;
        println!("readiness summary JSON contract valid: {}", path.display());
        return Ok(Outcome {
            report: std::path::PathBuf::new(),
            log_dir: std::path::PathBuf::new(),
            status: Status::Pass,
            failures: 0,
            blocked: 0,
        });
    }

    let output_dir_path = options
        .report_dir
        .clone()
        .unwrap_or_else(|| repo_root.join("target/dogfood-release-readiness"));
    io::create_dir_all(&output_dir_path)?;
    let revision = io::command_text(repo_root, "git", &["rev-parse", "--short", "HEAD"])?;
    let timestamp = io::command_text(repo_root, "date", &["-u", "+%Y%m%dT%H%M%SZ"])?;
    let markdown_path =
        output_dir_path.join(format!("dogfood-readiness-{revision}-{timestamp}.md"));
    let log_dir_path = output_dir_path.join(format!("logs-{revision}-{timestamp}"));
    io::create_dir_all(&log_dir_path)?;
    let mut state = state::Rail::new(
        markdown_path.clone(),
        log_dir_path.clone(),
        options.readiness_profile.clone(),
    );

    if options.summary_self_test {
        selftest::run(repo_root, &mut state, &output_dir_path)?;
        println!("readiness summary self-test passed");
        return Ok(Outcome {
            report: markdown_path,
            log_dir: log_dir_path,
            status: Status::Pass,
            failures: 0,
            blocked: 0,
        });
    }

    io::write_file(
        &markdown_path,
        &render::initial_report(repo_root, options, &state)?,
    )?;
    gates::run_all(repo_root, options, &mut state)?;
    io::append_file(&markdown_path, &render::final_summary(&state))?;
    let operator_summary = render::emit_operator_summary(&state, options.summary_json.as_deref())?;
    print!("{operator_summary}");

    let status = state.status();
    render::print_status(&state, &markdown_path);

    Ok(Outcome {
        report: markdown_path,
        log_dir: log_dir_path,
        status,
        failures: state.failures,
        blocked: state.blocked,
    })
}
fn next_value(args: &[String], index: usize, flag: &str) -> Result<String> {
    args.get(index).cloned().ok_or_else(|| Error::MissingValue {
        flag: flag.to_string(),
    })
}

#[path = "readiness/commands.rs"]
mod commands;
#[path = "readiness/gates.rs"]
mod gates;
#[path = "readiness/headless.rs"]
mod headless;
#[path = "readiness/io.rs"]
mod io;
#[path = "readiness/render.rs"]
mod render;
#[path = "readiness/runner.rs"]
mod runner;
#[path = "readiness/summary/selftest.rs"]
mod selftest;
#[path = "readiness/state.rs"]
mod state;
#[path = "readiness/summary/mod.rs"]
mod summary;

#[cfg(test)]
#[path = "readiness/tests/mod.rs"]
mod tests;
