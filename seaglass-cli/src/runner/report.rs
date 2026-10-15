type Error = crate::cli::errors::Error;

pub(crate) use crate::cli::shell::finalization::STDOUT_DESTINATION;

pub(crate) const SCHEMA_VERSION: u32 = 1;

pub(crate) fn success(
    result: &seaglass_runtime::RuntimeExecutionResult,
    matches: &clap::ArgMatches,
    receipt: serde_json::Value,
) -> serde_json::Value {
    debug_assert!(SCHEMA_VERSION > 0);

    let out = matches.get_one::<String>("output").or_else(|| {
        result
            .pipeline
            .io
            .output_file
            .as_ref()
            .filter(|path| !path.is_empty())
            .map(|path| path as &String)
    });

    let node_ids_executed: Vec<&str> = result
        .pipeline
        .pipeline
        .iter()
        .map(|node| node.id.as_str())
        .collect();

    serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "status": "success",
        "backend": result.metadata.backend.as_str(),
        "nodes_executed": result.metadata.nodes_executed,
        "node_ids_executed": node_ids_executed,
        "elapsed_ms": result.metadata.execution_time_ms,
        "validation_errors": result.validation.error_count,
        "validation_warnings": result.validation.warning_count,
        "plan_outcome": plan_outcome_json(&result.metadata.plan_outcome),
        "decision_report": decision_report_json(&result.metadata.decision_report),
        "output_path": out,
        "receipt": receipt,
        "error": null
    })
}

pub(crate) fn failure(
    error: &Error,
    receipt: serde_json::Value,
    validation_counts: Option<(usize, usize)>,
) -> serde_json::Value {
    debug_assert!(SCHEMA_VERSION > 0);
    debug_assert!(!error.category().is_empty());
    debug_assert!(receipt.is_object());
    let (validation_errors, validation_warnings) = validation_counts
        .map_or((None, None), |(errors, warnings)| {
            (Some(errors), Some(warnings))
        });
    serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "status": "error",
        "backend": null,
        "nodes_executed": null,
        "node_ids_executed": [],
        "elapsed_ms": null,
        "validation_errors": validation_errors,
        "validation_warnings": validation_warnings,
        "plan_outcome": null,
        "decision_report": null,
        "output_path": null,
        "receipt": receipt,
        "error": {
            "kind": error.category(),
            "message": error.to_string()
        }
    })
}

fn decision_report_json(
    report: &seaglass_runtime::executor_compat::ExecutionDecisionReport,
) -> serde_json::Value {
    match serde_json::to_value(report) {
        Ok(value) => value,
        Err(error) => serde_json::json!({
            "schema_version": null,
            "serialization_error": error.to_string()
        }),
    }
}

fn plan_outcome_json(
    outcome: &seaglass_runtime::RuntimePlanOutcome,
) -> serde_json::Value {
    match outcome {
        seaglass_runtime::RuntimePlanOutcome::Supported => {
            serde_json::json!({ "status": "supported" })
        }
        seaglass_runtime::RuntimePlanOutcome::SupportedWithBarriers => {
            serde_json::json!({ "status": "supported_with_barriers" })
        }
        seaglass_runtime::RuntimePlanOutcome::Downgraded { reason } => {
            serde_json::json!({ "status": "downgraded", "reason": reason })
        }
    }
}

pub(crate) fn write(
    path: &str,
    val: &serde_json::Value,
    should_log_to_stderr: bool,
) -> std::result::Result<(), Error> {
    let json = serde_json::to_string_pretty(val).map_err(Error::from)?;

    if path == STDOUT_DESTINATION {
        if should_log_to_stderr {
            println!("{json}");
        }
        return Ok(());
    }

    std::fs::write(path, json.as_bytes()).map_err(|source| Error::Io { source })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAILURE_ERROR_COUNT: usize = 3;
    const FAILURE_WARNING_COUNT: usize = 2;

    fn fixture_error() -> Error {
        Error::ExecutionFailure {
            node_id: "node".to_string(),
            reason: "validation failed".to_string(),
        }
    }

    #[test]
    fn failure_report_preserves_available_validation_counts() {
        let report = failure(
            &fixture_error(),
            serde_json::json!({ "available": true }),
            Some((FAILURE_ERROR_COUNT, FAILURE_WARNING_COUNT)),
        );

        assert_eq!(report["validation_errors"], FAILURE_ERROR_COUNT);
        assert_eq!(report["validation_warnings"], FAILURE_WARNING_COUNT);
        assert_eq!(report["status"], "error");
    }

    #[test]
    fn failure_report_keeps_counts_null_without_a_receipt() {
        let report = failure(
            &fixture_error(),
            serde_json::json!({ "available": false }),
            None,
        );

        assert!(report["validation_errors"].is_null());
        assert!(report["validation_warnings"].is_null());
    }
}
