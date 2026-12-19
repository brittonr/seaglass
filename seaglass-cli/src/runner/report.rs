type Error = crate::cli::errors::Error;

pub(crate) use crate::cli::shell::finalization::STDOUT_DESTINATION;

pub(crate) const SCHEMA_VERSION: u32 = 1;

/// Validation totals a failure receipt can report, plus whether its details are complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FailureValidationCounts {
    pub errors: usize,
    pub warnings: usize,
    pub details_truncated: bool,
}

/// Redacted provider receipt slices attached to a failure JSON report when non-empty.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FailureProviderReceipts<'a> {
    pub sources: &'a [seaglass_runtime::executor_compat::ProviderSourceReceipt],
    pub transforms: &'a [seaglass_runtime::executor_compat::ProviderTransformReceipt],
    pub sinks: &'a [seaglass_runtime::executor_compat::ProviderSinkReceipt],
}

pub(crate) fn success(
    result: &seaglass_runtime::RuntimeExecutionResult,
    matches: &clap::ArgMatches,
    receipt: serde_json::Value,
) -> serde_json::Value {
    debug_assert!(SCHEMA_VERSION > 0);

    let declared_output = match &result.pipeline.io.output {
        seaglass_kernel::pipeline::OutputEndpoint::File(path) if !path.is_empty() => Some(path),
        _ => None,
    };
    let out = matches.get_one::<String>("output").or(declared_output);

    let node_ids_executed: Vec<&str> = result
        .pipeline
        .pipeline
        .iter()
        .map(|node| node.id.as_str())
        .collect();

    // The totals can exceed the recorded details when a collection limit stopped the
    // report, so say whether the details are complete.
    let omitted = result.validation_report.omitted_issue_counts();

    let mut report = serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "status": "success",
        "backend": result.metadata.backend.as_str(),
        "nodes_executed": result.metadata.nodes_executed,
        "node_ids_executed": node_ids_executed,
        "elapsed_ms": result.metadata.execution_time_ms,
        "cache_hits": result.metadata.cache_hits,
        "cache_misses": result.metadata.cache_misses,
        "validation_errors": result.validation.error_count,
        "validation_warnings": result.validation.warning_count,
        "validation_details_truncated": omitted.has_violations(),
        "validation_errors_omitted": omitted.errors,
        "validation_warnings_omitted": omitted.warnings,
        "plan_outcome": plan_outcome_json(&result.metadata.plan_outcome),
        "decision_report": decision_report_json(&result.metadata.decision_report),
        "output_path": out,
        "receipt": receipt,
        "error": null
    });
    attach_provider_sources(&mut report, &result.receipt.provider_sources);
    attach_provider_transforms(&mut report, &result.receipt.provider_transforms);
    attach_provider_sinks(&mut report, &result.receipt.provider_sinks);
    report
}

pub(crate) fn failure(
    error: &Error,
    receipt: serde_json::Value,
    validation_counts: Option<FailureValidationCounts>,
    provider_receipts: FailureProviderReceipts<'_>,
) -> serde_json::Value {
    debug_assert!(SCHEMA_VERSION > 0);
    debug_assert!(!error.category().is_empty());
    debug_assert!(receipt.is_object());
    let (validation_errors, validation_warnings, validation_details_truncated) = validation_counts
        .map_or((None, None, None), |counts| {
            (
                Some(counts.errors),
                Some(counts.warnings),
                Some(counts.details_truncated),
            )
        });
    let mut report = serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "status": "error",
        "backend": null,
        "nodes_executed": null,
        "node_ids_executed": [],
        "elapsed_ms": null,
        "cache_hits": null,
        "cache_misses": null,
        "validation_errors": validation_errors,
        "validation_warnings": validation_warnings,
        "validation_details_truncated": validation_details_truncated,
        // A failed run keeps only the totals and the truncation flag, but a scheduler reading
        // the document must not have to tell a missing key from a null one.
        "validation_errors_omitted": null,
        "validation_warnings_omitted": null,
        "plan_outcome": null,
        "decision_report": null,
        "output_path": null,
        "receipt": receipt,
        "error": {
            "kind": error.category(),
            "message": error.to_string()
        }
    });
    attach_provider_sources(&mut report, provider_receipts.sources);
    attach_provider_transforms(&mut report, provider_receipts.transforms);
    attach_provider_sinks(&mut report, provider_receipts.sinks);
    report
}

fn attach_provider_sources(
    report: &mut serde_json::Value,
    provider_sources: &[seaglass_runtime::executor_compat::ProviderSourceReceipt],
) {
    if provider_sources.is_empty() {
        return;
    }
    if let (Some(object), Ok(value)) = (
        report.as_object_mut(),
        serde_json::to_value(provider_sources),
    ) {
        object.insert("provider_sources".to_string(), value);
    }
}

fn attach_provider_transforms(
    report: &mut serde_json::Value,
    provider_transforms: &[seaglass_runtime::executor_compat::ProviderTransformReceipt],
) {
    if provider_transforms.is_empty() {
        return;
    }
    if let (Some(object), Ok(value)) = (
        report.as_object_mut(),
        serde_json::to_value(provider_transforms),
    ) {
        object.insert("provider_transforms".to_string(), value);
    }
}

fn attach_provider_sinks(
    report: &mut serde_json::Value,
    provider_sinks: &[seaglass_runtime::executor_compat::ProviderSinkReceipt],
) {
    if provider_sinks.is_empty() {
        return;
    }
    if let (Some(object), Ok(value)) =
        (report.as_object_mut(), serde_json::to_value(provider_sinks))
    {
        object.insert("provider_sinks".to_string(), value);
    }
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

fn plan_outcome_json(outcome: &seaglass_runtime::RuntimePlanOutcome) -> serde_json::Value {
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

    // Replacing an existing report must not truncate it before the new bytes
    // are complete, so publish through the staged output path.
    crate::cli::shell::publication::publish(
        std::path::Path::new(path),
        json.as_bytes(),
        seaglass_platform::output_publication::OutputPublicationClass::UserExport,
    )
    .map_err(|source| Error::RunReportWrite {
        path: std::path::PathBuf::from(path),
        source: Box::new(source),
    })
}

#[cfg(test)]
#[path = "report/tests.rs"]
mod tests;
