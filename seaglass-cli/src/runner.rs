#![allow(clippy::module_name_repetitions)]
#![allow(dead_code, unused_imports)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

#[path = "runner/app.rs"]
mod app;
mod cli;
#[path = "runner/report.rs"]
mod report;

type Error = crate::cli::errors::Error;
type Artifact = crate::cli::shell::audit::Artifact;
type Finalization = crate::cli::shell::finalization::FinalizationFacts;
type RunResult = seaglass_runtime::RuntimeExecutionResult;
type FailureResult<T> = std::result::Result<T, Failure>;

#[derive(Debug)]
struct Failure {
    error: Box<Error>,
    receipt: Option<Artifact>,
    receipt_unavailable_reason: &'static str,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self {
            error: Box::new(error),
            receipt: None,
            receipt_unavailable_reason: "execution did not reach core receipt boundary",
        }
    }
}

fn main() {
    debug_assert!(report::SCHEMA_VERSION > 0);
    debug_assert!(!report::STDOUT_DESTINATION.is_empty());

    let matches = app::create().get_matches();

    let status_output_path = matches.get_one::<String>("report-json").cloned();
    let receipt_path = matches.get_one::<String>("audit-receipt").cloned();
    let report_destination = report_destination_or_exit(status_output_path.as_deref());
    let receipt_destination = receipt_destination_or_exit(receipt_path.as_deref());
    let should_log_to_stderr = report_destination.should_log_to_stderr();

    match run_pipeline(&matches) {
        Ok(result) => handle_success(
            result,
            &matches,
            report_destination.as_path(),
            receipt_destination,
            should_log_to_stderr,
        ),
        Err(error) => handle_failure(
            error,
            report_destination.as_path(),
            receipt_destination,
            should_log_to_stderr,
        ),
    }
}

fn handle_success(
    result: RunResult,
    matches: &clap::ArgMatches,
    status_output_path: Option<&str>,
    receipt_path: Option<&str>,
    should_log_to_stderr: bool,
) -> ! {
    debug_assert!(status_output_path.is_none_or(|path| !path.is_empty()));
    debug_assert!(receipt_path.is_none_or(|path| !path.is_empty()));

    let receipt = Artifact::Success(Box::new(result.receipt.clone()));
    let receipt_write = crate::cli::shell::audit::write_if_requested(receipt_path, &receipt);
    let report_write = status_output_path.map(|path| {
        let receipt_json = crate::cli::shell::audit::report_json(
            &receipt,
            receipt_path,
            receipt_write
                .as_ref()
                .and_then(|result| result.as_ref().err()),
        );
        let val = report::success(&result, matches, receipt_json);
        report::write(path, &val, should_log_to_stderr)
    });
    let decision = finalization_decision(Finalization {
        completion: crate::cli::shell::finalization::CompletionStatus::Success,
        primary_exit_code: crate::cli::shell::finalization::SUCCESS_EXIT_CODE,
        receipt: crate::cli::shell::finalization::ReceiptAvailability::Available,
        receipt_write: crate::cli::shell::finalization::WriteState::from_result(
            receipt_write.as_ref(),
        ),
        report_write: crate::cli::shell::finalization::WriteState::from_result(
            report_write.as_ref(),
        ),
    });

    match decision.reason {
        crate::cli::shell::finalization::ExitReason::Success => {
            std::process::exit(decision.exit_code);
        }
        crate::cli::shell::finalization::ExitReason::ReportWriteFailure => {
            let report_err = write_error(&report_write, "report write failed");
            eprintln!("Error: {report_err}");
            std::process::exit(decision.exit_code);
        }
        crate::cli::shell::finalization::ExitReason::ReceiptWriteFailure => {
            let receipt_err = write_error(&receipt_write, "receipt write failed");
            eprintln!("Error: {receipt_err}");
            std::process::exit(decision.exit_code);
        }
        crate::cli::shell::finalization::ExitReason::PrimaryFailure => {
            unreachable!("success finalization cannot select primary failure")
        }
    }
}

fn handle_failure(
    failure: Failure,
    status_output_path: Option<&str>,
    receipt_path: Option<&str>,
    should_log_to_stderr: bool,
) -> ! {
    debug_assert!(status_output_path.is_none_or(|path| !path.is_empty()));
    debug_assert!(!failure.receipt_unavailable_reason.is_empty());

    let receipt_write = failure
        .receipt
        .as_ref()
        .and_then(|receipt| crate::cli::shell::audit::write_if_requested(receipt_path, receipt));
    let validation_counts = failure
        .receipt
        .as_ref()
        .map(crate::cli::shell::audit::Artifact::validation_counts);
    let report_write = status_output_path.map(|path| {
        let receipt_json = match failure.receipt.as_ref() {
            Some(receipt) => crate::cli::shell::audit::report_json(
                receipt,
                receipt_path,
                receipt_write
                    .as_ref()
                    .and_then(|result| result.as_ref().err()),
            ),
            None => crate::cli::shell::audit::unavailable_report_json(
                failure.receipt_unavailable_reason,
            ),
        };
        let val = report::failure(&failure.error, receipt_json, validation_counts);
        report::write(path, &val, should_log_to_stderr)
    });
    if let Some(Err(report_err)) = &report_write {
        eprintln!("Failed to write error report: {report_err}");
    }
    if !should_log_to_stderr {
        eprintln!("Error: {}", failure.error);
    }

    let receipt = if failure.receipt.is_some() {
        crate::cli::shell::finalization::ReceiptAvailability::Available
    } else {
        crate::cli::shell::finalization::ReceiptAvailability::Unavailable
    };
    let decision = finalization_decision(Finalization {
        completion: crate::cli::shell::finalization::CompletionStatus::Failure,
        primary_exit_code: crate::cli::errors::handling::determine_exit_code(&failure.error),
        receipt,
        receipt_write: crate::cli::shell::finalization::WriteState::from_result(
            receipt_write.as_ref(),
        ),
        report_write: crate::cli::shell::finalization::WriteState::from_result(
            report_write.as_ref(),
        ),
    });

    match decision.reason {
        crate::cli::shell::finalization::ExitReason::PrimaryFailure => {
            std::process::exit(decision.exit_code);
        }
        crate::cli::shell::finalization::ExitReason::ReceiptWriteFailure => {
            let receipt_err = write_error(&receipt_write, "receipt write failed");
            eprintln!("Failed to write audit receipt: {receipt_err}");
            std::process::exit(decision.exit_code);
        }
        crate::cli::shell::finalization::ExitReason::Success
        | crate::cli::shell::finalization::ExitReason::ReportWriteFailure => {
            unreachable!("failure finalization cannot select success or report-write exit")
        }
    }
}

fn report_destination_or_exit(
    path: Option<&str>,
) -> crate::cli::shell::finalization::ReportDestination<'_> {
    crate::cli::shell::finalization::ReportDestination::from_optional(path)
        .unwrap_or_else(exit_startup_error)
}

fn receipt_destination_or_exit(path: Option<&str>) -> Option<&str> {
    crate::cli::shell::finalization::receipt_destination(path).unwrap_or_else(exit_startup_error)
}

fn finalization_decision(facts: Finalization) -> crate::cli::shell::finalization::ExitDecision {
    crate::cli::shell::finalization::classify_exit(facts).unwrap_or_else(exit_startup_error)
}

fn exit_startup_error<T>(error: Error) -> T {
    eprintln!("Error: {error}");
    std::process::exit(crate::cli::errors::handling::determine_exit_code(&error));
}

fn write_error<'a>(result: &'a Option<std::result::Result<(), Error>>, context: &str) -> &'a Error {
    result
        .as_ref()
        .and_then(|result| result.as_ref().err())
        .expect(context)
}

fn run_pipeline(matches: &clap::ArgMatches) -> FailureResult<RunResult> {
    let request = crate::cli::shell::runtime::ExecutionRequest::from_matches(matches)
        .map_err(Failure::from)?;
    request.options.log_warnings();

    let prepared =
        seaglass_runtime::prepare_file_runtime_request(request.into_file_runtime_request())
            .map_err(map_runtime_failure)?;
    debug_assert_eq!(
        prepared.options.allow_output_overwrite,
        matches.get_flag("overwrite"),
        "prepared runtime request must retain explicit overwrite authority"
    );

    let output_path = prepared.pipeline.io.output_file.clone();

    let result = seaglass_runtime::execute_prepared_file(prepared).map_err(map_runtime_failure)?;

    if !executor_publishes_configured_output(output_path.as_deref()) {
        save_output_data(&result, output_path.as_deref()).map_err(|error| Failure {
            error: Box::new(error),
            receipt: None,
            receipt_unavailable_reason:
                "output write failed after core execution; success receipt was withheld",
        })?;
    }

    Ok(result)
}

fn executor_publishes_configured_output(output_path: Option<&str>) -> bool {
    output_path.is_some_and(|path| !path.trim().is_empty())
}

fn save_output_data(
    result: &RunResult,
    output_path: Option<&str>,
) -> std::result::Result<(), Error> {
    let Some(output_path) = output_path else {
        return Ok(());
    };

    let pipeline = seaglass_types::pipeline::Pipeline::from_durable_spec(&result.pipeline);
    seaglass_runtime::save_runtime_table_output(&result.output, &pipeline).map_err(|error| {
        Error::OutputWrite {
            path: std::path::PathBuf::from(output_path),
            source: Box::new(error),
        }
    })
}

fn map_runtime_error(error: seaglass_runtime::RuntimeError) -> Error {
    match error {
        seaglass_runtime::RuntimeError::ExecutionFailed { backend, reason }
        | seaglass_runtime::RuntimeError::ExecutionFailedWithReceipt {
            backend, reason, ..
        } => Error::ExecutionFailure {
            node_id: backend.to_string(),
            reason,
        },
        seaglass_runtime::RuntimeError::PipelineRead { path, source } => {
            Error::pipeline_load(path, source)
        }
        seaglass_runtime::RuntimeError::PipelineValidation { reason }
        | seaglass_runtime::RuntimeError::PipelineValidationWithReceipt { reason, .. } => {
            Error::PipelineValidation { details: reason }
        }
        other => Error::PipelineConfig {
            reason: other.to_string(),
        },
    }
}

fn map_runtime_failure(error: seaglass_runtime::RuntimeError) -> Failure {
    match error {
        seaglass_runtime::RuntimeError::ExecutionFailedWithReceipt {
            backend,
            reason,
            receipt,
        } => Failure {
            error: Box::new(Error::ExecutionFailure {
                node_id: backend.to_string(),
                reason,
            }),
            receipt: Some(Artifact::Failure(receipt)),
            receipt_unavailable_reason: "execution did not reach core receipt boundary",
        },
        seaglass_runtime::RuntimeError::PipelineValidationWithReceipt { reason, receipt } => {
            Failure {
                error: Box::new(Error::PipelineValidation { details: reason }),
                receipt: Some(Artifact::Failure(receipt)),
                receipt_unavailable_reason: "execution did not reach core receipt boundary",
            }
        }
        other => Failure {
            error: Box::new(map_runtime_error(other)),
            receipt: None,
            receipt_unavailable_reason: "execution did not reach core receipt boundary",
        },
    }
}

#[cfg(test)]
mod tests {
    const OUTPUT_PATH: &str = "output.csv";
    const BLANK_OUTPUT_PATH: &str = "   ";

    #[test]
    fn configured_output_is_published_by_executor() {
        assert!(super::executor_publishes_configured_output(Some(
            OUTPUT_PATH
        )));
    }

    #[test]
    fn missing_output_is_not_executor_published() {
        assert!(!super::executor_publishes_configured_output(None));
    }

    #[test]
    fn blank_output_is_not_executor_published() {
        assert!(!super::executor_publishes_configured_output(Some(
            BLANK_OUTPUT_PATH
        )));
    }
}
