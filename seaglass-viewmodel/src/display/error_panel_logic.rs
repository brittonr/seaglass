//! Functional core: pure error collection and grouping for pipeline error display.
//!
//! Extracts pipeline errors from node state and groups them by category.
//! No framework, I/O, or timestamp dependencies — the caller supplies `now`.

use chrono::{DateTime, Local};
use seaglass_types::pipeline::ValidationErrorRecord;
use seaglass_types::pipeline::{NodeExecutionState, Pipeline};

const ZERO_BASED_ROW_DISPLAY_OFFSET_ROWS: usize = 1;
const CSV_HEADER: &str = "Node,Type,Message,Context,Timestamp\n";
const CSV_HEADER_CAPACITY_BYTES: usize = 40;
const CSV_ERROR_ROW_CAPACITY_BYTES: usize = 150;
const ERROR_GROUP_TYPE_COUNT: usize = 3;

/// Classification of a pipeline error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorType {
    Execution,
    Validation,
    TypeConversion,
}

/// A single error extracted from pipeline state.
#[derive(Clone, Debug, PartialEq)]
pub struct PipelineError {
    pub node_id: String,
    pub node_name: String,
    pub node_index: usize,
    pub error_type: ErrorType,
    pub message: String,
    pub context: Option<String>,
    pub timestamp: DateTime<Local>,
}

/// A group of errors sharing the same `ErrorType`, with display metadata.
pub struct ErrorGroupData {
    pub title: &'static str,
    pub icon: &'static str,
    pub errors: Vec<PipelineError>,
}

/// Collect all errors from every node in the pipeline.
///
/// `now` is passed in so this function stays pure — the caller decides the
/// timestamp (typically `Local::now()` at the call site).
pub fn collect_pipeline_errors(pipeline: &Pipeline, now: DateTime<Local>) -> Vec<PipelineError> {
    // Only sampled errors become panel entries; never reserve for cumulative totals.
    let max_error_count = pipeline
        .pipeline
        .iter()
        .map(|node| {
            let execution_error_count =
                usize::from(matches!(node.execution_state, NodeExecutionState::Error(_)));
            let validation_error_count = node
                .validation_report
                .as_ref()
                .map_or(0, |report| report.errors.len());
            execution_error_count.saturating_add(validation_error_count)
        })
        .sum();
    let mut errors = Vec::with_capacity(max_error_count);
    debug_assert!(errors.is_empty(), "collection starts empty");
    debug_assert!(
        errors.capacity() >= max_error_count,
        "capacity covers detected errors"
    );

    for (node_index, node) in pipeline.pipeline.iter().enumerate() {
        if let NodeExecutionState::Error(msg) = &node.execution_state {
            errors.push(PipelineError {
                node_id: node.id.to_string(),
                node_name: node.name.clone(),
                node_index,
                error_type: ErrorType::Execution,
                message: msg.clone(),
                context: Some(format!(
                    "Failed while processing {} transformation(s)",
                    node.transformations.len()
                )),
                timestamp: now,
            });
        }

        if let Some(report) = &node.validation_report {
            for error in &report.errors {
                let context = format_validation_context(error);

                errors.push(PipelineError {
                    node_id: node.id.to_string(),
                    node_name: node.name.clone(),
                    node_index,
                    error_type: ErrorType::Validation,
                    message: error.message().to_string(),
                    context,
                    timestamp: now,
                });
            }
        }
    }

    errors
}

/// Format context string for a validation error record.
fn format_validation_context(error: &ValidationErrorRecord) -> Option<String> {
    match error {
        ValidationErrorRecord::RowLevel {
            row, column, value, ..
        } => Some(format!(
            "Row {}, Column: {}, Value: {}",
            row.map(|r| r.saturating_add(ZERO_BASED_ROW_DISPLAY_OFFSET_ROWS))
                .map(|r| r.to_string())
                .unwrap_or_else(|| "unknown".to_string()),
            column,
            value.as_deref().unwrap_or("N/A")
        )),
        ValidationErrorRecord::AggregateLevel {
            group_by_values,
            affected_rows,
            ..
        } => Some(format!(
            "Group: {:?}, Affected rows: {}",
            group_by_values,
            affected_rows.len()
        )),
    }
}

/// Group errors by their `ErrorType`, returning only non-empty groups.
/// Groups are returned in a fixed order: Execution, Validation, TypeConversion.
pub fn group_errors_by_type(errors: &[PipelineError]) -> Vec<ErrorGroupData> {
    let type_configs: &[(ErrorType, &str, &str)] = &[
        (ErrorType::Execution, "Execution Errors", "⚙️"),
        (ErrorType::Validation, "Validation Errors", "🔍"),
        (ErrorType::TypeConversion, "Type Conversion Errors", "🔄"),
    ];
    debug_assert_eq!(type_configs.len(), ERROR_GROUP_TYPE_COUNT);
    debug_assert!(
        !type_configs.is_empty(),
        "error groups must have display metadata"
    );

    type_configs
        .iter()
        .filter_map(|(error_type, title, icon)| {
            let group: Vec<_> = errors
                .iter()
                .filter(|e| e.error_type == *error_type)
                .cloned()
                .collect();
            if group.is_empty() {
                None
            } else {
                Some(ErrorGroupData {
                    title,
                    icon,
                    errors: group,
                })
            }
        })
        .collect()
}

/// Get contextual suggestions for an error type.
/// Pure function: returns static suggestion strings.
pub fn error_suggestions(error_type: &ErrorType) -> Vec<&'static str> {
    match error_type {
        ErrorType::Execution => vec![
            "Check if the column names are correct",
            "Verify the transformation parameters",
            "Ensure input data has the required columns",
        ],
        ErrorType::Validation => vec![
            "Review the validation rules",
            "Check the data at the specified row",
            "Consider adjusting validation thresholds",
        ],
        ErrorType::TypeConversion => vec![
            "Check the source data type",
            "Use appropriate type conversion transformations",
            "Handle null values before conversion",
        ],
    }
}

/// Format errors as CSV content for export.
pub fn format_error_report_csv(errors: &[PipelineError]) -> String {
    let estimated_capacity_bytes = CSV_HEADER_CAPACITY_BYTES
        .saturating_add(errors.len().saturating_mul(CSV_ERROR_ROW_CAPACITY_BYTES));
    let mut csv = String::with_capacity(estimated_capacity_bytes);
    csv.push_str(CSV_HEADER);
    debug_assert!(csv.starts_with(CSV_HEADER), "CSV header must be first");
    debug_assert!(
        csv.capacity() >= estimated_capacity_bytes,
        "CSV capacity must match estimate"
    );

    for error in errors {
        csv.push_str(&format!(
            "\"{}\",\"{:?}\",\"{}\",\"{}\",\"{}\"\n",
            error.node_name.replace('"', "\"\""),
            error.error_type,
            error.message.replace('"', "\"\""),
            error
                .context
                .as_ref()
                .unwrap_or(&String::new())
                .replace('"', "\"\""),
            error.timestamp.format("%Y-%m-%d %H:%M:%S")
        ));
    }

    csv
}
