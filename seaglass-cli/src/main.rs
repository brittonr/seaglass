#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Seaglass CLI - Command-line interface for data transformation pipelines
//!
//! # Exit Codes
//!
//! The CLI uses consistent exit codes to indicate different types of failures:
//!
//! - `0`: Success - Pipeline executed successfully
//! - `1`: General error - I/O errors, serialization failures, or other unexpected issues
//! - `2`: Missing file error - Pipeline file or input data file not found
//! - `3`: Invalid configuration/syntax error - TOML parsing errors, validation failures, or invalid arguments
//! - `4`: Execution/runtime error - Transformation failures, memory budget exceeded, or type inference failures
//!
//! These exit codes can be used in shell scripts and automation tools to handle different
//! error conditions appropriately.

mod cli;

use crate::cli::shell::destinations::{
    admit_requested_files, from_arguments, reject_stdio_paths, FileArgument, RequestedFile,
};

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

const PIPELINE_INPUT_LABEL: &str = "the pipeline input file";
const PIPELINE_OUTPUT_LABEL: &str = "the pipeline output file";
/// Files a pipeline run names on its command line: the ones it publishes and the
/// ones it reads and must not replace.
const RUN_FILE_ARGUMENTS: [FileArgument; 8] = [
    FileArgument::gated_output("output", "--output"),
    FileArgument::artifact("save-sg", "--save-sg"),
    FileArgument::in_place_artifact("validation-report", "--validation-report"),
    FileArgument::in_place_artifact("validation-csv", "--validation-csv"),
    FileArgument::artifact("audit-receipt", "--audit-receipt"),
    FileArgument::in_place_artifact("log-file", "--log-file"),
    FileArgument::protected_source("input", "the --input file"),
    FileArgument::protected_definition("pipeline", "the --pipeline file"),
];

fn main() {
    if let Err(error) = run_cli() {
        crate::cli::errors::handling::display_error_and_exit(&error);
    }
    // `tracing`'s file layer ignores writer errors; a log the operator asked for must not
    // vanish while the run reports success.
    if let Some((path, reason)) = crate::cli::logging::log_write_failure() {
        eprintln!("Error: Failed to write the log file '{path}': {reason}");
        std::process::exit(1);
    }
    std::process::exit(0);
}

fn run_cli() -> Result<()> {
    let matches = crate::cli::app::parse_or_exit(crate::cli::app::create_cli_app());
    if matches.subcommand_name().is_some() {
        debug_assert!(matches.subcommand().is_some());
    }
    if let Some(outcome) = dispatch_subcommand(&matches) {
        return outcome;
    }

    if matches.contains_id("pipeline") {
        if let Some(details) = matches
            .get_one::<String>("output")
            .and_then(|output| crate::cli::commands::validate::output_parent_violation(output))
        {
            return Err(Error::ExecutionFailure {
                stage: crate::cli::errors::FailedStage::Execution,
                reason: Error::operator_failure_reason(details),
            });
        }
        if let Err(error) = reject_colliding_run_artifacts(&matches, None) {
            crate::cli::logging::restore_after_rejected_invocation();
            return Err(error);
        }
        crate::cli::logging::setup(&matches)?;
    }

    enable_debug_if_requested(&matches);

    if should_show_help(&matches)? {
        return Ok(());
    }

    execute_main_pipeline(&matches)
}

fn dispatch_subcommand(matches: &clap::ArgMatches) -> Option<Result<()>> {
    debug_assert!(matches.subcommand_name().is_none() || matches.subcommand().is_some());
    if let Some(validate_matches) = matches.subcommand_matches("validate") {
        return Some((|| {
            initialize_transformations()?;
            crate::cli::logging::setup_console_for_subcommand(
                validate_matches.get_flag("verbose"),
                validate_matches.get_flag("json"),
            )?;
            crate::cli::commands::validate::handle(validate_matches)
        })());
    }
    if let Some(sub) = matches.subcommand_matches("list-transformations") {
        return Some(
            initialize_transformations()
                .and_then(|()| crate::cli::commands::list::transformations::handle(sub)),
        );
    }
    if let Some(sub) = matches.subcommand_matches("list-sql-functions") {
        return Some(crate::cli::commands::list::sql_functions::handle(sub));
    }
    if let Some(sub) = matches.subcommand_matches("contracts") {
        return Some(
            initialize_transformations()
                .and_then(|()| crate::cli::commands::contracts::handle(sub)),
        );
    }
    if let Some(sub) = matches.subcommand_matches("schema-discovery") {
        return Some(crate::cli::commands::schema::discovery::handle(sub));
    }
    if let Some(sub) = matches.subcommand_matches("new") {
        return Some(crate::cli::commands::new::template::handle(sub));
    }
    if let Some(sub) = matches.subcommand_matches("convert") {
        return Some(
            initialize_transformations().and_then(|()| crate::cli::commands::convert::handle(sub)),
        );
    }
    if let Some(sub) = matches.subcommand_matches("generate-data") {
        return Some(
            initialize_transformations()
                .and_then(|()| crate::cli::commands::generate::data::handle(sub)),
        );
    }
    if let Some(sub) = matches.subcommand_matches("process-ports") {
        return Some(
            initialize_transformations()
                .and_then(|()| crate::cli::commands::processports::handle(sub)),
        );
    }
    if let Some(sub) = matches.subcommand_matches("tui") {
        return Some(
            initialize_transformations().and_then(|()| crate::cli::commands::tui::handle(sub)),
        );
    }
    if let Some(sub) = matches.subcommand_matches("diff") {
        return Some(crate::cli::commands::diff::handle(sub));
    }
    if let Some(sub) = matches.subcommand_matches("connections") {
        return Some(
            initialize_transformations()
                .and_then(|()| crate::cli::commands::connections::handle(sub)),
        );
    }
    if let Some(sub) = matches.subcommand_matches("compile") {
        return Some(
            initialize_transformations().and_then(|()| crate::cli::commands::compile::handle(sub)),
        );
    }
    if let Some(sub) = matches.subcommand_matches("share") {
        return Some(crate::cli::commands::share::handle(sub));
    }
    debug_assert!(matches.subcommand_name().is_none());
    None
}

fn initialize_transformations() -> Result<()> {
    seaglass_runtime::bootstrap_runtime().map_err(|error| Error::ExecutionFailure {
        stage: crate::cli::errors::FailedStage::Registry,
        reason: error.to_string(),
    })
}

fn enable_debug_if_requested(matches: &clap::ArgMatches) {
    if matches.get_flag("debug") {
        seaglass_platform::diagnostics::announce_debug_enabled(0);
    }
}

fn should_show_help(matches: &clap::ArgMatches) -> Result<bool> {
    if !matches.contains_id("pipeline") {
        // A bare invocation prints help and succeeds. A run flag without a pipeline is a
        // mistyped run, not a help request: it used to print the same help and exit 0.
        if invocation_has_run_argument(matches) {
            return Err(Error::InvalidArguments {
                message: "the pipeline is required for a run; pass --pipeline <FILE>\n\n                          Example: seaglass-cli -p pipeline.ncl"
                    .to_string(),
            });
        }
        crate::cli::app::create_cli_app()
            .print_help()
            .map_err(|error| Error::InvalidArguments {
                message: format!("Failed to display help: {error}"),
            })?;
        return Ok(true);
    }
    Ok(false)
}

/// Imperative shell: whether the user supplied any run-level option.
///
/// Clap supplies defaults for many options, so only `CommandLine` sources count; a bare
/// invocation keeps printing help.
fn invocation_has_run_argument(matches: &clap::ArgMatches) -> bool {
    matches
        .ids()
        .any(|id| matches.value_source(id.as_str()) == Some(clap::parser::ValueSource::CommandLine))
}

/// Reject flags this CLI advertises but cannot apply.
///
/// Rules and mappings are authored where they take effect (validation rules on
/// pipeline nodes, mappings on a `Mapping` transformation), so accepting a
/// standalone file here would silently ignore it.
/// Imperative shell: explain why a failed run skipped the validation reports.
///
/// Fail/strict validation modes abort before report publication, so name the
/// rerun that does export the findings instead of a generic failure reason.
fn validation_report_skip_reason(error: &seaglass_runtime::RuntimeError) -> &'static str {
    let reason = match error {
        seaglass_runtime::RuntimeError::ExecutionFailed { reason, .. }
        | seaglass_runtime::RuntimeError::ExecutionFailedWithReceipt { reason, .. }
        | seaglass_runtime::RuntimeError::ExecutionFailedWithValidationReport { reason, .. } => {
            reason
        }
        _ => return "pipeline execution failed",
    };
    if reason.contains("Validation failed") {
        return concat!(
            "pipeline execution failed in a fail/strict validation mode, which aborts ",
            "before reports are published; rerun with validation mode 'collect' or ",
            "'warn' to export the findings"
        );
    }
    "pipeline execution failed"
}

fn reject_unapplied_rule_and_mapping_flags(matches: &clap::ArgMatches) -> Result<()> {
    if let Some(path) = matches.get_one::<String>("rules") {
        return Err(Error::InvalidArguments {
            message: format!(
                "--rules '{path}' is not applied by this CLI: author the validation rules on \
                 the pipeline's nodes instead"
            ),
        });
    }
    if let Some(path) = matches.get_one::<String>("mapping") {
        return Err(Error::InvalidArguments {
            message: format!(
                "--mapping '{path}' is not applied by this CLI: it has no mapping runtime, and the \
                 Mapping and ValueMap transformations are not available in it"
            ),
        });
    }
    Ok(())
}

/// Imperative shell: refuse a run whose published files would overwrite each other
/// or a file it reads.
///
/// `declared_io` is the loaded pipeline's effective input and output. Its inputs
/// are protected, and its output is compared only when `--output` is absent:
/// `--output` replaces it, and the argument-only check before logging setup
/// already covered that path.
fn reject_colliding_run_artifacts(
    matches: &clap::ArgMatches,
    declared_io: Option<&seaglass_kernel::pipeline::IoConfig>,
) -> Result<()> {
    reject_stdio_paths(matches, &RUN_FILE_ARGUMENTS)?;
    let mut files = from_arguments(matches, &RUN_FILE_ARGUMENTS);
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

fn execute_main_pipeline(matches: &clap::ArgMatches) -> Result<()> {
    debug_assert!(matches.contains_id("pipeline"));

    let is_streaming_enabled = matches.get_flag("enable-streaming");
    if is_streaming_enabled {
    } else if !matches.get_flag("no-lazy") {
        println!("[FAST] Using lazy execution mode (10-100x faster)");
    } else {
        println!(
            "[SLOW] Using eager execution mode (consider removing --no-lazy flag for better performance)"
        );
    }

    reject_unapplied_rule_and_mapping_flags(matches)?;
    let mut prepared_runtime = crate::cli::pipeline::execution::prepare(matches)?;
    let preview_pipeline = seaglass_types::pipeline::Pipeline::from_durable_spec(
        &prepared_runtime.pipeline,
    )
    .map_err(|error| Error::PipelineConfig {
        reason: error.to_string(),
    })?;
    let output_file = matches
        .get_one::<String>("output")
        .cloned()
        .or_else(|| preview_pipeline.io.output_file().map(str::to_string));
    // Artifact admission resolves parents and would report the same case as a generic
    // OutputWrite first, so refuse an existing non-directory parent before admission.
    if let Some(details) = output_file
        .as_deref()
        .and_then(crate::cli::commands::validate::output_parent_violation)
    {
        crate::cli::logging::restore_after_rejected_invocation();
        return Err(Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Execution,
            reason: Error::operator_failure_reason(details),
        });
    }
    if let Err(error) = reject_colliding_run_artifacts(matches, Some(&preview_pipeline.io)) {
        crate::cli::logging::restore_after_rejected_invocation();
        return Err(error);
    }
    let artifact_paths: Vec<(&str, &str)> = [
        (
            "--save-sg",
            matches.get_one::<String>("save-sg").map(String::as_str),
        ),
        (
            "--validation-report",
            matches
                .get_one::<String>("validation-report")
                .map(String::as_str),
        ),
        (
            "--validation-csv",
            matches
                .get_one::<String>("validation-csv")
                .map(String::as_str),
        ),
        (
            "--audit-receipt",
            matches
                .get_one::<String>("audit-receipt")
                .map(String::as_str),
        ),
        (
            "--log-file",
            matches.get_one::<String>("log-file").map(String::as_str),
        ),
    ]
    .into_iter()
    .filter_map(|(label, path)| path.map(|path| (label, path)))
    .collect();
    if let Some(details) = crate::cli::pipeline::logging::export_over_artifact_violation(
        &preview_pipeline,
        &artifact_paths,
    ) {
        crate::cli::logging::restore_after_rejected_invocation();
        return Err(Error::PipelineValidation { details });
    }
    // Past this point the log destination is known safe, so a failure may be logged to it.
    crate::cli::logging::mark_log_destination_admitted();
    // A static graph mistake (a `join_source` naming no node, a declared role that contradicts
    // the transformations) is a configuration error: refuse it before execution (exit 3),
    // matching `validate`.
    seaglass_runtime::executor_compat::validate_node_roles(&preview_pipeline).map_err(|error| {
        Error::PipelineValidation {
            details: error.to_string(),
        }
    })?;
    // A dry run is the preflight: report a step that reads a column the input lacks, as
    // `validate` does. A real run skips this on purpose and meets it at execution (exit 4),
    // which keeps examples/audit-receipts/bad-pipeline.ncl a runtime-failure oracle.
    if matches.get_flag("dry-run") {
        let columns = crate::cli::commands::validate::single_input_columns(&preview_pipeline)?;
        if let Some(columns) = columns.as_deref() {
            if let Some(details) = crate::cli::commands::validate::missing_input_column_violation(
                &preview_pipeline,
                columns,
            ) {
                return Err(Error::PipelineValidation { details });
            }
            for warning in crate::cli::commands::validate::missing_rule_column_warnings(
                &preview_pipeline,
                columns,
            )
            .into_iter()
            .chain(crate::cli::commands::validate::sql_type_warnings(
                &preview_pipeline,
            )) {
                eprintln!(
                    "[WARN] {}",
                    crate::cli::results::console::escape_control_chars(&warning)
                );
            }
        }
    }
    crate::cli::pipeline::logging::details(
        &preview_pipeline,
        matches.get_one::<String>("output").map(String::as_str),
    );
    // A dry run writes `--save-sg` before its own leaf check, so it keeps that ordering; a
    // normal run can reject a directory now, before streaming overwrite authority masks it.
    if !matches.get_flag("dry-run") {
        if let Some(details) = output_file
            .as_deref()
            .and_then(crate::cli::commands::validate::output_leaf_is_directory)
        {
            return Err(Error::ExecutionFailure {
                stage: crate::cli::errors::FailedStage::Execution,
                reason: Error::operator_failure_reason(details),
            });
        }
    }
    crate::cli::pipeline::execution::clear_streaming_overwrite_for_new_output(
        &mut prepared_runtime.options,
        output_file.as_deref(),
    );
    // An Export that names the pipeline output writes that file during the run, so the primary
    // sink must be allowed to replace the copy this run created; without the authority the sink
    // refused the file the export had just published and the run failed after writing it.
    if !crate::cli::pipeline::logging::exports_over_output(&preview_pipeline).is_empty() {
        prepared_runtime.options.allow_output_overwrite = true;
    }
    let pipeline_path = matches
        .get_one::<String>("pipeline")
        .map(std::path::Path::new);
    if let Some(details) = pipeline_path.and_then(|path| {
        crate::cli::pipeline::logging::export_over_pipeline_violation(&preview_pipeline, path)
    }) {
        return Err(Error::PipelineValidation { details });
    }
    if let Some(warning) =
        pipeline_path.and_then(crate::cli::pipeline::logging::ignored_json_keys_warning)
    {
        tracing::warn!(
            "{}",
            crate::cli::results::console::escape_control_chars(&warning)
        );
    }
    if let Some(warning) = matches
        .get_one::<String>("save-sg")
        .and_then(|sg_path| crate::cli::pipeline::logging::save_sg_extension_warning(sg_path))
    {
        tracing::warn!(
            "{}",
            crate::cli::results::console::escape_control_chars(&warning)
        );
    }

    let violations = crate::cli::commands::validate::contract_violations(&preview_pipeline);
    if matches.get_flag("validate-contracts") {
        let violations = violations.map_err(
            crate::cli::commands::validate::ContractCheckUnavailable::into_validation_error,
        )?;
        refuse_contract_violations(&violations)?;
    } else if let Some(warning) =
        crate::cli::commands::validate::unchecked_contracts_warning(&violations)
    {
        tracing::warn!(
            "{}",
            crate::cli::results::console::escape_control_chars(&warning)
        );
    }

    if matches.get_flag("dry-run") {
        let preflight = seaglass_runtime::preflight_prepared_file(prepared_runtime)
            .map_err(crate::cli::pipeline::execution::map_runtime_error)?;
        crate::cli::results::warn_unwritten_validation_reports(
            matches,
            "dry-run preflight does not execute rows",
        );
        if matches.get_flag("profile") {
            tracing::warn!("--profile needs executed rows; --dry-run only plans, so no column statistics are printed");
        }
        if matches.get_flag("track-memory") {
            tracing::warn!(
                "--track-memory needs executed rows; --dry-run only plans, so no memory report is printed"
            );
        }
        // The pipeline artifact does not depend on execution, so a dry-run
        // still honours --save-sg instead of silently dropping it.
        if let Some(sg_path) = matches.get_one::<String>("save-sg") {
            save_pipeline_as_sg(&preview_pipeline, sg_path)?;
        }
        // Preflight admits an existing output because a dry run carries overwrite authority;
        // the sink still refuses a directory leaf. Check after --save-sg so a refused
        // destination leaves the same artifact a failed run writes.
        if let Some(output) = matches
            .get_one::<String>("output")
            .map(String::as_str)
            .or_else(|| preview_pipeline.io.output_file())
        {
            if let Some(details) = crate::cli::commands::validate::output_leaf_is_directory(output)
            {
                return Err(Error::ExecutionFailure {
                    stage: crate::cli::errors::FailedStage::Execution,
                    reason: Error::operator_failure_reason(details),
                });
            }
        }
        return crate::cli::results::handle_preflight_report(&preflight.metadata.decision_report);
    }

    let runtime_result =
        match crate::cli::pipeline::execution::execute_raw(prepared_runtime, matches) {
            Ok(result) => result,
            Err(error) => {
                publish_failure_artifacts(matches, &error)?;
                if let Some(sg_path) = matches.get_one::<String>("save-sg") {
                    if let Err(save_error) = save_pipeline_as_sg(&preview_pipeline, sg_path) {
                        tracing::warn!("--save-sg '{sg_path}' was not written: {save_error}");
                    }
                }
                crate::cli::results::warn_unexecuted_result_requests(
                    matches,
                    "pipeline execution failed",
                );
                return Err(crate::cli::pipeline::execution::map_runtime_error(error));
            }
        };
    write_audit_receipt_if_requested(matches, &runtime_result.receipt)?;
    let findings = runtime_result.validation_report;
    let pipeline = seaglass_types::pipeline::Pipeline::from_durable_spec(&runtime_result.pipeline)
        .map_err(|error| Error::PipelineConfig {
            reason: error.to_string(),
        })?;
    let result_table = runtime_result.output;
    crate::cli::pipeline::logging::results(
        &pipeline,
        &runtime_result.metadata,
        &result_table,
        &findings,
        matches,
    );

    if matches.get_flag("profile")
        && runtime_result
            .metadata
            .decision_report
            .plan
            .streaming_mode
            .mode
            == seaglass_runtime::executor_compat::StreamingModeCode::SourceBounded
    {
        tracing::warn!(
            "--profile needs executed rows; source-bounded streaming writes rows incrementally, so no column statistics are printed"
        );
    } else if matches.get_flag("profile") {
        let mut profiles =
            seaglass_dataframe_display_adapter::column_profiles_from_runtime_table(&result_table)
                .map_err(|error| Error::ExecutionFailure {
                stage: crate::cli::errors::FailedStage::Profile,
                reason: error.to_string(),
            })?;
        // The preview redacts sensitive columns; statistics must not print the
        // credentials the preview deliberately hides.
        redact_profile_statistics(&mut profiles);
        // Column names and statistics come from the input data; keep the table to
        // one printable line per column.
        crate::cli::results::console::escape_profile_text(&mut profiles);
        println!(
            "\n{}",
            seaglass_display_model::column_profile_logic::format_profiles_table(&profiles)
        );
    }

    if let Some(sg_path) = matches.get_one::<String>("save-sg") {
        save_pipeline_as_sg(&pipeline, sg_path)?;
    }

    crate::cli::results::handle_output_and_reports(
        &pipeline,
        result_table,
        matches,
        &findings,
        &runtime_result.receipt.execution_timestamp,
        &runtime_result.metadata.decision_report,
    )
}

fn publish_failure_artifacts(
    matches: &clap::ArgMatches,
    error: &seaglass_runtime::RuntimeError,
) -> Result<()> {
    debug_assert!(matches.contains_id("pipeline"));
    match error {
        seaglass_runtime::RuntimeError::ExecutionFailedWithReceipt { receipt, .. } => {
            write_audit_receipt_if_requested(matches, receipt)?;
            crate::cli::results::warn_unwritten_validation_reports(
                matches,
                validation_report_skip_reason(error),
            );
        }
        seaglass_runtime::RuntimeError::ExecutionFailedWithValidationReport {
            receipt,
            validation_report,
            ..
        } => {
            write_audit_receipt_if_requested(matches, receipt)?;
            if validation_report.issue_counts().has_violations() {
                if let Err(report_error) = crate::cli::results::write_validation_reports(
                    validation_report,
                    matches,
                    &receipt.execution_timestamp,
                ) {
                    tracing::warn!("{report_error}");
                }
            } else {
                crate::cli::results::warn_unwritten_validation_reports(
                    matches,
                    validation_report_skip_reason(error),
                );
            }
        }
        _ => {
            crate::cli::results::warn_unwritten_validation_reports(
                matches,
                validation_report_skip_reason(error),
            );
        }
    }
    debug_assert_ne!(validation_report_skip_reason(error), "");
    Ok(())
}

fn write_audit_receipt_if_requested<T>(matches: &clap::ArgMatches, receipt: &T) -> Result<()>
where
    T: serde::Serialize,
{
    let path = matches
        .get_one::<String>("audit-receipt")
        .map(String::as_str);
    let path = crate::cli::shell::finalization::receipt_destination(path)?;
    crate::cli::shell::audit::write_serializable_if_requested(path, receipt)?;
    if let Some(path) = path {
        println!(
            "[OK] Wrote execution audit receipt: {}",
            crate::cli::results::console::escape_control_chars(path)
        );
    }
    Ok(())
}

/// Functional core: serialize the pipeline as the owner `.sg` durable format.
fn serialize_pipeline_as_sg(pipeline: &seaglass_types::pipeline::Pipeline) -> Result<Vec<u8>> {
    seaglass_pipeline_io::pipeline_format::serialize_pipeline(
        pipeline,
        seaglass_pipeline_io::pipeline_format::PipelineFormat::SeaglassBinary,
    )
    .map_err(|error| Error::ExecutionFailure {
        stage: crate::cli::errors::FailedStage::SaveDocument,
        reason: error.to_string(),
    })
}

/// Functional core: mask statistics that would reveal a sensitive column.
fn redact_profile_statistics(
    profiles: &mut [seaglass_display_model::column_profile_logic::ColumnProfile],
) {
    for profile in profiles {
        if !crate::cli::results::is_sensitive_column_name(&profile.column_name) {
            continue;
        }
        profile.min = Some(crate::cli::results::REDACTED_CELL.to_string());
        profile.max = Some(crate::cli::results::REDACTED_CELL.to_string());
        profile.mean = None;
        profile.top_value = Some(crate::cli::results::REDACTED_CELL.to_string());
    }
}

/// Imperative shell: write the owner `.sg` durable bytes to disk.
fn save_pipeline_as_sg(pipeline: &seaglass_types::pipeline::Pipeline, path: &str) -> Result<()> {
    let bytes = serialize_pipeline_as_sg(pipeline)?;
    crate::cli::shell::publication::publish(
        std::path::Path::new(path),
        &bytes,
        seaglass_platform::output_publication::OutputPublicationClass::UserExport,
    )
    .map_err(|error| Error::output_write(std::path::PathBuf::from(path), error))?;
    println!(
        "[OK] Saved pipeline as Automerge document: {} ({} bytes)",
        crate::cli::results::console::escape_control_chars(path),
        bytes.len()
    );
    Ok(())
}

/// Imperative shell: `--validate-contracts` refuses a pipeline with contract violations.
fn refuse_contract_violations(violations: &[String]) -> Result<()> {
    if violations.is_empty() {
        println!("[OK] Contract validation passed");
        return Ok(());
    }
    for violation in violations {
        eprintln!(
            "[ERROR] Contract violation: {}",
            crate::cli::results::console::escape_control_chars(violation)
        );
    }
    Err(Error::PipelineValidation {
        details: format!("{} contract violation(s) found", violations.len()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialize_pipeline_as_sg_roundtrips_through_owner_format() {
        let pipeline = seaglass_types::pipeline::Pipeline::new();
        let bytes =
            serialize_pipeline_as_sg(&pipeline).expect("serialize .sg through owner format");

        let restored = seaglass_pipeline_io::pipeline_format::deserialize_pipeline(
            &bytes,
            seaglass_pipeline_io::pipeline_format::PipelineFormat::SeaglassBinary,
        )
        .expect("deserialize owner .sg bytes");

        assert_eq!(restored.pipeline.len(), pipeline.pipeline.len());
        assert_eq!(restored.file_loaded, pipeline.file_loaded);
    }

    #[test]
    fn profile_statistics_mask_sensitive_columns() {
        let profile = |name: &str| seaglass_display_model::column_profile_logic::ColumnProfile {
            column_name: name.to_string(),
            dtype: "str".to_string(),
            row_count: 2,
            null_count: 0,
            null_pct: 0.0,
            unique_count: 2,
            min: Some("a".to_string()),
            max: Some("b".to_string()),
            mean: Some(1.5),
            top_value: Some("a".to_string()),
            top_freq: 1,
        };
        let mut profiles = vec![profile("password"), profile("amount")];

        redact_profile_statistics(&mut profiles);

        assert_eq!(
            profiles[0].min.as_deref(),
            Some(crate::cli::results::REDACTED_CELL)
        );
        assert_eq!(
            profiles[0].max.as_deref(),
            Some(crate::cli::results::REDACTED_CELL)
        );
        assert_eq!(profiles[0].mean, None);
        assert_eq!(
            profiles[0].top_value.as_deref(),
            Some(crate::cli::results::REDACTED_CELL)
        );
        assert_eq!(profiles[0].top_freq, 1);
        assert_eq!(profiles[1].min.as_deref(), Some("a"));
        assert_eq!(profiles[1].mean, Some(1.5));
    }

    #[test]
    fn validation_failure_skip_reason_names_collect_mode() {
        let error = seaglass_runtime::RuntimeError::ExecutionFailed {
            backend: seaglass_runtime::RuntimeBackend::Polars,
            reason: "Validation failed: Node 'n1' validation 'positive' reported 1 fail-mode violation(s)"
                .to_string(),
        };

        let reason = validation_report_skip_reason(&error);

        assert!(reason.contains("fail/strict"));
        assert!(reason.contains("'collect' or 'warn'"));
    }

    #[test]
    fn other_execution_failures_keep_the_generic_skip_reason() {
        let error = seaglass_runtime::RuntimeError::ExecutionFailed {
            backend: seaglass_runtime::RuntimeBackend::Polars,
            reason: "Output row limit exceeded".to_string(),
        };

        assert_eq!(
            validation_report_skip_reason(&error),
            "pipeline execution failed"
        );
    }

    #[test]
    fn save_pipeline_as_sg_reports_write_failure() {
        let pipeline = seaglass_types::pipeline::Pipeline::new();
        let temp_dir = tempfile::tempdir().expect("create temporary directory");
        let directory_path = temp_dir
            .path()
            .to_str()
            .expect("temporary directory path should be UTF-8");

        let error = save_pipeline_as_sg(&pipeline, directory_path)
            .expect_err("writing .sg bytes to a directory should fail");

        match error {
            Error::OutputWrite { path, .. } => {
                assert_eq!(path, std::path::PathBuf::from(directory_path));
            }
            other => panic!("expected save-sg output write failure, got {other:?}"),
        }
    }
}
