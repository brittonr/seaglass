//! Deterministic CLI/headless finalization decisions.
//!
//! Functional core: validates artifact destinations and maps explicit write facts
//! into exit decisions. Shells own filesystem writes, JSON rendering, stderr, and
//! `std::process::exit`.
#![allow(
    dead_code,
    reason = "seaglass-cli and seaglass-run compile this shared module separately and use different finalization subsets"
)]

use crate::cli::errors::{handling::determine_exit_code, Error};

pub const SUCCESS_EXIT_CODE: i32 = 0;
pub const STDOUT_DESTINATION: &str = "-";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportDestination<'a> {
    None,
    Stdout,
    File(&'a str),
}

impl<'a> ReportDestination<'a> {
    pub fn from_optional(path: Option<&'a str>) -> Result<Self, Error> {
        let Some(path) = path else {
            return Ok(Self::None);
        };
        let path = non_empty_destination("report-json", path)?;
        if path == STDOUT_DESTINATION {
            return Ok(Self::Stdout);
        }
        Ok(Self::File(path))
    }

    pub fn as_path(self) -> Option<&'a str> {
        match self {
            Self::None => None,
            Self::Stdout => Some(STDOUT_DESTINATION),
            Self::File(path) => Some(path),
        }
    }

    pub fn should_log_to_stderr(self) -> bool {
        self == Self::Stdout
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiptAvailability {
    Available,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionStatus {
    Success,
    Failure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteState {
    NotRequested,
    Succeeded,
    Failed { exit_code: i32 },
}

impl WriteState {
    pub fn from_result(result: Option<&std::result::Result<(), Error>>) -> Self {
        match result {
            None => Self::NotRequested,
            Some(Ok(())) => Self::Succeeded,
            Some(Err(error)) => Self::Failed {
                exit_code: determine_exit_code(error),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FinalizationFacts {
    pub completion: CompletionStatus,
    pub primary_exit_code: i32,
    pub receipt: ReceiptAvailability,
    pub receipt_write: WriteState,
    pub report_write: WriteState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitReason {
    Success,
    PrimaryFailure,
    ReceiptWriteFailure,
    ReportWriteFailure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitDecision {
    pub exit_code: i32,
    pub reason: ExitReason,
}

pub fn receipt_destination(path: Option<&str>) -> Result<Option<&str>, Error> {
    path.map(|path| non_empty_destination("audit-receipt", path))
        .transpose()
}

pub fn classify_exit(facts: FinalizationFacts) -> Result<ExitDecision, Error> {
    validate_facts(facts)?;

    match facts.completion {
        CompletionStatus::Success => classify_success(facts),
        CompletionStatus::Failure => classify_failure(facts),
    }
}

fn classify_success(facts: FinalizationFacts) -> Result<ExitDecision, Error> {
    if let WriteState::Failed { exit_code } = facts.report_write {
        return Ok(ExitDecision {
            exit_code,
            reason: ExitReason::ReportWriteFailure,
        });
    }
    if let WriteState::Failed { exit_code } = facts.receipt_write {
        return Ok(ExitDecision {
            exit_code,
            reason: ExitReason::ReceiptWriteFailure,
        });
    }
    Ok(ExitDecision {
        exit_code: SUCCESS_EXIT_CODE,
        reason: ExitReason::Success,
    })
}

fn classify_failure(facts: FinalizationFacts) -> Result<ExitDecision, Error> {
    if let WriteState::Failed { exit_code } = facts.receipt_write {
        return Ok(ExitDecision {
            exit_code,
            reason: ExitReason::ReceiptWriteFailure,
        });
    }
    Ok(ExitDecision {
        exit_code: facts.primary_exit_code,
        reason: ExitReason::PrimaryFailure,
    })
}

fn validate_facts(facts: FinalizationFacts) -> Result<(), Error> {
    match facts.completion {
        CompletionStatus::Success => validate_success_facts(facts),
        CompletionStatus::Failure => validate_failure_facts(facts),
    }?;
    validate_write_state("receipt", facts.receipt_write)?;
    validate_write_state("report", facts.report_write)?;
    Ok(())
}

fn validate_success_facts(facts: FinalizationFacts) -> Result<(), Error> {
    if facts.primary_exit_code != SUCCESS_EXIT_CODE {
        return Err(invalid_finalization(
            "success cannot carry a nonzero primary exit code",
        ));
    }
    if facts.receipt != ReceiptAvailability::Available {
        return Err(invalid_finalization(
            "success requires an available execution receipt",
        ));
    }
    Ok(())
}

fn validate_failure_facts(facts: FinalizationFacts) -> Result<(), Error> {
    if facts.primary_exit_code == SUCCESS_EXIT_CODE {
        return Err(invalid_finalization(
            "failure requires a nonzero primary exit code",
        ));
    }
    Ok(())
}

fn validate_write_state(label: &str, state: WriteState) -> Result<(), Error> {
    if let WriteState::Failed { exit_code } = state {
        if exit_code == SUCCESS_EXIT_CODE {
            return Err(invalid_finalization(format!(
                "{label} write failure requires a nonzero exit code"
            )));
        }
    }
    Ok(())
}

fn non_empty_destination<'a>(label: &str, path: &'a str) -> Result<&'a str, Error> {
    if path.trim().is_empty() {
        return Err(invalid_finalization(format!(
            "{label} destination must not be empty"
        )));
    }
    Ok(path)
}

fn invalid_finalization(message: impl Into<String>) -> Error {
    Error::InvalidArguments {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT_PATH: &str = "report.json";
    const RECEIPT_PATH: &str = "receipt.json";
    const NODE_ID: &str = "node";
    const RUNTIME_REASON: &str = "runtime failed";
    const VALIDATION_DETAILS: &str = "invalid pipeline";
    const OUTPUT_PATH: &str = "out.csv";

    fn runtime_exit_code() -> i32 {
        determine_exit_code(&Error::ExecutionFailure {
            node_id: NODE_ID.to_string(),
            reason: RUNTIME_REASON.to_string(),
        })
    }

    fn validation_exit_code() -> i32 {
        determine_exit_code(&Error::PipelineValidation {
            details: VALIDATION_DETAILS.to_string(),
        })
    }

    fn output_exit_code() -> i32 {
        determine_exit_code(&Error::OutputWrite {
            path: std::path::PathBuf::from(OUTPUT_PATH),
            source: Box::new(std::io::Error::other("write failed")),
        })
    }

    fn output_error() -> Error {
        Error::OutputWrite {
            path: std::path::PathBuf::from(OUTPUT_PATH),
            source: Box::new(std::io::Error::other("write failed")),
        }
    }

    #[test]
    fn report_destination_classifies_stdout_and_files() {
        assert_eq!(
            ReportDestination::from_optional(None).unwrap(),
            ReportDestination::None
        );
        assert_eq!(
            ReportDestination::from_optional(Some(STDOUT_DESTINATION)).unwrap(),
            ReportDestination::Stdout
        );
        assert_eq!(
            ReportDestination::from_optional(Some(REPORT_PATH)).unwrap(),
            ReportDestination::File(REPORT_PATH)
        );
        assert!(ReportDestination::Stdout.should_log_to_stderr());
    }

    #[test]
    fn receipt_destination_rejects_empty_paths() {
        let error = receipt_destination(Some(" ")).expect_err("blank receipt path is invalid");
        assert!(matches!(error, Error::InvalidArguments { .. }));
        assert_eq!(
            receipt_destination(Some(RECEIPT_PATH)).unwrap(),
            Some(RECEIPT_PATH)
        );
    }

    #[test]
    fn success_with_completed_writes_exits_zero() {
        let decision = classify_exit(FinalizationFacts {
            completion: CompletionStatus::Success,
            primary_exit_code: SUCCESS_EXIT_CODE,
            receipt: ReceiptAvailability::Available,
            receipt_write: WriteState::Succeeded,
            report_write: WriteState::Succeeded,
        })
        .expect("valid success facts");

        assert_eq!(
            decision,
            ExitDecision {
                exit_code: SUCCESS_EXIT_CODE,
                reason: ExitReason::Success,
            }
        );
    }

    #[test]
    fn runtime_failure_uses_primary_exit_code() {
        let primary_exit_code = runtime_exit_code();
        let decision = classify_exit(FinalizationFacts {
            completion: CompletionStatus::Failure,
            primary_exit_code,
            receipt: ReceiptAvailability::Available,
            receipt_write: WriteState::NotRequested,
            report_write: WriteState::NotRequested,
        })
        .expect("valid runtime failure facts");

        assert_eq!(
            decision,
            ExitDecision {
                exit_code: primary_exit_code,
                reason: ExitReason::PrimaryFailure,
            }
        );
    }

    #[test]
    fn validation_failure_uses_config_exit_code() {
        let primary_exit_code = validation_exit_code();
        let decision = classify_exit(FinalizationFacts {
            completion: CompletionStatus::Failure,
            primary_exit_code,
            receipt: ReceiptAvailability::Available,
            receipt_write: WriteState::NotRequested,
            report_write: WriteState::NotRequested,
        })
        .expect("valid validation failure facts");

        assert_eq!(decision.exit_code, primary_exit_code);
        assert_eq!(decision.reason, ExitReason::PrimaryFailure);
    }

    #[test]
    fn missing_receipt_failure_still_uses_primary_exit_code() {
        let primary_exit_code = runtime_exit_code();
        let decision = classify_exit(FinalizationFacts {
            completion: CompletionStatus::Failure,
            primary_exit_code,
            receipt: ReceiptAvailability::Unavailable,
            receipt_write: WriteState::NotRequested,
            report_write: WriteState::Succeeded,
        })
        .expect("valid no-receipt failure facts");

        assert_eq!(decision.exit_code, primary_exit_code);
        assert_eq!(decision.reason, ExitReason::PrimaryFailure);
    }

    #[test]
    fn receipt_write_failure_overrides_success_exit() {
        let exit_code = output_exit_code();
        let decision = classify_exit(FinalizationFacts {
            completion: CompletionStatus::Success,
            primary_exit_code: SUCCESS_EXIT_CODE,
            receipt: ReceiptAvailability::Available,
            receipt_write: WriteState::Failed { exit_code },
            report_write: WriteState::NotRequested,
        })
        .expect("valid receipt write failure facts");

        assert_eq!(decision.exit_code, exit_code);
        assert_eq!(decision.reason, ExitReason::ReceiptWriteFailure);
    }

    #[test]
    fn report_write_failure_overrides_success_before_receipt_write_failure() {
        let exit_code = output_exit_code();
        let decision = classify_exit(FinalizationFacts {
            completion: CompletionStatus::Success,
            primary_exit_code: SUCCESS_EXIT_CODE,
            receipt: ReceiptAvailability::Available,
            receipt_write: WriteState::Failed { exit_code },
            report_write: WriteState::Failed { exit_code },
        })
        .expect("valid report write failure facts");

        assert_eq!(decision.exit_code, exit_code);
        assert_eq!(decision.reason, ExitReason::ReportWriteFailure);
    }

    #[test]
    fn output_writer_failure_without_receipt_exits_as_primary_failure() {
        let primary_exit_code = output_exit_code();
        let decision = classify_exit(FinalizationFacts {
            completion: CompletionStatus::Failure,
            primary_exit_code,
            receipt: ReceiptAvailability::Unavailable,
            receipt_write: WriteState::NotRequested,
            report_write: WriteState::NotRequested,
        })
        .expect("valid output failure facts");

        assert_eq!(decision.exit_code, primary_exit_code);
        assert_eq!(decision.reason, ExitReason::PrimaryFailure);
    }

    #[test]
    fn write_state_maps_failed_error_to_exit_code() {
        let result = Err(output_error());
        assert_eq!(
            WriteState::from_result(Some(&result)),
            WriteState::Failed {
                exit_code: output_exit_code(),
            }
        );
    }

    #[test]
    fn invalid_success_without_receipt_is_rejected() {
        let error = classify_exit(FinalizationFacts {
            completion: CompletionStatus::Success,
            primary_exit_code: SUCCESS_EXIT_CODE,
            receipt: ReceiptAvailability::Unavailable,
            receipt_write: WriteState::NotRequested,
            report_write: WriteState::NotRequested,
        })
        .expect_err("success without receipt is invalid");

        assert!(matches!(error, Error::InvalidArguments { .. }));
    }

    #[test]
    fn invalid_report_destination_is_rejected() {
        let error = ReportDestination::from_optional(Some(""))
            .expect_err("empty report destination is invalid");

        assert!(matches!(error, Error::InvalidArguments { .. }));
    }
}
