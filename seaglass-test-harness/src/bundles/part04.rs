fn redacted_sorted_values<'a>(values: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    values
        .into_iter()
        .map(redact_sensitive_text)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn sorted_difference(left: &[String], right: &[String]) -> Vec<String> {
    let right_set = right.iter().cloned().collect::<std::collections::BTreeSet<_>>();
    left.iter()
        .filter(|value| !right_set.contains(*value))
        .cloned()
        .collect()
}

/// Build the additive redacted Markdown summary artifact from explicit facts.
pub fn plan_failure_summary_artifact(
    facts: FailureSummaryFacts<'_>,
) -> Result<PlannedFailureArtifact, FailureArtifactManifestError> {
    let summary = render_failure_summary(facts);
    plan_text_artifact_usize(TextArtifactParts {
        file_name: SUMMARY_ARTIFACT_NAME,
        text: &summary,
        max_bytes: MAX_SUMMARY_SIZE,
    })
}

fn failure_summary_facts<'a>(
    bundle: &'a FailureBundle,
    artifact_file_names: Vec<&'a str>,
) -> FailureSummaryFacts<'a> {
    FailureSummaryFacts {
        error_message: &bundle.error_message,
        failure_phase: bundle.summary_context.failure_phase.as_deref(),
        steps: &bundle.steps,
        console_logs: &bundle.console_logs,
        app_idle_pending_labels: &bundle.summary_context.app_idle_pending_labels,
        timing_records: &bundle.summary_context.timing_records,
        retry_context: bundle.summary_context.retry_context.as_ref(),
        selector_contexts: &bundle.summary_context.selector_contexts,
        storage_context: bundle.summary_context.storage_context.as_ref(),
        preflight_context: bundle.summary_context.preflight_context.as_ref(),
        capture_errors: &bundle.capture_errors,
        artifact_file_names,
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn render_failure_summary(facts: FailureSummaryFacts<'_>) -> String {
    let mut summary = String::new();
    summary.push_str("# Failure bundle summary\n\n");
    push_summary_field(&mut summary, "Failure reason", facts.error_message);
    push_summary_field(
        &mut summary,
        "Likely phase",
        facts.failure_phase.unwrap_or(SUMMARY_UNKNOWN_PHASE),
    );
    summary.push('\n');

    push_summary_values(
        &mut summary,
        "Recorded steps",
        step_summary_values(facts.steps),
    );
    push_summary_values(
        &mut summary,
        "Console errors and warnings",
        console_summary_values(facts.console_logs),
    );
    push_summary_values(
        &mut summary,
        "App idle pending labels",
        facts.app_idle_pending_labels.to_vec(),
    );
    push_summary_values(
        &mut summary,
        "Timing records",
        timing_summary_values(facts.timing_records),
    );
    push_summary_values(
        &mut summary,
        "Retry attempt metadata",
        retry_summary_values(facts.retry_context),
    );
    push_summary_values(
        &mut summary,
        "Selector/query context",
        selector_summary_values(facts.selector_contexts),
    );
    push_summary_values(
        &mut summary,
        "Storage context",
        storage_summary_values(facts.storage_context),
    );
    push_summary_values(
        &mut summary,
        "Preflight context",
        preflight_summary_values(facts.preflight_context),
    );
    push_summary_values(
        &mut summary,
        "Capture errors",
        facts.capture_errors.to_vec(),
    );
    push_summary_values(
        &mut summary,
        "Captured artifacts",
        artifact_reference_values(&facts.artifact_file_names),
    );

    summary
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
fn push_summary_field(summary: &mut String, label: &str, value: &str) {
    summary.push_str("- ");
    summary.push_str(label);
    summary.push_str(": ");
    summary.push_str(normalized_summary_value(value));
    summary.push('\n');
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
fn push_summary_values(summary: &mut String, title: &str, values: Vec<String>) {
    summary.push_str("## ");
    summary.push_str(title);
    summary.push_str("\n\n");

    if values.is_empty() {
        push_summary_bullet(summary, SUMMARY_EMPTY_VALUE);
    } else {
        for value in values {
            push_summary_bullet(summary, normalized_summary_value(&value));
        }
    }
    summary.push('\n');
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
fn push_summary_bullet(summary: &mut String, value: &str) {
    summary.push_str("- ");
    summary.push_str(value);
    summary.push('\n');
}

fn normalized_summary_value(value: &str) -> &str {
    if value.trim().is_empty() {
        SUMMARY_EMPTY_VALUE
    } else {
        value
    }
}

fn step_summary_values(steps: &[StepRecord]) -> Vec<String> {
    steps
        .iter()
        .map(|step| format!("{} ms: {}", step.elapsed_ms, step.label))
        .collect()
}

fn console_summary_values(console_logs: &[crate::driver::ConsoleEntry]) -> Vec<String> {
    console_logs
        .iter()
        .filter(|entry| is_summary_console_level(&entry.level))
        .map(|entry| format!("{:?}: {}", entry.level, entry.text))
        .collect()
}

fn is_summary_console_level(level: &crate::driver::ConsoleLevel) -> bool {
    matches!(level, crate::driver::ConsoleLevel::Error | crate::driver::ConsoleLevel::Warn)
}

fn timing_summary_values(records: &[crate::timing::TimingRecord]) -> Vec<String> {
    records
        .iter()
        .map(|record| {
            let target = record.target.as_deref().unwrap_or(SUMMARY_EMPTY_VALUE);
            format!(
                "{:?} {} target={} outcome={:?} elapsed_ms={}",
                record.span_kind, record.operation, target, record.outcome, record.elapsed_ms
            )
        })
        .collect()
}

fn retry_summary_values(retry_context: Option<&FailureRetryContext>) -> Vec<String> {
    retry_context
        .map(|context| {
            vec![format!(
                "attempt={}/{} class={} elapsed_ms={}",
                context.attempt, context.max_attempts, context.failure_class, context.elapsed_ms
            )]
        })
        .unwrap_or_default()
}

fn selector_summary_values(contexts: &[FailureSelectorContext]) -> Vec<String> {
    contexts
        .iter()
        .map(|context| {
            let last_observed = context
                .last_observed
                .as_deref()
                .unwrap_or(SUMMARY_EMPTY_VALUE);
            format!(
                "{} label={} expected={} last_observed={}",
                context.source, context.label, context.expected, last_observed
            )
        })
        .collect()
}

fn storage_summary_values(storage_context: Option<&FailureStorageContext>) -> Vec<String> {
    storage_context
        .map(|context| {
            let keys = if context.seeded_keys.is_empty() {
                SUMMARY_EMPTY_VALUE.to_owned()
            } else {
                context.seeded_keys.join(", ")
            };
            vec![format!(
                "isolation_mode={} seeded_keys={}",
                context.isolation_mode, keys
            )]
        })
        .unwrap_or_default()
}

fn preflight_summary_values(preflight_context: Option<&FailurePreflightContext>) -> Vec<String> {
    preflight_context
        .map(|context| {
            vec![format!(
                "app_url={} driver_url={} ready_selector={} prerequisite_only={}",
                context.app_url,
                context.driver_url,
                context.ready_selector,
                context.prerequisite_only
            )]
        })
        .unwrap_or_default()
}

fn artifact_reference_values(file_names: &[&str]) -> Vec<String> {
    file_names
        .iter()
        .map(|file_name| summary_artifact_reference(file_name))
        .collect()
}

fn summary_artifact_reference(file_name: &str) -> String {
    if validate_artifact_file_name(file_name).is_ok() {
        file_name.to_owned()
    } else {
        SUMMARY_INVALID_ARTIFACT_REFERENCE.to_owned()
    }
}
