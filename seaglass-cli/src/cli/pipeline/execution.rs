type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

/// Imperative shell: prepare shared runtime execution from CLI arguments.
pub fn prepare(matches: &clap::ArgMatches) -> Result<seaglass_runtime::PreparedFileRuntimeRequest> {
    let request = crate::cli::shell::runtime::ExecutionRequest::from_matches(matches)?;
    seaglass_runtime::prepare_file_runtime_request(request.into_file_runtime_request())
        .map_err(map_runtime_error)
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

#[cfg(test)]
mod tests {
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
