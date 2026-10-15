use super::*;

pub(super) fn validate_file(path: &std::path::Path) -> Result<()> {
    let text = std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.display().to_string(),
        source,
    })?;
    let summary: SummaryJson = serde_json::from_str(&text).map_err(|source| Error::JsonParse {
        path: path.display().to_string(),
        source,
    })?;
    validate_json(&summary)
}

pub fn validate_json(summary: &SummaryJson) -> Result<()> {
    debug_assert!(!SUMMARY_SCOPE.is_empty());
    debug_assert!(!OPTIONAL_EXPENSIVE_EXCLUSION.is_empty());

    validate_status(summary)?;
    validate_gate_counts(summary)?;
    validate_lists(summary)?;
    validate_status_counts(summary)?;
    validate_optional_exclusion(summary)?;
    validate_paths_and_scope(summary)
}

fn validate_status(summary: &SummaryJson) -> Result<()> {
    debug_assert!(!SUMMARY_SCOPE.is_empty());
    debug_assert!(!OPTIONAL_EXPENSIVE_EXCLUSION.is_empty());

    if summary.status != Status::Pass
        && summary.status != Status::Fail
        && summary.status != Status::Blocked
    {
        return Err(invalid("invalid status"));
    }
    Ok(())
}

fn validate_gate_counts(summary: &SummaryJson) -> Result<()> {
    debug_assert!(!SUMMARY_SCOPE.is_empty());
    debug_assert!(!OPTIONAL_EXPENSIVE_EXCLUSION.is_empty());

    if summary.required_gates_failed != summary.failed_gates.len() {
        return Err(invalid(
            "required_gates_failed does not match failed_gates length",
        ));
    }
    if summary.blocked_gates_count != summary.blocked_gates.len() {
        return Err(invalid(
            "blocked_gates_count does not match blocked_gates length",
        ));
    }
    Ok(())
}

fn validate_lists(summary: &SummaryJson) -> Result<()> {
    debug_assert!(!SUMMARY_SCOPE.is_empty());
    debug_assert!(!OPTIONAL_EXPENSIVE_EXCLUSION.is_empty());

    if summary.failed_gates.iter().any(|item| item.is_empty()) {
        return Err(invalid("failed_gates must contain non-empty strings"));
    }
    if summary.blocked_gates.iter().any(|item| item.is_empty()) {
        return Err(invalid("blocked_gates must contain non-empty strings"));
    }
    if summary
        .optional_expensive_not_run
        .iter()
        .any(|item| item.is_empty())
    {
        return Err(invalid(
            "optional_expensive_not_run must contain non-empty strings",
        ));
    }
    Ok(())
}

fn validate_status_counts(summary: &SummaryJson) -> Result<()> {
    debug_assert!(!SUMMARY_SCOPE.is_empty());
    debug_assert!(!OPTIONAL_EXPENSIVE_EXCLUSION.is_empty());

    if summary.status == Status::Pass
        && (summary.required_gates_failed != 0 || summary.blocked_gates_count != 0)
    {
        return Err(invalid(
            "pass summary cannot contain failed or blocked gates",
        ));
    }
    if summary.status == Status::Fail && summary.required_gates_failed == 0 {
        return Err(invalid(
            "fail summary must contain at least one failed gate",
        ));
    }
    if summary.status == Status::Blocked && summary.blocked_gates_count == 0 {
        return Err(invalid(
            "blocked summary must contain at least one blocked gate",
        ));
    }
    Ok(())
}

fn validate_optional_exclusion(summary: &SummaryJson) -> Result<()> {
    debug_assert!(!SUMMARY_SCOPE.is_empty());
    debug_assert!(!OPTIONAL_EXPENSIVE_EXCLUSION.is_empty());

    if !summary
        .optional_expensive_not_run
        .iter()
        .any(|item| item == OPTIONAL_EXPENSIVE_EXCLUSION)
    {
        return Err(invalid(
            "summary must record the default optional-expensive exclusion",
        ));
    }
    Ok(())
}

fn validate_paths_and_scope(summary: &SummaryJson) -> Result<()> {
    debug_assert!(!SUMMARY_SCOPE.is_empty());
    debug_assert!(!OPTIONAL_EXPENSIVE_EXCLUSION.is_empty());

    if summary.report.is_empty() || summary.logs.is_empty() {
        return Err(invalid("summary must include report and logs paths"));
    }
    if summary.scope != SUMMARY_SCOPE {
        return Err(invalid("summary scope changed"));
    }
    Ok(())
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidSummary(message.to_string())
}
