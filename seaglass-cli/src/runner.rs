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

use crate::cli::shell::destinations::{
    admit_requested_files, from_arguments, reject_stdio_paths, FileArgument, RequestedFile,
};

type Error = crate::cli::errors::Error;
type Artifact = crate::cli::shell::audit::Artifact;
type Finalization = crate::cli::shell::finalization::FinalizationFacts;
type RunResult = seaglass_runtime::RuntimeExecutionResult;
type FailureResult<T> = std::result::Result<T, Failure>;

const PIPELINE_INPUT_LABEL: &str = "the pipeline input file";
const PIPELINE_OUTPUT_LABEL: &str = "the pipeline output file";
const REPORT_JSON_LABEL: &str = "--report-json";
const REPORT_JSON_ID: &str = "report-json";
/// Files a headless run names on its command line: the ones it publishes and the
/// ones it reads and must not replace.
const RUNNER_FILE_ARGUMENTS: [FileArgument; 5] = [
    FileArgument::gated_output("output", "--output"),
    FileArgument::artifact(REPORT_JSON_ID, REPORT_JSON_LABEL),
    FileArgument::artifact("audit-receipt", "--audit-receipt"),
    FileArgument::protected_source("input", "the --input file"),
    FileArgument::protected_definition("pipeline", "the --pipeline file"),
];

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
    debug_assert_ne!(report::STDOUT_DESTINATION, "");

    // The runner has no operator log controls, but loader/executor warnings (duplicate CSV
    // headers, header-only inputs, validation execution errors) must still reach stderr.
    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .with_ansi(false)
        .with_target(false)
        .without_time()
        .with_writer(std::io::stderr)
        .try_init();

    let matches = crate::cli::app::parse_or_exit(app::create());
    if let Some(flag) = cli_only_flag_used(&matches) {
        exit_startup_error::<()>(Error::InvalidArguments {
            message: format!(
                "{flag} is only supported by seaglass-cli; the runner writes the pipeline output and its --report-json"
            ),
        });
    }
    if let Some(message) = unsupported_flag_used(&matches) {
        exit_startup_error::<()>(Error::InvalidArguments {
            message: message.to_string(),
        });
    }

    let status_output_path = matches.get_one::<String>("report-json").cloned();
    let receipt_path = matches.get_one::<String>("audit-receipt").cloned();
    let report_destination = report_destination_or_exit(status_output_path.as_deref());
    let receipt_destination = receipt_destination_or_exit(receipt_path.as_deref());
    if let Some(details) = matches
        .get_one::<String>("output")
        .and_then(|output| crate::cli::commands::validate::output_parent_violation(output))
    {
        exit_startup_error::<()>(Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Execution,
            reason: Error::operator_failure_reason(details),
        });
    }
    admit_distinct_artifacts(&matches, None).unwrap_or_else(exit_startup_error);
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
            let message = crate::cli::errors::handling::escape_error_message(
                &crate::cli::errors::handling::display_message(report_err),
            );
            eprintln!("Error: {message}");
            std::process::exit(decision.exit_code);
        }
        crate::cli::shell::finalization::ExitReason::ReceiptWriteFailure => {
            let receipt_err = write_error(&receipt_write, "receipt write failed");
            let message = crate::cli::errors::handling::escape_error_message(
                &crate::cli::errors::handling::display_message(receipt_err),
            );
            eprintln!("Error: {message}");
            std::process::exit(decision.exit_code);
        }
        crate::cli::shell::finalization::ExitReason::PrimaryFailure => {
            unreachable!("success finalization cannot select primary failure")
        }
    }
}

fn write_failure_status_report(
    failure: &Failure,
    status_output_path: Option<&str>,
    receipt_path: Option<&str>,
    receipt_write: &Option<std::result::Result<(), Error>>,
    should_log_to_stderr: bool,
) -> Option<std::result::Result<(), Error>> {
    debug_assert_ne!(failure.receipt_unavailable_reason, "");
    let validation_counts = failure.receipt.as_ref().map(|receipt| {
        let (errors, warnings) = receipt.validation_counts();
        report::FailureValidationCounts {
            errors,
            warnings,
            details_truncated: receipt.validation_details_truncated(),
        }
    });
    let provider_sources = failure
        .receipt
        .as_ref()
        .map(Artifact::provider_sources)
        .unwrap_or(&[]);
    let provider_transforms = failure
        .receipt
        .as_ref()
        .map(Artifact::provider_transforms)
        .unwrap_or(&[]);
    let provider_sinks = failure
        .receipt
        .as_ref()
        .map(Artifact::provider_sinks)
        .unwrap_or(&[]);
    debug_assert!(status_output_path.is_none_or(|path| !path.is_empty()));
    status_output_path.map(|path| {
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
        let val = report::failure(
            &failure.error,
            receipt_json,
            validation_counts,
            report::FailureProviderReceipts {
                sources: provider_sources,
                transforms: provider_transforms,
                sinks: provider_sinks,
            },
        );
        report::write(path, &val, should_log_to_stderr)
    })
}

fn handle_failure(
    failure: Failure,
    status_output_path: Option<&str>,
    receipt_path: Option<&str>,
    should_log_to_stderr: bool,
) -> ! {
    debug_assert!(status_output_path.is_none_or(|path| !path.is_empty()));
    debug_assert_ne!(failure.receipt_unavailable_reason, "");

    let receipt_write = failure
        .receipt
        .as_ref()
        .and_then(|receipt| crate::cli::shell::audit::write_if_requested(receipt_path, receipt));
    let report_write = write_failure_status_report(
        &failure,
        status_output_path,
        receipt_path,
        &receipt_write,
        should_log_to_stderr,
    );
    if let Some(Err(report_err)) = &report_write {
        let message = crate::cli::errors::handling::escape_error_message(
            &crate::cli::errors::handling::display_message(report_err),
        );
        eprintln!("Failed to write error report: {message}");
    }
    if !should_log_to_stderr {
        let message = crate::cli::errors::handling::escape_error_message(
            &crate::cli::errors::handling::display_message(failure.error.as_ref()),
        );
        eprintln!("Error: {message}");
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
            let message = crate::cli::errors::handling::escape_error_message(
                &crate::cli::errors::handling::display_message(receipt_err),
            );
            eprintln!("Failed to write audit receipt: {message}");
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
    let message = crate::cli::errors::handling::escape_error_message(
        &crate::cli::errors::handling::display_message(&error),
    );
    eprintln!("Error: {message}");
    std::process::exit(crate::cli::errors::handling::determine_exit_code(&error));
}

/// Imperative shell: refuse a run whose published files would overwrite each other
/// or a file it reads.
///
/// `declared_io` is the loaded pipeline's effective input and output. Its inputs
/// are protected, and its output is compared only when `--output` is absent,
/// because `--output` replaces it.
fn admit_distinct_artifacts(
    matches: &clap::ArgMatches,
    declared_io: Option<&seaglass_kernel::pipeline::IoConfig>,
) -> std::result::Result<(), Error> {
    debug_assert_ne!(RUNNER_FILE_ARGUMENTS.len(), 0);
    // `--report-json -` writes stdout; every other file flag takes a real path.
    let file_arguments: Vec<FileArgument> = RUNNER_FILE_ARGUMENTS
        .iter()
        .copied()
        .filter(|argument| argument.id != REPORT_JSON_ID)
        .collect();
    debug_assert!(file_arguments.len() < RUNNER_FILE_ARGUMENTS.len());
    reject_stdio_paths(matches, &file_arguments)?;
    let mut files = from_arguments(matches, &RUNNER_FILE_ARGUMENTS);
    // `--report-json -` writes stdout, so it names no file entry.
    files.retain(|file| {
        file.label != REPORT_JSON_LABEL
            || file.path
                != std::path::Path::new(crate::cli::shell::finalization::STDOUT_DESTINATION)
    });
    if let Some(io) = declared_io {
        files.extend(io.input_files().iter().map(|path| {
            RequestedFile::protected_source(PIPELINE_INPUT_LABEL, std::path::Path::new(path))
        }));
        if matches.get_one::<String>("output").is_none() {
            if let Some(path) = io.output_file().filter(|path| !path.trim().is_empty()) {
                files.push(RequestedFile::gated_output(
                    PIPELINE_OUTPUT_LABEL,
                    std::path::Path::new(path),
                ));
            }
        }
    }
    admit_requested_files(&files)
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
    // The runner documents exit 2 for a missing pipeline; a load failure would
    // otherwise surface as a configuration error (exit 3).
    if !request.pipeline_path.is_file() {
        return Err(Failure::from(Error::InputFileNotFound {
            path: request.pipeline_path.clone(),
        }));
    }
    // The runner has no logging flags; report option warnings on stderr where the operator
    // can see them, independent of the warning-level tracing subscriber.
    for warning in &request.options.warnings {
        eprintln!(
            "Warning: {}",
            crate::cli::results::console::escape_control_chars(warning)
        );
    }
    if let Some(warning) =
        crate::cli::pipeline::logging::ignored_json_keys_warning(&request.pipeline_path)
    {
        eprintln!(
            "Warning: {}",
            crate::cli::results::console::escape_control_chars(&warning)
        );
    }
    // The host capability is supplied only by --provider-root, never by a pipeline spec.
    let mut prepared =
        seaglass_runtime::prepare_file_runtime_request(request.into_file_runtime_request())
            .map_err(map_runtime_failure)?;
    debug_assert_eq!(
        prepared.options.allow_output_overwrite,
        matches.get_flag("overwrite"),
        "prepared runtime request must retain explicit overwrite authority"
    );
    let pipeline = match seaglass_types::pipeline::Pipeline::from_durable_spec(&prepared.pipeline) {
        Ok(pipeline) => pipeline,
        Err(error) => {
            exit_startup_error::<seaglass_types::pipeline::Pipeline>(Error::PipelineValidation {
                details: format!("pipeline spec could not be converted: {error}"),
            })
        }
    };
    // A static graph mistake is a configuration error, not an execution failure.
    if let Err(error) = seaglass_runtime::executor_compat::validate_node_roles(&pipeline) {
        exit_startup_error::<()>(Error::PipelineValidation {
            details: error.to_string(),
        });
    }
    let violations = crate::cli::commands::validate::contract_violations(&pipeline);
    if let Some(warning) = crate::cli::commands::validate::unchecked_contracts_warning(&violations)
    {
        eprintln!(
            "Warning: {}",
            crate::cli::results::console::escape_control_chars(&warning)
        );
    }
    for warning in crate::cli::pipeline::logging::pipeline_warnings_with_output(
        &pipeline,
        matches.get_one::<String>("output").map(String::as_str),
    ) {
        eprintln!(
            "Warning: {}",
            crate::cli::results::console::escape_control_chars(&warning)
        );
    }
    if let Some(path) = matches.get_one::<String>("pipeline") {
        if let Some(details) = crate::cli::pipeline::logging::export_over_pipeline_violation(
            &pipeline,
            std::path::Path::new(path),
        ) {
            exit_startup_error::<()>(Error::PipelineValidation { details });
        }
    }
    let artifact_paths: Vec<(&str, &str)> = [
        (
            "--report-json",
            matches.get_one::<String>("report-json").map(String::as_str),
        ),
        (
            "--audit-receipt",
            matches
                .get_one::<String>("audit-receipt")
                .map(String::as_str),
        ),
    ]
    .into_iter()
    .filter_map(|(label, path)| path.map(|path| (label, path)))
    .collect();
    if let Some(details) =
        crate::cli::pipeline::logging::export_over_artifact_violation(&pipeline, &artifact_paths)
    {
        exit_startup_error::<()>(Error::PipelineValidation { details });
    }
    let output_file = prepared.pipeline.io.output_file().map(str::to_string);
    crate::cli::pipeline::execution::clear_streaming_overwrite_for_new_output(
        &mut prepared.options,
        output_file.as_deref(),
    );
    // An Export that names the primary output writes that file during execution, so the
    // sink must be allowed to replace the copy this run created. `seaglass-cli` grants
    // this too; without it the runner failed after the export had already published.
    if !crate::cli::pipeline::logging::exports_over_output(&pipeline).is_empty() {
        prepared.options.allow_output_overwrite = true;
    }
    let output_path = match &prepared.pipeline.io.output {
        seaglass_kernel::pipeline::OutputEndpoint::File(path) => Some(path.clone()),
        _ => None,
    };
    if let Some(details) = output_path
        .as_deref()
        .and_then(crate::cli::commands::validate::output_leaf_is_directory)
    {
        exit_startup_error::<()>(Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Execution,
            reason: Error::operator_failure_reason(details),
        });
    }
    if let Some(details) = output_path
        .as_deref()
        .and_then(crate::cli::commands::validate::output_parent_violation)
    {
        exit_startup_error::<()>(Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Execution,
            reason: Error::operator_failure_reason(details),
        });
    }
    // A failure report or receipt would be published to the very files that may
    // collide, so a rejected request exits before any of them are written.
    if let Err(error) = admit_distinct_artifacts(matches, Some(&prepared.pipeline.io)) {
        exit_startup_error::<()>(error);
    }

    let streaming_requested = prepared.options.enable_streaming;
    let result = seaglass_runtime::execute_prepared_file(prepared).map_err(map_runtime_failure)?;
    if let Some(warning) = crate::cli::pipeline::logging::streaming_mode_warning(
        streaming_requested,
        result.metadata.decision_report.plan.streaming_mode.mode,
        &result.metadata.decision_report.plan.streaming_mode.reason,
    ) {
        eprintln!(
            "Warning: {}",
            crate::cli::results::console::escape_control_chars(&warning)
        );
    }

    if matches.get_flag("verbose") {
        print_verbose_plan(&result.metadata.decision_report.plan, streaming_requested);
    }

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

/// Imperative shell: print the plan decisions a batch operator may need.
///
/// `seaglass-run` installs no tracing subscriber, so the CLI's info lines are invisible
/// here; `--verbose` prints the same scheduler/sink/materialization/streaming decisions to
/// stderr.
fn print_verbose_plan(
    plan: &seaglass_runtime::executor_compat::PlanDecision,
    streaming_requested: bool,
) {
    eprintln!(
        "Plan: scheduler={:?} sink={:?} materialization={:?} streaming={:?}",
        plan.scheduler, plan.sink, plan.materialization, plan.streaming_mode.mode
    );
    if let seaglass_runtime::executor_compat::PlanOutcomeDecision::Downgraded { reason } =
        &plan.outcome
    {
        eprintln!("Plan downgraded: {reason}");
    }
    // The runner installs no tracing subscriber, so the CLI's `--enable-streaming did not
    // stream this run` warning is invisible here; name the fallback in `--verbose` output.
    if streaming_requested
        && plan.streaming_mode.mode
            != seaglass_runtime::executor_compat::StreamingModeCode::SourceBounded
    {
        eprintln!("Plan: streaming fallback: {}", plan.streaming_mode.reason);
    }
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

    let pipeline = seaglass_types::pipeline::Pipeline::from_durable_spec(&result.pipeline)
        .map_err(|error| Error::PipelineConfig {
            reason: error.to_string(),
        })?;
    let exported = seaglass_runtime::save_runtime_table_output(&result.output, &pipeline).map_err(
        |error| Error::OutputWrite {
            path: std::path::PathBuf::from(output_path),
            source: Box::new(error),
        },
    )?;
    if let Some(policy) = exported.csv_formula_policy {
        println!("CSV formula policy: {}", policy.as_str());
    }
    Ok(())
}

/// The answer for the first CLI-only flag the invocation names, if any.
fn unsupported_flag_used(matches: &clap::ArgMatches) -> Option<&'static str> {
    app::UNSUPPORTED_FLAGS.iter().find_map(|(name, message)| {
        (matches.value_source(name) == Some(clap::parser::ValueSource::CommandLine))
            .then_some(*message)
    })
}

/// The first `seaglass-cli`-only flag the invocation names, if any.
fn cli_only_flag_used(matches: &clap::ArgMatches) -> Option<String> {
    app::CLI_ONLY_FLAGS.iter().find_map(|name| {
        (matches.value_source(name) == Some(clap::parser::ValueSource::CommandLine))
            .then(|| format!("--{name}"))
    })
}

fn map_runtime_failure(error: seaglass_runtime::RuntimeError) -> Failure {
    match error {
        seaglass_runtime::RuntimeError::ExecutionFailedWithReceipt {
            reason, receipt, ..
        }
        | seaglass_runtime::RuntimeError::ExecutionFailedWithValidationReport {
            reason,
            receipt,
            ..
        } => Failure {
            error: Box::new(Error::ExecutionFailure {
                stage: crate::cli::errors::FailedStage::Execution,
                reason: Error::operator_failure_reason(reason),
            }),
            receipt: Some(Artifact::Failure(receipt)),
            receipt_unavailable_reason: "execution did not reach core receipt boundary",
        },
        seaglass_runtime::RuntimeError::PipelineValidationWithReceipt { reason, receipt } => {
            // A missing input file is a missing-file failure (exit 2), matching
            // the CLI and this binary's documented exit codes.
            let error = match Error::missing_input_path(&reason) {
                Some(path) => Error::InputFileNotFound {
                    path: std::path::PathBuf::from(path),
                },
                None => {
                    // The runtime reason already carries the `Pipeline validation failed:`
                    // prefix (it formats the pipeline load error), and this variant prints one
                    // too: strip it so the run reports the failure once.
                    let details = Error::without_validation_prefix(&reason).to_string();
                    Error::PipelineValidation { details }
                }
            };
            Failure {
                error: Box::new(error),
                receipt: Some(Artifact::Failure(receipt)),
                receipt_unavailable_reason: "execution did not reach core receipt boundary",
            }
        }
        other => Failure {
            error: Box::new(crate::cli::pipeline::execution::map_runtime_error(other)),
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
