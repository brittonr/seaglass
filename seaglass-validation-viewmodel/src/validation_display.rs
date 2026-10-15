//! Pure business logic for validation display components.
//!
//! Functional core: testable logic extracted from validation UI components.
//! Tiger Style: Keep UI logic separate from rendering.

use crate::numeric_casts::{bounded_u64_to_usize, usize_to_u64};
use seaglass_types::pipeline::{Pipeline, ValidationErrorRecord, ValidationReport};
use seaglass_ui_model::Severity;
use seaglass_validation_core::validation::{ValidationIssue, ValidationResult};

/// Group validation issues by severity level.
///
/// Returns a tuple of (errors, warnings, infos) where each is a vector
/// of (original_index, issue) pairs to preserve the original ordering.
pub fn group_issues_by_severity(
    result: &ValidationResult,
) -> (
    Vec<(u64, &ValidationIssue)>,
    Vec<(u64, &ValidationIssue)>,
    Vec<(u64, &ValidationIssue)>,
) {
    // Tiger Style: Single-pass grouping by severity for performance
    // Avoids 3 separate iterations over the same collection
    let mut errors: Vec<(u64, &ValidationIssue)> = Vec::with_capacity(result.issues.len() / 3); // Estimate: roughly equal distribution
    let mut warnings: Vec<(u64, &ValidationIssue)> = Vec::with_capacity(result.issues.len() / 3);
    let mut infos: Vec<(u64, &ValidationIssue)> = Vec::with_capacity(result.issues.len() / 3);

    for (index, issue) in result.issues.iter().enumerate() {
        let index = usize_to_u64(index, "validation issue index");
        match issue.severity {
            Severity::Critical | Severity::Error => errors.push((index, issue)),
            Severity::Warning => warnings.push((index, issue)),
            Severity::Info => infos.push((index, issue)),
        }
    }

    (errors, warnings, infos)
}

/// Count issues by severity level.
pub fn count_issues_by_severity(result: &ValidationResult) -> (u64, u64, u64) {
    let (errors, warnings, infos) = group_issues_by_severity(result);
    (
        usize_to_u64(errors.len(), "validation error count"),
        usize_to_u64(warnings.len(), "validation warning count"),
        usize_to_u64(infos.len(), "validation info count"),
    )
}

/// Check if a validation issue has expandable details.
pub fn issue_has_details(issue: &ValidationIssue) -> bool {
    !issue.affected_columns.is_empty() || !issue.affected_transformations.is_empty()
}

/// Format a summary string for validation results.
pub fn format_validation_summary(result: &ValidationResult) -> String {
    let (error_count, warning_count, info_count) = count_issues_by_severity(result);

    let mut parts = Vec::with_capacity(3); // Maximum: error, warning, and info counts

    if error_count > 0 {
        parts.push(format!(
            "{} error{}",
            error_count,
            if error_count == 1 { "" } else { "s" }
        ));
    }

    if warning_count > 0 {
        parts.push(format!(
            "{} warning{}",
            warning_count,
            if warning_count == 1 { "" } else { "s" }
        ));
    }

    if info_count > 0 {
        parts.push(format!("{} info", info_count));
    }

    if parts.is_empty() {
        "No issues".to_string()
    } else {
        parts.join(", ")
    }
}

/// Get the appropriate icon for a severity level.
pub fn get_severity_icon(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical => "🚨",
        Severity::Error => "🚫",
        Severity::Warning => "⚠️",
        Severity::Info => "ℹ️",
    }
}

/// Get the CSS class for a severity level.
pub fn get_severity_class(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical | Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

/// Determine dialog title based on validation state.
pub fn get_dialog_title(result: &ValidationResult, operation_name: &str) -> String {
    if result.has_errors() {
        format!("Cannot {operation_name}")
    } else if result.has_warnings() {
        format!("Confirm {operation_name}")
    } else {
        format!("{operation_name} Information")
    }
}

/// Determine if operation can proceed based on validation results.
pub fn can_proceed(result: &ValidationResult) -> bool {
    !result.has_errors()
}

/// Format affected columns for display (with truncation).
pub fn format_affected_columns(columns: &[String], max_display: u64) -> String {
    if columns.is_empty() {
        return String::new();
    }

    let max_display = bounded_u64_to_usize(max_display, columns.len());
    if columns.len() <= max_display {
        columns.join(", ")
    } else {
        let displayed: Vec<&str> = columns
            .iter()
            .take(max_display)
            .map(|s| s.as_str())
            .collect();
        let remaining = columns.len() - max_display;
        format!("{}, ...and {} more", displayed.join(", "), remaining)
    }
}

/// Compute the reorder vector for moving an item up.
/// Returns None if the move is not possible (index is 0 or out of bounds).
/// Pure function: no I/O, no side effects.
pub fn compute_move_up_order(total: u64, index: u64) -> Option<Vec<u64>> {
    if index == 0 || index >= total {
        return None;
    }
    let mut order: Vec<u64> = (0..total).collect();
    let index = usize::try_from(index).ok()?;
    order.swap(index, index - 1);
    Some(order)
}

/// Compute the reorder vector for moving an item down.
/// Returns None if the move is not possible (index is last or out of bounds).
/// Pure function: no I/O, no side effects.
pub fn compute_move_down_order(total: u64, index: u64) -> Option<Vec<u64>> {
    if total == 0 || index >= total - 1 {
        return None;
    }
    let mut order: Vec<u64> = (0..total).collect();
    let index = usize::try_from(index).ok()?;
    order.swap(index, index + 1);
    Some(order)
}

// =============================================================================
// Pipeline validation display (from seaglass-web)
// =============================================================================

/// Pipeline validation summary computed from a report.
/// Different from seaglass_core ValidationSummary - this is for pipeline validation display.
#[derive(Debug, Clone, PartialEq)]
pub struct PipelineValidationSummary {
    pub total_errors: usize,
    pub row_errors: usize,
    pub aggregate_errors: usize,
    pub affected_rows: usize,
}

/// All display data needed by the pipeline validation results panel.
#[derive(Debug, Clone)]
pub struct ValidationDisplayData {
    pub summary: Option<PipelineValidationSummary>,
    pub aggregate_errors: Vec<ValidationErrorRecord>,
    pub row_errors: Vec<ValidationErrorRecord>,
}

/// Extract validation display data for a selected node.
/// Pure function — reads pipeline state, returns structured data.
pub fn extract_validation_display_data(
    pipeline: &Pipeline,
    selected_node_id: Option<&str>,
) -> ValidationDisplayData {
    let empty = ValidationDisplayData {
        summary: None,
        aggregate_errors: vec![],
        row_errors: vec![],
    };

    let Some(node_id) = selected_node_id else {
        return empty;
    };
    let Some(node) = pipeline.get_node_by_id(node_id) else {
        return empty;
    };
    let Some(report) = &node.validation_report else {
        return empty;
    };

    let summary = calculate_validation_summary(report);
    let aggregate_errors = report
        .errors
        .iter()
        .filter(|e| e.is_aggregate_level())
        .cloned()
        .collect();
    let row_errors = report
        .errors
        .iter()
        .filter(|e| e.is_row_level())
        .cloned()
        .collect();

    ValidationDisplayData {
        summary: Some(summary),
        aggregate_errors,
        row_errors,
    }
}

/// Calculate validation summary from report.
/// Pure function: no I/O, no side effects.
pub fn calculate_validation_summary(report: &ValidationReport) -> PipelineValidationSummary {
    let row_errors = report.errors.iter().filter(|e| e.is_row_level()).count();
    let aggregate_errors = report
        .errors
        .iter()
        .filter(|e| e.is_aggregate_level())
        .count();

    let mut unique_affected_rows = std::collections::HashSet::<usize>::new();
    for error in &report.errors {
        match error {
            ValidationErrorRecord::AggregateLevel {
                affected_original_rows,
                ..
            } => {
                unique_affected_rows.extend(affected_original_rows.iter());
            }
            ValidationErrorRecord::RowLevel { row, .. } => {
                if let Some(r) = row {
                    unique_affected_rows.insert(*r);
                }
            }
        }
    }

    PipelineValidationSummary {
        total_errors: report.errors.len(),
        row_errors,
        aggregate_errors,
        affected_rows: unique_affected_rows.len(),
    }
}

pub struct ValidationStatusData {
    pub icon: &'static str,
    pub message: String,
    pub css_class: &'static str,
    pub error_count: usize,
    pub warning_count: usize,
    pub row_level_errors: usize,
    pub aggregate_errors: usize,
}

/// Compute the validation status display data from a node's state.
///
/// Returns `None` if no validation is configured and no report exists.
pub fn compute_validation_status(
    execution_state: &seaglass_types::pipeline::NodeExecutionState,
    validation_report: Option<&ValidationReport>,
    has_validation: bool,
) -> Option<ValidationStatusData> {
    let facts = crate::validation_status_model::status_adapters::from_execution_parts(
        execution_state,
        validation_report,
        has_validation,
    );
    let status = crate::validation_status_model::status_data_from_facts(facts)
        .ok()
        .flatten()?;

    Some(ValidationStatusData {
        icon: status.icon,
        message: status.message,
        css_class: status.css_class,
        error_count: status.error_count,
        warning_count: status.warning_count,
        row_level_errors: status.row_level_errors,
        aggregate_errors: status.aggregate_errors,
    })
}

/// Format a row-level validation error for display.
/// Returns (column_message, optional_row_info).
/// Pure function: no I/O, no side effects.
pub fn format_row_error(error: &ValidationErrorRecord) -> Option<(String, Option<String>)> {
    match error {
        ValidationErrorRecord::RowLevel {
            column,
            row,
            message,
            ..
        } => {
            let row_info = row.map(|r| format!("(row {})", r + 1));
            Some((format!("[{}] {}", column, message), row_info))
        }
        _ => None,
    }
}

/// Format an aggregate-level validation error for display.
/// Returns (formatted_message, affected_row_count).
/// Pure function: no I/O, no side effects.
pub fn format_aggregate_error(error: &ValidationErrorRecord) -> Option<(String, u64)> {
    match error {
        ValidationErrorRecord::AggregateLevel {
            group_by_values,
            affected_original_rows,
            message,
            ..
        } => {
            let group_str = if group_by_values.is_empty() {
                "All rows".to_string()
            } else {
                group_by_values
                    .iter()
                    .map(|(k, v)| format!("{}: {}", k, v))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            Some((
                format!("[{}] {}", group_str, message),
                usize_to_u64(affected_original_rows.len(), "affected row count"),
            ))
        }
        _ => None,
    }
}

/// Short-form error summary for constrained layouts (e.g. sidebar node cards).
///
/// Returns e.g. `"15 err (4R 11A)"` instead of verbose multi-word format.
/// Pure function: no I/O, no side effects.
pub fn format_error_summary_compact(row_error_count: u32, aggregate_error_count: u32) -> String {
    let total = row_error_count + aggregate_error_count;
    match (row_error_count, aggregate_error_count) {
        (0, 0) => String::new(),
        (r, 0) => format!("{total} err ({r}R)"),
        (0, a) => format!("{total} err ({a}A)"),
        (r, a) => format!("{total} err ({r}R {a}A)"),
    }
}

/// Full error summary for tooltips and expanded views.
///
/// Returns e.g. `"15 ERRORS (4 ROW, 11 AGGREGATE)"`.
/// Pure function: no I/O, no side effects.
pub fn format_error_summary_full(row_error_count: u32, aggregate_error_count: u32) -> String {
    let total = row_error_count + aggregate_error_count;
    match (row_error_count, aggregate_error_count) {
        (0, 0) => String::new(),
        (r, 0) => format!("{total} ERRORS ({r} ROW)"),
        (0, a) => format!("{total} ERRORS ({a} AGGREGATE)"),
        (r, a) => format!("{total} ERRORS ({r} ROW, {a} AGGREGATE)"),
    }
}

/// Format an error for the node validation summary display.
/// Returns a bullet-point string.
/// Pure function: no I/O, no side effects.
pub fn format_error_summary(error: &ValidationErrorRecord) -> String {
    match error {
        ValidationErrorRecord::RowLevel { column, .. } => {
            format!("\u{2022} [{}] {}", column, error.message())
        }
        ValidationErrorRecord::AggregateLevel {
            group_by_values, ..
        } => {
            format!(
                "\u{2022} [Group: {:?}] {}",
                group_by_values,
                error.message()
            )
        }
    }
}
