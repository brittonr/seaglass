//! Validation report types and functionality.
//!
//! Pure report contract data, mutation helpers, checked facts, and legacy
//! compatibility formatting. Selected display formatting lives in owner adapters.
//! Polars-dependent methods (to_dataframe) and I/O functions (write_report_*) stay
//! in seaglass-core.

use super::validation_error::{row_index_to_key, RowLevelErrorParams, ValidationErrorRecord};
use std::collections::{BTreeMap, HashMap};
use std::fmt;

const SMALL_COLLECTION_CAPACITY: usize = 2;
const REPORT_ENTRY_LIMIT: usize = 1_000_000;
const LOG_ENTRY_LIMIT: usize = 100_000;
const LOG_ENTRY_HEADER_ALLOWANCE: usize = 2;
const LOG_ENTRY_BUFFER_ALLOWANCE: usize = 1;
const LOG_ENTRY_FIXED_OVERHEAD: usize =
    LOG_ENTRY_HEADER_ALLOWANCE.saturating_add(LOG_ENTRY_BUFFER_ALLOWANCE);
const LOG_ENTRY_CAPACITY_SLACK: usize = 1;
const FIELD_NODE_ID: &str = "node_id";
const FIELD_NODE_NAME: &str = "node_name";
const FIELD_COLUMN: &str = "column";
const FIELD_CONDITION: &str = "condition";
const FIELD_MESSAGE: &str = "message";
const FIELD_WARNING: &str = "warning";
const REASON_MUST_NOT_BE_BLANK: &str = "must not be blank";

/// Log severity level for structured log entries
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
}

/// A structured log entry produced by the functional core.
/// The imperative shell dispatches these to the tracing system.
#[derive(Debug, Clone, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Boundary owner for validation report contract and adapter diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationReportBoundaryOwner {
    /// Durable shared report contract facts.
    Contract,
    /// Report mutation helpers that enforce construction invariants.
    MutationHelper,
    /// Human-readable formatter adapters.
    Formatter,
    /// Logging adapters.
    Logger,
    /// Display/UI adapters.
    DisplayAdapter,
    /// Export adapters.
    ExportAdapter,
    /// Compatibility wrappers kept for existing callers.
    CompatibilityWrapper,
}

impl fmt::Display for ValidationReportBoundaryOwner {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "Rust formatting trait methods cannot be declared const on the pinned compiler"
        )
    )]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let owner = match self {
            Self::Contract => "contract",
            Self::MutationHelper => "mutation-helper",
            Self::Formatter => "formatter",
            Self::Logger => "logger",
            Self::DisplayAdapter => "display-adapter",
            Self::ExportAdapter => "export-adapter",
            Self::CompatibilityWrapper => "compatibility-wrapper",
        };
        f.write_str(owner)
    }
}

/// Boundary diagnostic for validation report fact extraction and adapters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{owner} rejected {field}: {reason}")]
pub struct ValidationReportBoundaryError {
    owner: ValidationReportBoundaryOwner,
    field: &'static str,
    reason: &'static str,
}

impl ValidationReportBoundaryError {
    /// Create a deterministic boundary diagnostic.
    pub fn new(
        owner: ValidationReportBoundaryOwner,
        field: &'static str,
        reason: &'static str,
    ) -> Self {
        Self {
            owner,
            field,
            reason,
        }
    }

    /// The owner responsible for the rejected report behavior.
    pub fn owner(&self) -> ValidationReportBoundaryOwner {
        self.owner
    }

    /// The report field or adapter surface that failed validation.
    pub fn field(&self) -> &'static str {
        self.field
    }

    /// Stable reason text suitable for assertions and evidence.
    pub fn reason(&self) -> &'static str {
        self.reason
    }
}

/// Durable issue counts derived from a validation report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidationReportIssueCounts {
    /// Structured validation error count.
    pub errors: usize,
    /// Warning message count.
    pub warnings: usize,
}

impl ValidationReportIssueCounts {
    /// Total report issues across errors and warnings.
    pub fn total(self) -> usize {
        self.errors.saturating_add(self.warnings)
    }

    /// Whether the report contains any errors or warnings.
    pub fn has_violations(self) -> bool {
        self.total() > 0
    }
}

/// Durable facts consumed by validation summary display adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReportSummaryFacts {
    /// Error counts grouped by validation condition.
    pub error_conditions: BTreeMap<String, usize>,
    /// Warning messages in report order.
    pub warnings: Vec<String>,
    /// Error and warning counts.
    pub issue_counts: ValidationReportIssueCounts,
}

impl ValidationReportSummaryFacts {
    /// Whether the report facts contain any errors or warnings.
    pub fn has_violations(&self) -> bool {
        self.issue_counts.has_violations()
    }
}

/// Validation report containing errors and warnings
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ValidationReport {
    /// Structured validation errors
    pub errors: Vec<ValidationErrorRecord>,
    /// Simple warning messages (less structured than errors)
    pub warnings: Vec<String>,
}

impl ValidationReport {
    /// Create a new empty validation report
    pub fn new() -> Self {
        Self {
            errors: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// Return durable issue counts without presentation decisions.
    pub fn issue_counts(&self) -> ValidationReportIssueCounts {
        ValidationReportIssueCounts {
            errors: self.errors.len(),
            warnings: self.warnings.len(),
        }
    }

    /// Extract checked summary facts for display adapters.
    pub fn try_summary_facts(
        &self,
    ) -> Result<ValidationReportSummaryFacts, ValidationReportBoundaryError> {
        let mut error_conditions = BTreeMap::new();

        for error in &self.errors {
            validate_error_record_fact(error)?;
            let condition = error.condition().to_string();
            let entry = error_conditions.entry(condition).or_insert(0usize);
            *entry = entry.saturating_add(1);
        }

        for warning in &self.warnings {
            validate_warning_fact(warning)?;
        }

        Ok(ValidationReportSummaryFacts {
            error_conditions,
            warnings: self.warnings.clone(),
            issue_counts: self.issue_counts(),
        })
    }

    /// Add a structured validation error
    pub fn add_error_record(&mut self, error: ValidationErrorRecord) {
        // Tiger Style: Assert precondition - error has valid node information
        debug_assert!(!error.node_id().is_empty(), "error node_id cannot be empty");
        debug_assert!(
            !error.node_name().is_empty(),
            "error node_name cannot be empty"
        );

        let initial_count = self.errors.len();
        self.errors.push(error);
        let expected_error_count = initial_count.saturating_add(1);

        // Tiger Style: Assert postcondition - error was added
        debug_assert_eq!(
            self.errors.len(),
            expected_error_count,
            "error count should increase by 1"
        );
    }

    /// Add a simple error message (backward compatibility)
    pub fn add_error(&mut self, message: String) {
        // Tiger Style: Assert precondition - message is not empty
        debug_assert!(!message.is_empty(), "error message cannot be empty");
        debug_assert!(
            !message.trim().is_empty(),
            "error message cannot be only whitespace"
        );

        let initial_count = self.errors.len();
        self.add_error_record(ValidationErrorRecord::new_row_level(RowLevelErrorParams {
            node_id: "unknown".to_string(),
            node_name: "unknown".to_string(),
            column: "unknown".to_string(),
            row: None,
            original_row: None,
            value: None,
            condition: "unknown".to_string(),
            message,
            color: None,
            tags: Vec::with_capacity(SMALL_COLLECTION_CAPACITY),
        }));
        let expected_error_count = initial_count.saturating_add(1);

        // Tiger Style: Assert postcondition - error was added
        debug_assert_eq!(
            self.errors.len(),
            expected_error_count,
            "error count should increase by 1"
        );
    }

    /// Add a warning message
    pub fn add_warning(&mut self, message: String) {
        // Tiger Style: Assert precondition - message is not empty
        debug_assert!(!message.is_empty(), "warning message cannot be empty");
        debug_assert!(
            !message.trim().is_empty(),
            "warning message cannot be only whitespace"
        );

        let initial_count = self.warnings.len();
        self.warnings.push(message);
        let expected_warning_count = initial_count.saturating_add(1);

        // Tiger Style: Assert postcondition - warning was added
        debug_assert_eq!(
            self.warnings.len(),
            expected_warning_count,
            "warning count should increase by 1"
        );
    }

    /// Merge another report into this one
    pub fn merge(&mut self, other: &ValidationReport) {
        // Tiger Style: Assert precondition - capacity remains reasonable
        let merged_error_count = self.errors.len().saturating_add(other.errors.len());
        let merged_warning_count = self.warnings.len().saturating_add(other.warnings.len());
        debug_assert!(
            merged_error_count < REPORT_ENTRY_LIMIT,
            "merged error count should not exceed 1M"
        );
        debug_assert!(
            merged_warning_count < REPORT_ENTRY_LIMIT,
            "merged warning count should not exceed 1M"
        );

        self.errors.extend(other.errors.clone());
        self.warnings.extend(other.warnings.clone());

        // Tiger Style: Assert postcondition - counts increased correctly
        debug_assert_eq!(
            self.errors.len(),
            merged_error_count,
            "error count should increase by other's count"
        );
        debug_assert_eq!(
            self.warnings.len(),
            merged_warning_count,
            "warning count should increase by other's count"
        );
    }

    /// Check if the report has any errors
    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    /// Functional core: format the report as a human-readable string.
    /// Callers in the imperative shell are responsible for printing.
    pub fn format_report(&self) -> String {
        let mut buf = String::new();

        if !self.errors.is_empty() {
            push_line(&mut buf, "Validation Errors:");
            for (i, error) in self.errors.iter().enumerate() {
                let display_index = i.saturating_add(1);
                match error {
                    ValidationErrorRecord::RowLevel {
                        row,
                        original_row,
                        column,
                        value,
                        ..
                    } => {
                        let value_str = value.as_deref().unwrap_or("N/A");
                        let orig_row = original_row.map_or("N/A".to_string(), |r| r.to_string());
                        push_line(
                            &mut buf,
                            format!(
                                "  {}. [Node: {} ({}), Column: {}, Row: {:?} (Original: {}), Value: {}] {} ({})",
                                display_index,
                                error.node_name(),
                                error.node_id(),
                                column,
                                row,
                                orig_row,
                                value_str,
                                error.message(),
                                error.condition()
                            ),
                        );
                    }
                    ValidationErrorRecord::AggregateLevel {
                        group_by_values,
                        affected_rows,
                        aggregate_values,
                        ..
                    } => {
                        push_line(
                            &mut buf,
                            format!(
                                "  {}. [Node: {} ({}), Group: {:?}, Affected Rows: {}] {} ({})",
                                display_index,
                                error.node_name(),
                                error.node_id(),
                                group_by_values,
                                affected_rows.len(),
                                error.message(),
                                error.condition()
                            ),
                        );
                        if !aggregate_values.is_empty() {
                            push_line(
                                &mut buf,
                                format!("       Aggregate Values: {aggregate_values:?}"),
                            );
                        }
                    }
                }
            }
        }

        if !self.warnings.is_empty() {
            push_line(&mut buf, "Validation Warnings:");
            for (i, warning) in self.warnings.iter().enumerate() {
                let display_index = i.saturating_add(1);
                push_line(&mut buf, format!("  {}. {}", display_index, warning));
            }
        }

        if self.errors.is_empty() && self.warnings.is_empty() {
            push_line(&mut buf, "Validation passed successfully!");
        }

        buf
    }

    /// Functional core: format log entries as structured data.
    /// Returns a list of `LogEntry` values. The imperative shell is responsible
    /// for dispatching them to the tracing system.
    pub fn format_log_entries(&self, pipeline_name: &str) -> Vec<LogEntry> {
        // Tiger Style: Assert preconditions
        debug_assert!(!pipeline_name.is_empty(), "pipeline name cannot be empty");
        let total_entry_count = self.errors.len().saturating_add(self.warnings.len());
        debug_assert!(
            total_entry_count < LOG_ENTRY_LIMIT,
            "total entries should be reasonable (< 100k)"
        );

        // Estimate slots: 1 entry per error + 1 per warning + 2 headers + 1 buffer
        let entry_budget = total_entry_count.saturating_add(LOG_ENTRY_FIXED_OVERHEAD);
        let mut entries = Vec::with_capacity(entry_budget);

        self.format_log_entries_errors(&mut entries, pipeline_name);
        self.format_log_entries_warnings(&mut entries, pipeline_name);
        self.format_log_entries_success(&mut entries, pipeline_name);

        // Tiger Style: Assert postconditions
        debug_assert!(
            !entries.is_empty(),
            "should always return at least one entry"
        );
        debug_assert!(
            entries.len() <= entry_budget.saturating_add(LOG_ENTRY_CAPACITY_SLACK),
            "entries should not exceed estimated capacity by much"
        );

        entries
    }

    /// Helper for format_log_entries - process validation errors
    fn format_log_entries_errors(&self, entries: &mut Vec<LogEntry>, pipeline_name: &str) {
        if !self.errors.is_empty() {
            entries.push(LogEntry {
                level: LogLevel::Warn,
                message: format!("Validation Errors for pipeline '{pipeline_name}':"),
            });
            for (i, error) in self.errors.iter().enumerate() {
                let display_index = i.saturating_add(1);
                match error {
                    ValidationErrorRecord::RowLevel {
                        row,
                        original_row,
                        column,
                        value,
                        ..
                    } => {
                        let value_str = value.as_deref().unwrap_or("N/A");
                        entries.push(LogEntry {
                            level: LogLevel::Warn,
                            message: format!(
                                "  Error {}: [Node: {} ({}), Column: {}, Row: {:?} (Original: {}), Value: {}] {} ({})",
                                display_index,
                                error.node_name(),
                                error.node_id(),
                                column,
                                row,
                                original_row.map_or("N/A".to_string(), |r| r.to_string()),
                                value_str,
                                error.message(),
                                error.condition()
                            ),
                        });
                    }
                    ValidationErrorRecord::AggregateLevel {
                        group_by_values,
                        affected_rows,
                        ..
                    } => {
                        entries.push(LogEntry {
                            level: LogLevel::Warn,
                            message: format!(
                                "  Error {}: [Node: {} ({}), Group: {:?}, Affected Rows: {}] {} ({})",
                                display_index,
                                error.node_name(),
                                error.node_id(),
                                group_by_values,
                                affected_rows.len(),
                                error.message(),
                                error.condition()
                            ),
                        });
                    }
                }
            }
        }
    }

    /// Helper for format_log_entries - process validation warnings
    fn format_log_entries_warnings(&self, entries: &mut Vec<LogEntry>, pipeline_name: &str) {
        if !self.warnings.is_empty() {
            entries.push(LogEntry {
                level: LogLevel::Info,
                message: format!("Validation Warnings for pipeline '{pipeline_name}':"),
            });
            for (i, warning) in self.warnings.iter().enumerate() {
                let display_index = i.saturating_add(1);
                entries.push(LogEntry {
                    level: LogLevel::Info,
                    message: format!("  Warning {}: {}", display_index, warning),
                });
            }
        }
    }

    /// Helper for format_log_entries - add success message if no errors or warnings
    fn format_log_entries_success(&self, entries: &mut Vec<LogEntry>, pipeline_name: &str) {
        if self.errors.is_empty() && self.warnings.is_empty() {
            entries.push(LogEntry {
                level: LogLevel::Info,
                message: format!("Validation passed successfully for pipeline '{pipeline_name}'"),
            });
        }
    }

    // AIDEV-NOTE: KV format export supports log aggregation tools and monitoring systems
    /// Functional core: format validation errors as a KV-format string.
    /// The caller provides the timestamp; no I/O is performed.
    pub fn format_kv(&self, timestamp: &str) -> String {
        let mut buf = String::new();

        push_line(&mut buf, format!("# Validation Errors - {timestamp}"));

        for error in &self.errors {
            match error {
                ValidationErrorRecord::RowLevel {
                    row,
                    original_row,
                    column,
                    value,
                    ..
                } => {
                    push_line(
                        &mut buf,
                        format!(
                            "type=\"row\" node_id=\"{}\" node_name=\"{}\" column=\"{}\" row={} original_row={} value=\"{}\" condition=\"{}\" message=\"{}\"",
                            error.node_id(),
                            error.node_name(),
                            column,
                            row.map_or("null".to_string(), |row_index| row_index.to_string()),
                            original_row
                                .map_or("null".to_string(), |row_index| row_index.to_string()),
                            escape_quotes(value.as_deref().unwrap_or("null")),
                            escape_quotes(error.condition()),
                            escape_quotes(error.message())
                        ),
                    );
                }
                ValidationErrorRecord::AggregateLevel {
                    group_by_values,
                    affected_rows,
                    aggregate_values,
                    ..
                } => {
                    push_line(
                        &mut buf,
                        format!(
                            "type=\"aggregate\" node_id=\"{}\" node_name=\"{}\" group=\"{:?}\" affected_rows={} aggregate_values=\"{:?}\" condition=\"{}\" message=\"{}\"",
                            error.node_id(),
                            error.node_name(),
                            group_by_values,
                            affected_rows.len(),
                            aggregate_values,
                            escape_quotes(error.condition()),
                            escape_quotes(error.message())
                        ),
                    );
                }
            }
        }

        if !self.warnings.is_empty() {
            push_line(&mut buf, "");
            push_line(&mut buf, "# Validation Warnings");
            for warning in &self.warnings {
                push_line(
                    &mut buf,
                    format!("type=\"warning\" message=\"{}\"", escape_quotes(warning)),
                );
            }
        }

        buf
    }

    /// Get a summary of validation errors by node and column
    pub fn summary(&self) -> BTreeMap<(String, String), u32> {
        let mut summary = BTreeMap::new();

        for error in &self.errors {
            let key = match error {
                ValidationErrorRecord::RowLevel { column, .. } => {
                    (error.node_name().to_string(), column.clone())
                }
                ValidationErrorRecord::AggregateLevel {
                    group_by_values, ..
                } => (
                    error.node_name().to_string(),
                    format!("aggregate:{}", format_group_by_values(group_by_values)),
                ),
            };
            let entry = summary.entry(key).or_insert(0u32);
            *entry = entry.saturating_add(1);
        }

        summary
    }

    /// Get validation errors for a specific node by ID
    pub fn get_node_errors(&self, node_id: &str) -> Vec<&ValidationErrorRecord> {
        self.errors
            .iter()
            .filter(|e| e.node_id() == node_id)
            .collect()
    }

    // AIDEV-NOTE: Cell highlights use row indices (from enumeration) to map errors to displayed rows
    /// Get a map of cells to highlight in the UI.
    /// Returns HashMap<(row_key, column), Vec<error_messages>>.
    pub fn get_cell_highlights(&self) -> HashMap<(u64, String), Vec<String>> {
        let mut highlights = HashMap::new();

        for error in &self.errors {
            if let ValidationErrorRecord::RowLevel {
                row: Some(r),
                original_row,
                column,
                ..
            } = error
            {
                // Use original_row for UI highlighting when available, fall back to row
                let row_key = row_index_to_key(original_row.unwrap_or(*r));
                let key = (row_key, column.clone());
                highlights.entry(key).or_insert_with(Vec::new).push(format!(
                    "{}: {}",
                    error.condition(),
                    error.message()
                ));
            }
        }

        highlights
    }

    /// Get a map of cells to highlight with colors.
    /// Returns HashMap<(row_key, column), (Vec<error_messages>, Option<color>)>.
    pub fn get_cell_highlights_with_colors(
        &self,
    ) -> HashMap<(u64, String), (Vec<String>, Option<String>)> {
        let mut highlights = HashMap::new();

        for error in &self.errors {
            if let ValidationErrorRecord::RowLevel {
                row: Some(r),
                original_row,
                column,
                ..
            } = error
            {
                // Use original_row for UI highlighting when available, fall back to row
                let row_key = row_index_to_key(original_row.unwrap_or(*r));
                let key = (row_key, column.clone());
                let entry = highlights.entry(key).or_insert_with(|| {
                    (
                        Vec::with_capacity(SMALL_COLLECTION_CAPACITY),
                        error.color().map(|s| s.to_string()),
                    )
                });
                entry
                    .0
                    .push(format!("{}: {}", error.condition(), error.message()));
                // If multiple errors have different colors, prefer the first non-None color
                if entry.1.is_none() && error.color().is_some() {
                    entry.1 = error.color().map(|s| s.to_string());
                }
            }
        }

        highlights
    }

    /// Get aggregate validation affected rows with their colors.
    /// Returns HashMap<row_key, (error_messages, color)>.
    pub fn get_aggregate_row_highlights(&self) -> HashMap<u64, (Vec<String>, Option<String>)> {
        let mut highlights = HashMap::new();

        for error in &self.errors {
            if let ValidationErrorRecord::AggregateLevel {
                affected_original_rows,
                group_by_values,
                ..
            } = error
            {
                // Format group values in a more readable way.
                let error_msg = if group_by_values.is_empty() {
                    format!("• {}", error.message())
                } else {
                    let group_parts: Vec<String> = sorted_group_by_entries(group_by_values)
                        .map(|(key, value)| format!("{key}: {value}"))
                        .collect();
                    format!("• {} [{}]", error.message(), group_parts.join(", "))
                };

                for row_index in affected_original_rows {
                    let row_key = row_index_to_key(*row_index);
                    let entry = highlights.entry(row_key).or_insert_with(|| {
                        (
                            Vec::with_capacity(SMALL_COLLECTION_CAPACITY),
                            error.color().map(|s| s.to_string()),
                        )
                    });
                    entry.0.push(error_msg.clone());
                    // If multiple aggregate errors affect the same row with different colors,
                    // prefer the first non-None color
                    if entry.1.is_none() && error.color().is_some() {
                        entry.1 = error.color().map(|s| s.to_string());
                    }
                }
            }
        }

        highlights
    }
}

fn validate_error_record_fact(
    error: &ValidationErrorRecord,
) -> Result<(), ValidationReportBoundaryError> {
    validate_non_blank(
        ValidationReportBoundaryOwner::Contract,
        FIELD_NODE_ID,
        error.node_id(),
    )?;
    validate_non_blank(
        ValidationReportBoundaryOwner::Contract,
        FIELD_NODE_NAME,
        error.node_name(),
    )?;
    validate_non_blank(
        ValidationReportBoundaryOwner::Contract,
        FIELD_CONDITION,
        error.condition(),
    )?;
    validate_non_blank(
        ValidationReportBoundaryOwner::Contract,
        FIELD_MESSAGE,
        error.message(),
    )?;

    if let ValidationErrorRecord::RowLevel { column, .. } = error {
        validate_non_blank(
            ValidationReportBoundaryOwner::Contract,
            FIELD_COLUMN,
            column,
        )?;
    }

    Ok(())
}

fn validate_warning_fact(warning: &str) -> Result<(), ValidationReportBoundaryError> {
    validate_non_blank(
        ValidationReportBoundaryOwner::MutationHelper,
        FIELD_WARNING,
        warning,
    )
}

fn validate_non_blank(
    owner: ValidationReportBoundaryOwner,
    field: &'static str,
    value: &str,
) -> Result<(), ValidationReportBoundaryError> {
    if value.trim().is_empty() {
        return Err(ValidationReportBoundaryError::new(
            owner,
            field,
            REASON_MUST_NOT_BE_BLANK,
        ));
    }

    Ok(())
}

fn push_line(buf: &mut String, line: impl AsRef<str>) {
    buf.push_str(line.as_ref());
    buf.push('\n');
}

fn format_group_by_values(group_by_values: &HashMap<String, String>) -> String {
    let group_parts: Vec<String> = sorted_group_by_entries(group_by_values)
        .map(|(key, value)| format!("{key}: {value}"))
        .collect();
    format!("{{{}}}", group_parts.join(", "))
}

fn sorted_group_by_entries(
    group_by_values: &HashMap<String, String>,
) -> impl Iterator<Item = (&String, &String)> {
    let mut entries: Vec<(&String, &String)> = group_by_values.iter().collect();
    entries.sort_by_key(|(key, _)| *key);
    entries.into_iter()
}

fn escape_quotes(input: &str) -> String {
    input.replace('"', "\\\"")
}

// Report publication lives in seaglass-validation-io. Polars DataFrame
// conversion remains in seaglass-pipeline as a backend adapter.

#[cfg(test)]
mod tests {
    use super::super::validation_error::AggregateLevelErrorParams;
    use super::*;

    #[test]
    fn validation_summary_iterates_in_canonical_key_order() {
        let mut summary_source = ValidationReport::default();
        summary_source.errors.push(row_error(RowErrorFixture {
            node_name: "z-node",
            column: "z-column",
        }));
        summary_source.errors.push(row_error(RowErrorFixture {
            node_name: "a-node",
            column: "b-column",
        }));
        summary_source.errors.push(row_error(RowErrorFixture {
            node_name: "a-node",
            column: "a-column",
        }));

        let keys: Vec<(String, String)> = summary_source.summary().keys().cloned().collect();

        assert_eq!(keys.len(), 3);
        assert_eq!(
            keys,
            vec![
                ("a-node".to_string(), "a-column".to_string()),
                ("a-node".to_string(), "b-column".to_string()),
                ("z-node".to_string(), "z-column".to_string())
            ]
        );
    }

    #[test]
    fn aggregate_group_values_are_formatted_in_canonical_key_order() {
        let mut group_by_values = HashMap::new();
        group_by_values.insert("zeta".to_string(), "last".to_string());
        group_by_values.insert("alpha".to_string(), "first".to_string());

        assert_eq!(
            format_group_by_values(&group_by_values),
            "{alpha: first, zeta: last}"
        );

        let mut summary_source = ValidationReport::default();
        summary_source
            .errors
            .push(ValidationErrorRecord::new_aggregate_level(
                AggregateLevelErrorParams {
                    node_id: "node".to_string(),
                    node_name: "Node".to_string(),
                    group_by_values,
                    affected_rows: vec![0],
                    affected_original_rows: vec![0],
                    aggregate_values: HashMap::new(),
                    condition: "sum balanced".to_string(),
                    message: "mismatch".to_string(),
                    color: None,
                    tags: Vec::new(),
                },
            ));

        let summary_key = summary_source.summary().keys().next().cloned().unwrap();
        assert_eq!(
            summary_key,
            (
                "Node".to_string(),
                "aggregate:{alpha: first, zeta: last}".to_string()
            )
        );
    }

    #[test]
    fn summary_facts_expose_counts_conditions_and_warnings() {
        const EXPECTED_ERROR_COUNT: usize = 2;
        const EXPECTED_WARNING_COUNT: usize = 1;
        const EXPECTED_TOTAL_COUNT: usize = EXPECTED_ERROR_COUNT + EXPECTED_WARNING_COUNT;

        let mut report = ValidationReport::default();
        report.errors.push(row_error(RowErrorFixture {
            node_name: "node-a",
            column: "email",
        }));
        report.errors.push(row_error(RowErrorFixture {
            node_name: "node-b",
            column: "email",
        }));
        report.add_warning("review optional column".to_string());

        let facts = expect_summary_facts(&report);

        assert_eq!(facts.issue_counts.errors, EXPECTED_ERROR_COUNT);
        assert_eq!(facts.issue_counts.warnings, EXPECTED_WARNING_COUNT);
        assert_eq!(facts.issue_counts.total(), EXPECTED_TOTAL_COUNT);
        assert!(facts.has_violations());
        assert_eq!(
            facts.error_conditions.get("non-empty"),
            Some(&EXPECTED_ERROR_COUNT)
        );
        assert_eq!(facts.warnings, vec!["review optional column".to_string()]);
    }

    #[test]
    fn summary_facts_reject_empty_node_ids_as_contract_errors() {
        let mut report = ValidationReport::default();
        report.errors.push(invalid_empty_node_id_error());

        let error = expect_summary_fact_error(&report);

        assert_eq!(error.owner(), ValidationReportBoundaryOwner::Contract);
        assert_eq!(error.field(), FIELD_NODE_ID);
        assert_eq!(error.reason(), REASON_MUST_NOT_BE_BLANK);
    }

    #[test]
    fn summary_facts_reject_malformed_warnings_as_mutation_errors() {
        let mut report = ValidationReport::default();
        report.warnings.push("   ".to_string());

        let error = expect_summary_fact_error(&report);

        assert_eq!(error.owner(), ValidationReportBoundaryOwner::MutationHelper);
        assert_eq!(error.field(), FIELD_WARNING);
        assert_eq!(error.reason(), REASON_MUST_NOT_BE_BLANK);
    }

    struct RowErrorFixture<'a> {
        node_name: &'a str,
        column: &'a str,
    }

    fn row_error(fixture: RowErrorFixture<'_>) -> ValidationErrorRecord {
        ValidationErrorRecord::new_row_level(RowLevelErrorParams {
            node_id: fixture.node_name.to_string(),
            node_name: fixture.node_name.to_string(),
            column: fixture.column.to_string(),
            row: None,
            original_row: None,
            value: None,
            condition: "non-empty".to_string(),
            message: "missing".to_string(),
            color: None,
            tags: Vec::new(),
        })
    }

    fn invalid_empty_node_id_error() -> ValidationErrorRecord {
        ValidationErrorRecord::RowLevel {
            node_id: String::new(),
            node_name: "Node".to_string(),
            column: "email".to_string(),
            row: None,
            original_row: None,
            value: None,
            condition: "non-empty".to_string(),
            message: "missing".to_string(),
            color: None,
            tags: Vec::new(),
        }
    }

    fn expect_summary_facts(report: &ValidationReport) -> ValidationReportSummaryFacts {
        match report.try_summary_facts() {
            Ok(facts) => facts,
            Err(error) => panic!("expected valid report facts, got {error}"),
        }
    }

    fn expect_summary_fact_error(report: &ValidationReport) -> ValidationReportBoundaryError {
        match report.try_summary_facts() {
            Ok(facts) => panic!("expected report fact error, got {facts:?}"),
            Err(error) => error,
        }
    }
}
