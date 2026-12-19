type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

/// Imperative shell: prepare shared runtime execution from CLI arguments.
pub fn prepare(matches: &clap::ArgMatches) -> Result<seaglass_runtime::PreparedFileRuntimeRequest> {
    let request = crate::cli::shell::runtime::ExecutionRequest::from_matches(matches)?;
    // Options that fell back to defaults (for example an unparsable
    // --execution-timestamp) are only useful to the operator if we say so.
    request.options.log_warnings();
    if !request.pipeline_path.is_file() {
        let source = std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "pipeline file does not exist or is not a regular file",
        );
        return Err(Error::pipeline_load(&request.pipeline_path, source));
    }
    seaglass_runtime::prepare_file_runtime_request(request.into_file_runtime_request())
        .map_err(map_runtime_error)
}

/// Drop `--overwrite` for a streaming run when the destination does not exist yet.
///
/// The streaming planner refuses overwrite authority because the sink cannot replace an
/// existing file. The flag alone is harmless when there is nothing to replace, so clear it
/// only for a missing destination; an existing one stays refused.
pub fn clear_streaming_overwrite_for_new_output(
    options: &mut seaglass_runtime::ExecutionOptions,
    output_file: Option<&str>,
) {
    if options.enable_streaming
        && options.allow_output_overwrite
        && output_file.is_some_and(|path| !std::path::Path::new(path).exists())
    {
        options.allow_output_overwrite = false;
    }
}

/// Imperative shell: delegates pipeline execution and preserves runtime errors
/// for callers that need receipt-aware failure handling.
pub fn execute_raw(
    prepared: seaglass_runtime::PreparedFileRuntimeRequest,
    matches: &clap::ArgMatches,
) -> std::result::Result<seaglass_runtime::RuntimeExecutionResult, seaglass_runtime::RuntimeError> {
    if matches.get_flag("enable-streaming") {
        println!("[STREAMING] Processing in chunks - enables files larger than memory");
    }

    seaglass_runtime::execute_prepared_file(prepared)
}

pub fn map_runtime_error(error: seaglass_runtime::RuntimeError) -> Error {
    match error {
        seaglass_runtime::RuntimeError::ExecutionFailed { reason, .. }
        | seaglass_runtime::RuntimeError::ExecutionFailedWithReceipt { reason, .. }
        | seaglass_runtime::RuntimeError::ExecutionFailedWithValidationReport { reason, .. } => {
            Error::ExecutionFailure {
                stage: crate::cli::errors::FailedStage::Execution,
                reason: Error::operator_failure_reason(reason),
            }
        }
        seaglass_runtime::RuntimeError::PipelineRead { path, source } => {
            Error::pipeline_load(path, source)
        }
        seaglass_runtime::RuntimeError::PipelineValidation { reason }
        | seaglass_runtime::RuntimeError::PipelineValidationWithReceipt { reason, .. } => {
            if let Some(path) = Error::missing_input_path(&reason) {
                return Error::InputFileNotFound {
                    path: std::path::PathBuf::from(path),
                };
            }
            Error::PipelineValidation {
                details: Error::without_validation_prefix(&reason).to_string(),
            }
        }
        seaglass_runtime::RuntimeError::InvalidRequest { reason } => {
            Error::InvalidRuntimeOptions { reason }
        }
        other => Error::PipelineConfig {
            reason: import_hint(other.to_string()),
        },
    }
}

/// Add the flag that resolves imports living outside the pipeline directory.
pub(crate) fn import_hint(reason: String) -> String {
    if !reason.contains("could not find import") {
        return reason;
    }
    format!(
        "{reason}\nHint: modules outside the pipeline file's directory need --lib-path <DIR> \
         (or the SEAGLASS_LIB_PATH environment variable)"
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn streaming_overwrite_is_cleared_only_for_a_missing_output() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let existing = directory.path().join("out.csv");
        std::fs::write(&existing, "x\n").expect("write existing output");
        let missing = directory.path().join("missing.csv");
        let existing = existing.to_string_lossy();
        let missing = missing.to_string_lossy();

        let mut options = seaglass_runtime::ExecutionOptions::default();
        options.enable_streaming = true;
        options.allow_output_overwrite = true;
        super::clear_streaming_overwrite_for_new_output(&mut options, Some(&missing));
        assert!(!options.allow_output_overwrite);

        options.allow_output_overwrite = true;
        super::clear_streaming_overwrite_for_new_output(&mut options, Some(&existing));
        assert!(options.allow_output_overwrite);

        options.enable_streaming = false;
        super::clear_streaming_overwrite_for_new_output(&mut options, Some(&missing));
        assert!(options.allow_output_overwrite);
    }

    #[test]
    fn map_runtime_error_keeps_validation_category() {
        let error = super::map_runtime_error(seaglass_runtime::RuntimeError::PipelineValidation {
            reason: "bad graph".to_string(),
        });

        match error {
            super::Error::PipelineValidation { details } => {
                assert!(
                    details.contains("bad graph"),
                    "unexpected details: {details}"
                );
            }
            other => panic!("expected validation error, got {other:?}"),
        }
    }

    #[test]
    fn map_runtime_error_hints_lib_path_for_unresolved_nickel_imports() {
        let error = super::map_runtime_error(seaglass_runtime::RuntimeError::PipelineLoad {
            path: std::path::PathBuf::from("p.ncl"),
            reason: "Nickel evaluation error: import of mymod.ncl failed: could not find import"
                .to_string(),
        });

        match error {
            super::Error::PipelineConfig { reason } => {
                assert!(reason.contains("could not find import"));
                assert!(reason.contains("--lib-path <DIR>"));
                assert!(reason.contains("SEAGLASS_LIB_PATH"));
            }
            other => panic!("expected pipeline config error, got {other:?}"),
        }
    }

    #[test]
    fn map_runtime_error_keeps_other_load_failures_plain() {
        let error = super::map_runtime_error(seaglass_runtime::RuntimeError::PipelineLoad {
            path: std::path::PathBuf::from("p.ncl"),
            reason: "Nickel evaluation error: contract broken".to_string(),
        });

        match error {
            super::Error::PipelineConfig { reason } => {
                assert!(!reason.contains("--lib-path"));
            }
            other => panic!("expected pipeline config error, got {other:?}"),
        }
    }

    #[test]
    fn map_runtime_error_reports_missing_input_as_missing_file() {
        let error = super::map_runtime_error(seaglass_runtime::RuntimeError::PipelineValidation {
            reason: "Pipeline validation failed: Input file doesn't exist: absent.csv".to_string(),
        });

        match error {
            super::Error::InputFileNotFound { path } => {
                assert_eq!(path, std::path::PathBuf::from("absent.csv"));
            }
            other => panic!("expected missing input file error, got {other:?}"),
        }
    }

    #[test]
    fn map_runtime_error_strips_duplicate_validation_prefix() {
        let error = super::map_runtime_error(seaglass_runtime::RuntimeError::PipelineValidation {
            reason: "Pipeline validation failed: bad graph".to_string(),
        });

        match error {
            super::Error::PipelineValidation { details } => {
                assert_eq!(details, "bad graph");
            }
            other => panic!("expected validation error, got {other:?}"),
        }
    }

    #[test]
    fn map_runtime_error_reports_invalid_runtime_options() {
        let error = super::map_runtime_error(seaglass_runtime::RuntimeError::InvalidRequest {
            reason: "runtime memory budget must be greater than zero".to_string(),
        });

        match error {
            super::Error::InvalidRuntimeOptions { reason } => {
                assert!(
                    reason.contains("memory budget"),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected runtime options error, got {other:?}"),
        }
    }

    #[test]
    fn map_runtime_error_maps_request_failures_to_config() {
        let error = super::map_runtime_error(seaglass_runtime::RuntimeError::MissingInputFile);

        match error {
            super::Error::PipelineConfig { reason } => {
                assert!(reason.contains("input file"), "unexpected reason: {reason}");
            }
            other => panic!("expected pipeline config error, got {other:?}"),
        }
    }
}
