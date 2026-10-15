use std::io::{BufRead, Write};

mod fs {
    pub use std::fs::{File, create_dir_all};
}

mod io {
    pub use std::io::{BufReader, Error, Result};
}

use std::str::FromStr;


pub const RETRY_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_RETRY_JSONL: &str = "target/test-artifacts/retries.jsonl";
pub const RETRY_JSONL_ENV: &str = "SEAGLASS_RETRY_JSONL";

const FIRST_ATTEMPT: u32 = 1;
const METRIC_RETRY_PASS: &str = "retry_pass_tests";
const METRIC_RETRY_FAILURE: &str = "retry_failure_tests";
const METRIC_TIMEOUT_FAILURES: &str = "timeout_failures";
const METRIC_PANIC_FAILURES: &str = "panic_failures";
/// Initial record capacity for retry evidence read from an unbounded JSONL file.
const RETRY_RECORD_INITIAL_CAPACITY: usize = 16;

static RETRY_WRITE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetryOutcome {
    Success,
    Failure,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetryFailureClass {
    Timeout,
    Error,
    Panic,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetryFinalStatus {
    FirstPass,
    RetryPass,
    RetryExhausted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RetryAttemptFact {
    pub attempt: u32,
    pub outcome: RetryOutcome,
    pub failure_class: Option<RetryFailureClass>,
    pub elapsed_ms: u128,
}

impl RetryAttemptFact {
    pub fn success(attempt: u32, elapsed_ms: u128) -> Self {
        Self {
            attempt,
            outcome: RetryOutcome::Success,
            failure_class: None,
            elapsed_ms,
        }
    }

    pub fn failure(attempt: u32, failure_class: RetryFailureClass, elapsed_ms: u128) -> Self {
        Self {
            attempt,
            outcome: RetryOutcome::Failure,
            failure_class: Some(failure_class),
            elapsed_ms,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RetryRecord {
    pub schema_version: u32,
    pub test_name: String,
    pub attempt: u32,
    pub max_attempts: u32,
    pub outcome: RetryOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_class: Option<RetryFailureClass>,
    pub elapsed_ms: u128,
    pub final_status: RetryFinalStatus,
}

impl RetryRecord {
    fn from_attempt(
        test_name: &str,
        max_attempts: u32,
        final_status: RetryFinalStatus,
        attempt: RetryAttemptFact,
    ) -> Self {
        Self {
            schema_version: RETRY_SCHEMA_VERSION,
            test_name: test_name.to_owned(),
            attempt: attempt.attempt,
            max_attempts,
            outcome: attempt.outcome,
            failure_class: attempt.failure_class,
            elapsed_ms: attempt.elapsed_ms,
            final_status,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RetryEvidenceError {
    #[error("retry record test name is empty")]
    EmptyTestName,
    #[error("retry record has no attempts")]
    EmptyAttempts,
    #[error("retry record attempt {attempt} exceeds max attempts {max_attempts}")]
    InvalidAttempt { attempt: u32, max_attempts: u32 },
    #[error("retry attempts must be sequential: expected {expected}, got {actual}")]
    NonSequentialAttempt { expected: u32, actual: u32 },
    #[error("retry failure attempt {attempt} is missing a failure class")]
    MissingFailureClass { attempt: u32 },
    #[error("retry success attempt {attempt} unexpectedly has a failure class")]
    UnexpectedFailureClass { attempt: u32 },
    #[error("retry record schema version {actual} is unsupported; expected {expected}")]
    UnsupportedSchema { expected: u32, actual: u32 },
    #[error("malformed retry record on line {line}: {source}")]
    MalformedRecord {
        line: u64,
        source: serde_json::Error,
    },
    #[error("retry evidence line number does not fit the stable u64 record format")]
    LineNumberOverflow,
    #[error("unsupported flake budget mode: {0}")]
    UnsupportedBudgetMode(String),
    #[error("retry evidence I/O failed: {0}")]
    Io(#[from] io::Error),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlakeBudgetMode {
    Advisory,
    Enforcing,
}

impl FromStr for FlakeBudgetMode {
    type Err = RetryEvidenceError;

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "advisory" => Ok(Self::Advisory),
            "enforcing" => Ok(Self::Enforcing),
            other => Err(RetryEvidenceError::UnsupportedBudgetMode(other.to_owned())),
        }
    }
}

impl FlakeBudgetMode {
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "the matched enum is a closed internal protocol domain with positive and negative fixture coverage"))]
    const fn as_str(self) -> &'static str {
        match self {
            Self::Advisory => "advisory",
            Self::Enforcing => "enforcing",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FlakeBudget {
    pub mode: FlakeBudgetMode,
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::numeric_units, reason = "the stable retry-evidence field counts retry passes rather than a physical quantity"))]
    pub retry_pass_limit: u32,
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::numeric_units, reason = "the stable retry-evidence field counts retry failures rather than a physical quantity"))]
    pub retry_failure_limit: u32,
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::numeric_units, reason = "the stable retry-evidence field counts timeout events rather than a duration"))]
    pub timeout_limit: u32,
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::numeric_units, reason = "the stable retry-evidence field counts panic events rather than a physical quantity"))]
    pub panic_limit: u32,
}

impl FlakeBudget {
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::numeric_units, reason = "constructor parameters preserve stable retry-evidence field names and each u32 value is an event count"))]
    pub const fn new(
        mode: FlakeBudgetMode,
        retry_pass_limit: u32,
        retry_failure_limit: u32,
        timeout_limit: u32,
        panic_limit: u32,
    ) -> Self {
        Self {
            mode,
            retry_pass_limit,
            retry_failure_limit,
            timeout_limit,
            panic_limit,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FlakeSummary {
    pub total_records: u32,
    pub total_tests: u32,
    pub first_pass_tests: u32,
    pub retry_pass_tests: u32,
    pub retry_failure_tests: u32,
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::numeric_units, reason = "the stable retry-evidence field counts timeout failures rather than a duration"))]
    pub timeout_failures: u32,
    pub error_failures: u32,
    pub panic_failures: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FailureClassSummary {
    pub failure_class: RetryFailureClass,
    pub count: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TestFlakeSummary {
    pub test_name: String,
    pub final_status: RetryFinalStatus,
    pub attempts: u32,
    pub failed_attempts: u32,
    pub failure_classes: Vec<FailureClassSummary>,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BudgetViolation {
    pub metric: String,
    pub observed: u32,
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::numeric_units, reason = "the stable retry-evidence field stores a generic event-count ceiling whose metric supplies its meaning"))]
    pub limit: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BudgetEvaluation {
    pub mode: FlakeBudgetMode,
    pub gate_pass: bool,
    pub violations: Vec<BudgetViolation>,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FlakeReport {
    pub summary: FlakeSummary,
    pub tests: Vec<TestFlakeSummary>,
    pub failure_classes: Vec<FailureClassSummary>,
    pub budget: BudgetEvaluation,
}

pub fn build_retry_records(
    test_name: &str,
    max_attempts: u32,
    attempts: &[RetryAttemptFact],
) -> Result<Vec<RetryRecord>, RetryEvidenceError> {
    validate_attempt_facts(test_name, max_attempts, attempts)?;
    let final_status = final_status_for_attempts(attempts)?;
    Ok(attempts
        .iter()
        .copied()
        .map(|attempt| RetryRecord::from_attempt(test_name, max_attempts, final_status, attempt))
        .collect())
}
