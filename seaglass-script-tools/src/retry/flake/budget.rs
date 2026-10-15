use seaglass_test_harness::retry::{
    default_retry_jsonl_path, flake_report, read_retry_records, render_flake_report, FlakeBudget,
    FlakeBudgetMode, FlakeReport, RetryEvidenceError, RetryRecord,
};
use std::path::{Path, PathBuf};
use std::str::FromStr;

pub const USAGE: &str = "usage: check-retry-flake-budget [--input PATH] [--out PATH] --mode advisory|enforcing --retry-pass-budget N --retry-failure-budget N --timeout-budget N --panic-budget N";

const DEFAULT_BUDGET_LIMIT: u32 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub input: PathBuf,
    pub out: Option<PathBuf>,
    pub budget: FlakeBudget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    pub report: FlakeReport,
    pub rendered: String,
}

impl CheckResult {
    pub fn gate_pass(&self) -> bool {
        self.report.budget.gate_pass
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{USAGE}")]
    Help,
    #[error("missing value for {0}")]
    MissingValue(&'static str),
    #[error("unknown argument: {0}")]
    UnknownArgument(String),
    #[error("invalid number for {flag}: {value}: {source}")]
    InvalidNumber {
        flag: &'static str,
        value: String,
        source: std::num::ParseIntError,
    },
    #[error(transparent)]
    RetryEvidence(#[from] RetryEvidenceError),
    #[error("failed to write retry flake report {path}: {source}")]
    WriteReport {
        path: String,
        source: std::io::Error,
    },
}

pub fn parse_args(args: &[String]) -> Result<Request, Error> {
    let mut input = default_retry_jsonl_path();
    let mut out = None;
    let mut mode = FlakeBudgetMode::Advisory;
    let mut retry_pass_limit = DEFAULT_BUDGET_LIMIT;
    let mut retry_failure_limit = DEFAULT_BUDGET_LIMIT;
    let mut timeout_limit = DEFAULT_BUDGET_LIMIT;
    let mut panic_limit = DEFAULT_BUDGET_LIMIT;
    let mut index = 0_usize;

    while index < args.len() {
        match args[index].as_str() {
            "--help" | "-h" => return Err(Error::Help),
            "--input" => input = PathBuf::from(next_value(args, &mut index, "--input")?),
            "--out" => out = Some(PathBuf::from(next_value(args, &mut index, "--out")?)),
            "--mode" => {
                let value = next_value(args, &mut index, "--mode")?;
                mode = FlakeBudgetMode::from_str(&value)?;
            }
            "--retry-pass-budget" => {
                retry_pass_limit = parse_budget(
                    next_value(args, &mut index, "--retry-pass-budget")?,
                    "--retry-pass-budget",
                )?;
            }
            "--retry-failure-budget" => {
                retry_failure_limit = parse_budget(
                    next_value(args, &mut index, "--retry-failure-budget")?,
                    "--retry-failure-budget",
                )?;
            }
            "--timeout-budget" => {
                timeout_limit = parse_budget(
                    next_value(args, &mut index, "--timeout-budget")?,
                    "--timeout-budget",
                )?;
            }
            "--panic-budget" => {
                panic_limit = parse_budget(
                    next_value(args, &mut index, "--panic-budget")?,
                    "--panic-budget",
                )?;
            }
            other => return Err(Error::UnknownArgument(other.to_owned())),
        }
        index = index.saturating_add(1);
    }

    Ok(Request {
        input,
        out,
        budget: FlakeBudget::new(
            mode,
            retry_pass_limit,
            retry_failure_limit,
            timeout_limit,
            panic_limit,
        ),
    })
}

pub fn evaluate_records(records: &[RetryRecord], budget: FlakeBudget) -> CheckResult {
    let report = flake_report(records, budget);
    let rendered = render_flake_report(&report);
    CheckResult { report, rendered }
}

pub fn run_request(request: &Request) -> Result<CheckResult, Error> {
    let records = read_retry_records(&request.input)?;
    let result = evaluate_records(&records, request.budget);
    if let Some(path) = &request.out {
        write_report(path, &result.rendered)?;
    }
    Ok(result)
}

fn next_value(args: &[String], index: &mut usize, flag: &'static str) -> Result<String, Error> {
    let value_index = index.saturating_add(1);
    let Some(value) = args.get(value_index) else {
        return Err(Error::MissingValue(flag));
    };
    *index = value_index;
    Ok(value.clone())
}

fn parse_budget(value: String, flag: &'static str) -> Result<u32, Error> {
    value.parse::<u32>().map_err(|source| Error::InvalidNumber {
        flag,
        value,
        source,
    })
}

fn write_report(path: &Path, rendered: &str) -> Result<(), Error> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| Error::WriteReport {
            path: path.display().to_string(),
            source,
        })?;
    }
    std::fs::write(path, rendered).map_err(|source| Error::WriteReport {
        path: path.display().to_string(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_test_harness::retry::{build_retry_records, RetryAttemptFact, RetryFailureClass};

    const FIRST_ATTEMPT: u32 = 1;
    const SECOND_ATTEMPT: u32 = 2;
    const TWO_ATTEMPTS: u32 = 2;
    const ELAPSED_MS: u128 = 12;
    const ZERO_BUDGET: u32 = 0;
    const ONE_BUDGET: u32 = 1;

    #[test]
    fn parse_args_accepts_explicit_budget() {
        let args = strings(&[
            "--input",
            "target/retries.jsonl",
            "--out",
            "target/report.txt",
            "--mode",
            "enforcing",
            "--retry-pass-budget",
            "1",
            "--retry-failure-budget",
            "2",
            "--timeout-budget",
            "3",
            "--panic-budget",
            "4",
        ]);

        let request = parse_args(&args).expect("args parse");

        assert_eq!(request.input, PathBuf::from("target/retries.jsonl"));
        assert_eq!(request.out, Some(PathBuf::from("target/report.txt")));
        assert_eq!(request.budget.mode, FlakeBudgetMode::Enforcing);
        assert_eq!(request.budget.retry_pass_limit, 1);
        assert_eq!(request.budget.retry_failure_limit, 2);
        assert_eq!(request.budget.timeout_limit, 3);
        assert_eq!(request.budget.panic_limit, 4);
    }

    #[test]
    fn advisory_budget_reports_but_passes() {
        let result = evaluate_records(
            &fixture_records(),
            FlakeBudget::new(
                FlakeBudgetMode::Advisory,
                ZERO_BUDGET,
                ZERO_BUDGET,
                ZERO_BUDGET,
                ZERO_BUDGET,
            ),
        );

        assert!(result.gate_pass());
        assert!(result.rendered.contains("budget_mode: advisory"));
        assert!(result.rendered.contains("retry_pass_tests: 1"));
    }

    #[test]
    fn enforcing_budget_within_limits_passes() {
        let result = evaluate_records(
            &fixture_records(),
            FlakeBudget::new(
                FlakeBudgetMode::Enforcing,
                ONE_BUDGET,
                ZERO_BUDGET,
                ONE_BUDGET,
                ZERO_BUDGET,
            ),
        );

        assert!(result.gate_pass());
        assert!(result.report.budget.violations.is_empty());
    }

    #[test]
    fn enforcing_budget_exceeded_fails() {
        let result = evaluate_records(
            &fixture_records(),
            FlakeBudget::new(
                FlakeBudgetMode::Enforcing,
                ZERO_BUDGET,
                ZERO_BUDGET,
                ZERO_BUDGET,
                ZERO_BUDGET,
            ),
        );

        assert!(!result.gate_pass());
        assert_eq!(result.report.budget.violations.len(), 2);
    }

    #[test]
    fn rejects_unsupported_budget_mode() {
        let args = strings(&["--mode", "silent"]);

        let error = parse_args(&args).expect_err("unsupported mode must fail");

        assert!(matches!(
            error,
            Error::RetryEvidence(RetryEvidenceError::UnsupportedBudgetMode(_))
        ));
    }

    #[test]
    fn rejects_bad_budget_number() {
        let args = strings(&["--retry-pass-budget", "many"]);

        let error = parse_args(&args).expect_err("invalid budget must fail");

        assert!(matches!(error, Error::InvalidNumber { .. }));
    }

    #[test]
    fn rejects_unknown_argument() {
        let args = strings(&["--surprise"]);

        let error = parse_args(&args).expect_err("unknown arg must fail");

        assert!(matches!(error, Error::UnknownArgument(_)));
    }

    fn fixture_records() -> Vec<RetryRecord> {
        build_retry_records(
            "retry_pass_test",
            TWO_ATTEMPTS,
            &[
                RetryAttemptFact::failure(FIRST_ATTEMPT, RetryFailureClass::Timeout, ELAPSED_MS),
                RetryAttemptFact::success(SECOND_ATTEMPT, ELAPSED_MS),
            ],
        )
        .expect("records build")
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }
}
