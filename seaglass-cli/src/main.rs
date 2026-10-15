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

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

const SAVE_SG_NODE_ID: &str = "save-sg";

fn main() {
    if let Err(error) = run_cli() {
        crate::cli::errors::handling::display_error_and_exit(&error);
    }
    std::process::exit(0);
}

fn run_cli() -> Result<()> {
    let matches = crate::cli::app::create_cli_app().get_matches();
    if matches.subcommand_name().is_some() {
        debug_assert!(matches.subcommand().is_some());
    }

    if let Some(validate_matches) = matches.subcommand_matches("validate") {
        initialize_transformations()?;
        enable_debug_if_requested(&matches);
        return crate::cli::commands::validate::handle(validate_matches);
    }

    if let Some(list_matches) = matches.subcommand_matches("list-transformations") {
        initialize_transformations()?;
        return crate::cli::commands::list::transformations::handle(list_matches);
    }

    if let Some(contracts_matches) = matches.subcommand_matches("contracts") {
        initialize_transformations()?;
        return crate::cli::commands::contracts::handle(contracts_matches);
    }

    if let Some(discovery_matches) = matches.subcommand_matches("schema-discovery") {
        return crate::cli::commands::schema::discovery::handle(discovery_matches);
    }

    if let Some(new_matches) = matches.subcommand_matches("new") {
        return crate::cli::commands::new::template::handle(new_matches);
    }

    if let Some(convert_matches) = matches.subcommand_matches("convert") {
        initialize_transformations()?;
        return crate::cli::commands::convert::handle(convert_matches);
    }

    if let Some(generate_matches) = matches.subcommand_matches("generate-data") {
        initialize_transformations()?;
        return crate::cli::commands::generate::data::handle(generate_matches);
    }

    if matches.contains_id("pipeline") {
        crate::cli::logging::setup(&matches)?;
    }

    enable_debug_if_requested(&matches);

    if should_show_help(&matches)? {
        return Ok(());
    }

    execute_main_pipeline(&matches)
}

fn initialize_transformations() -> Result<()> {
    seaglass_runtime::bootstrap_runtime().map_err(|error| Error::ExecutionFailure {
        node_id: "registry".to_string(),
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
        crate::cli::app::create_cli_app()
            .print_help()
            .map_err(|error| Error::InvalidArguments {
                message: format!("Failed to display help: {error}"),
            })?;
        return Ok(true);
    }
    Ok(false)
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

    let prepared_runtime = crate::cli::pipeline::execution::prepare(matches)?;
    let preview_pipeline =
        seaglass_types::pipeline::Pipeline::from_durable_spec(&prepared_runtime.pipeline);
    crate::cli::pipeline::logging::details(&preview_pipeline);

    if matches.get_flag("validate-contracts") {
        run_contract_validation(&preview_pipeline)?;
    }

    if matches.get_flag("dry-run") {
        let preflight = seaglass_runtime::preflight_prepared_file(prepared_runtime)
            .map_err(crate::cli::pipeline::execution::map_runtime_error)?;
        return crate::cli::results::handle_preflight_report(&preflight.metadata.decision_report);
    }

    let runtime_result =
        match crate::cli::pipeline::execution::execute_raw(prepared_runtime, matches) {
            Ok(result) => result,
            Err(error) => {
                if let seaglass_runtime::RuntimeError::ExecutionFailedWithReceipt {
                    receipt,
                    ..
                } = &error
                {
                    write_audit_receipt_if_requested(matches, receipt)?;
                }
                return Err(crate::cli::pipeline::execution::map_runtime_error(error));
            }
        };
    write_audit_receipt_if_requested(matches, &runtime_result.receipt)?;
    let findings = runtime_result.validation_report;
    let pipeline = seaglass_types::pipeline::Pipeline::from_durable_spec(&runtime_result.pipeline);
    let result_table = runtime_result.output;
    crate::cli::pipeline::logging::results(&pipeline, &result_table, matches);

    if matches.get_flag("profile") {
        let profiles =
            seaglass_dataframe_display_adapter::column_profiles_from_runtime_table(&result_table)
                .map_err(|error| Error::ExecutionFailure {
                    node_id: "profile".to_string(),
                    reason: error.to_string(),
                })?;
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
        println!("[OK] Wrote execution audit receipt: {path}");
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
        node_id: SAVE_SG_NODE_ID.to_string(),
        reason: format!("Failed to create .sg document: {error}"),
    })
}

/// Imperative shell: write the owner `.sg` durable bytes to disk.
fn save_pipeline_as_sg(pipeline: &seaglass_types::pipeline::Pipeline, path: &str) -> Result<()> {
    let bytes = serialize_pipeline_as_sg(pipeline)?;
    std::fs::write(path, &bytes).map_err(|error| Error::ExecutionFailure {
        node_id: SAVE_SG_NODE_ID.to_string(),
        reason: format!("Failed to write .sg file '{path}': {error}"),
    })?;
    println!(
        "[OK] Saved pipeline as Automerge document: {path} ({} bytes)",
        bytes.len()
    );
    Ok(())
}

/// Run contract validation: check transformation parameters against registry metadata.
fn run_contract_validation(pipeline: &seaglass_types::pipeline::Pipeline) -> Result<()> {
    let metadata = seaglass_transformations::registry::list_transformations().unwrap_or_default();

    let pipeline_json =
        serde_json::to_value(pipeline).map_err(|error| Error::PipelineValidation {
            details: format!("Failed to serialize pipeline for contract validation: {error}"),
        })?;
    debug_assert!(pipeline_json.is_object());

    let violations = seaglass_config_nickel::contract_validation::validate_pipeline_contracts(
        &pipeline_json,
        &metadata,
    );

    if violations.is_empty() {
        println!("[OK] Contract validation passed");
        Ok(())
    } else {
        for violation in &violations {
            eprintln!("[WARN] Contract violation: {violation}");
        }
        Err(Error::PipelineValidation {
            details: format!("{} contract violation(s) found", violations.len()),
        })
    }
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
            Error::ExecutionFailure { node_id, reason } => {
                assert_eq!(node_id, SAVE_SG_NODE_ID);
                assert!(reason.contains("Failed to write .sg file"));
            }
            other => panic!("expected save-sg execution failure, got {other:?}"),
        }
    }
}
