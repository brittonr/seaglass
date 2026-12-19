//! Validation report types and functionality.
//!
//! Pure report contract data, mutation helpers, checked facts, and legacy
//! compatibility formatting. Selected display formatting lives in owner adapters.
//! Polars-dependent methods (to_dataframe) and I/O functions (write_report_*) stay
//! in seaglass-core.

use super::validation_error::{
    hash_error_record, row_index_to_key, RowLevelErrorParams, ValidationErrorRecord,
};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::hash::{Hash, Hasher};

/// The parts of the row warning a `warn`-mode rule records.
///
/// `Validation '<rule>' failed at row <row> (column: <column>): <message>`
///
/// The reports carry warnings as text, so the CSV and key-value formatters parse this shape
/// back into columns; keep the producer and this parser together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailedRowWarning<'a> {
    /// The rule's name.
    pub rule_name: &'a str,
    /// Zero-based row the rule failed on.
    pub row: usize,
    /// Column the rule checked.
    pub column: &'a str,
    /// The rule's message, without the location prefix.
    pub message: &'a str,
}

/// Text that introduces a failed-row warning.
const WARNING_NAME_PREFIX: &str = "Validation '";
/// Text between a rule's name and its row number.
const WARNING_ROW_MARKER: &str = "' failed at row ";
/// Text that follows the row number.
const WARNING_COLUMN_MARKER: &str = " (column: ";
/// Text between the column and the rule's message.
const WARNING_MESSAGE_MARKER: &str = "): ";

/// Functional core: the warning a `warn`-mode rule records for one failed row.
pub fn format_failed_row_warning(rule_name: &str, row: usize, column: &str, message: &str) -> String {
    format!(
        "{WARNING_NAME_PREFIX}{rule_name}{WARNING_ROW_MARKER}{row}{WARNING_COLUMN_MARKER}{column}{WARNING_MESSAGE_MARKER}{message}"
    )
}

/// Functional core: split a [`format_failed_row_warning`] string back into its parts.
///
/// Returns `None` for any other text. The first `): ` after the column name ends the column,
/// so a column name that itself contains `): ` would split early.
pub fn parse_failed_row_warning(warning: &str) -> Option<FailedRowWarning<'_>> {
    let rest = warning.strip_prefix(WARNING_NAME_PREFIX)?;
    let (rule_name, rest) = rest.split_once(WARNING_ROW_MARKER)?;
    let (row, rest) = rest.split_once(WARNING_COLUMN_MARKER)?;
    let row = row.parse::<usize>().ok()?;
    let (column, message) = rest.split_once(WARNING_MESSAGE_MARKER)?;
    Some(FailedRowWarning {
        rule_name,
        row,
        column,
        message,
    })
}

/// Text that separates an aggregate/execution warning's rule name from its message.
const WARNING_MESSAGE_SEPARATOR: &str = "': ";

/// Functional core: the rule name a text-recorded warning names.
///
/// Row warnings are parsed by [`parse_failed_row_warning`]; other warnings (an aggregate
/// rule's group finding, an execution note) are recorded as `Validation '<rule>': <message>`.
pub fn parse_warning_rule_name(warning: &str) -> Option<&str> {
    let rest = warning.strip_prefix(WARNING_NAME_PREFIX)?;
    let (rule_name, _) = rest.split_once(WARNING_MESSAGE_SEPARATOR)?;
    (!rule_name.is_empty()).then_some(rule_name)
}

/// A non-allocating adapter for hashing borrowed report fields into BLAKE3.
struct ReportHasher(blake3::Hasher);

impl Hasher for ReportHasher {
    fn finish(&self) -> u64 {
        let digest = self.0.finalize();
        let bytes = digest.as_bytes();
        u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ])
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }
}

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
    /// Detailed error/warning examples omitted from this summary.
    pub omitted_issue_counts: ValidationReportIssueCounts,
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
    /// Exact cumulative count when `errors` contains only bounded samples.
    cumulative_error_count: Option<usize>,
    /// Exact cumulative count when `warnings` contains only bounded samples.
    cumulative_warning_count: Option<usize>,
    /// Exact per-expression error totals when error details are sampled.
    cumulative_error_conditions: Option<BTreeMap<String, usize>>,
    /// Rows the rules were evaluated on; summed across absorbed chunks, so it is also the
    /// offset of the next chunk's first row.
    rows_checked: usize,
}

impl ValidationReport {
    /// Create a new empty validation report
    pub fn new() -> Self {
        Self {
            errors: Vec::new(),
            warnings: Vec::new(),
            cumulative_error_count: None,
            cumulative_warning_count: None,
            cumulative_error_conditions: None,
            rows_checked: 0,
        }
    }

    /// Rows the rules were evaluated on (summed across absorbed chunks).
    pub fn rows_checked(&self) -> usize {
        self.rows_checked
    }

    /// Record how many rows the rules were evaluated on.
    pub fn set_rows_checked(&mut self, rows: usize) {
        self.rows_checked = rows;
    }

    /// Shift every structured row position by `offset`, for a report computed on a chunk
    /// that starts `offset` rows into its input. Warning texts are left to their producer.
    pub fn offset_rows(&mut self, offset: usize) {
        if offset == 0 {
            return;
        }
        let shift = |position: &mut usize| *position = position.saturating_add(offset);
        for error in &mut self.errors {
            match error {
                ValidationErrorRecord::RowLevel {
                    row, original_row, ..
                } => {
                    row.iter_mut().for_each(shift);
                    original_row.iter_mut().for_each(shift);
                }
                ValidationErrorRecord::AggregateLevel {
                    affected_rows,
                    affected_original_rows,
                    ..
                } => {
                    affected_rows.iter_mut().for_each(shift);
                    affected_original_rows.iter_mut().for_each(shift);
                }
            }
        }
    }

    /// Content fingerprint for incremental Run; includes bounded cumulative facts.
    pub(crate) fn content_digest(&self) -> blake3::Hash {
        let Self {
            errors,
            warnings,
            cumulative_error_count,
            cumulative_warning_count,
            cumulative_error_conditions,
            // The input frame's identity already covers how many rows were checked.
            rows_checked: _,
        } = self;
        if errors.is_empty()
            && warnings.is_empty()
            && cumulative_error_count.is_none()
            && cumulative_warning_count.is_none()
            && cumulative_error_conditions.is_none()
        {
            return blake3::Hash::from([0; blake3::OUT_LEN]);
        }
        let mut hasher = ReportHasher(blake3::Hasher::new());
        errors.len().hash(&mut hasher);
        for error in errors {
            hash_error_record(error, &mut hasher);
        }
        warnings.hash(&mut hasher);
        cumulative_error_count.hash(&mut hasher);
        cumulative_warning_count.hash(&mut hasher);
        cumulative_error_conditions.hash(&mut hasher);
        hasher.0.finalize()
    }

    /// Return durable issue counts without presentation decisions.
    pub fn issue_counts(&self) -> ValidationReportIssueCounts {
        ValidationReportIssueCounts {
            errors: self.cumulative_error_count.unwrap_or(self.errors.len()),
            warnings: self.cumulative_warning_count.unwrap_or(self.warnings.len()),
        }
    }

    /// Absorb one chunk while retaining at most `sample_limit` issue examples per kind.
    pub fn absorb_bounded(&mut self, chunk: ValidationReport, sample_limit: usize) {
        let previous = self.issue_counts();
        let current = chunk.issue_counts();
        if self.cumulative_error_conditions.is_none() {
            let mut conditions = BTreeMap::new();
            count_error_conditions(&mut conditions, &self.errors);
            self.cumulative_error_conditions = Some(conditions);
        }
        let conditions = self
            .cumulative_error_conditions
            .as_mut()
            .expect("bounded report initializes condition counts");
        if let Some(chunk_conditions) = &chunk.cumulative_error_conditions {
            for (condition, count) in chunk_conditions {
                add_condition_count(conditions, condition, *count);
            }
        } else {
            count_error_conditions(conditions, &chunk.errors);
        }
        self.cumulative_error_count = Some(previous.errors.saturating_add(current.errors));
        self.cumulative_warning_count = Some(previous.warnings.saturating_add(current.warnings));
        self.rows_checked = self.rows_checked.saturating_add(chunk.rows_checked);
        let remaining_errors = sample_limit.saturating_sub(self.errors.len());
        let remaining_warnings = sample_limit.saturating_sub(self.warnings.len());
        self.errors.extend(chunk.errors.into_iter().take(remaining_errors));
        self.warnings
            .extend(chunk.warnings.into_iter().take(remaining_warnings));
    }

    /// Record the exact issue totals of a report whose detail lists hold only the first
    /// findings (collection limits stopped adding records): `issue_counts`,
    /// `omitted_issue_counts`, and `error_count_for_condition` then describe every
    /// finding, not only the recorded ones. Totals smaller than the recorded lists are
    /// raised to them.
    pub fn record_issue_totals(
        &mut self,
        totals: ValidationReportIssueCounts,
        error_conditions: BTreeMap<String, usize>,
    ) {
        self.cumulative_error_count = Some(totals.errors.max(self.errors.len()));
        self.cumulative_warning_count = Some(totals.warnings.max(self.warnings.len()));
        self.cumulative_error_conditions = Some(error_conditions);
    }

    /// Number of issue details omitted from this bounded sample.
    pub fn omitted_issue_counts(&self) -> ValidationReportIssueCounts {
        let total = self.issue_counts();
        ValidationReportIssueCounts {
            errors: total.errors.saturating_sub(self.errors.len()),
            warnings: total.warnings.saturating_sub(self.warnings.len()),
        }
    }

    /// Count violations for one validation expression.
    pub fn error_count_for_condition(&self, condition: &str) -> usize {
        self.cumulative_error_conditions.as_ref().map_or_else(
            || self.errors.iter().filter(|error| error.condition() == condition).count(),
            |conditions| conditions.get(condition).copied().unwrap_or(0),
        )
    }

    /// Extract checked summary facts for display adapters.
    pub fn try_summary_facts(
        &self,
    ) -> Result<ValidationReportSummaryFacts, ValidationReportBoundaryError> {
        let mut error_conditions = self.cumulative_error_conditions.clone().unwrap_or_default();
        for error in &self.errors {
            validate_error_record_fact(error)?;
        }
        if self.cumulative_error_conditions.is_none() {
            count_error_conditions(&mut error_conditions, &self.errors);
        }

        for warning in &self.warnings {
            validate_warning_fact(warning)?;
        }

        Ok(ValidationReportSummaryFacts {
            error_conditions,
            warnings: self.warnings.clone(),
            issue_counts: self.issue_counts(),
            omitted_issue_counts: self.omitted_issue_counts(),
        })
    }

    /// Add a structured validation error
    pub fn add_error_record(&mut self, error: ValidationErrorRecord) {
        debug_assert!(!error.node_id().is_empty(), "error node_id cannot be empty");
        debug_assert!(
            !error.node_name().is_empty(),
            "error node_name cannot be empty"
        );

        let initial_count = self.errors.len();
        if let Some(total) = self.cumulative_error_count.as_mut() {
            *total = total.saturating_add(1);
        }
        if let Some(conditions) = self.cumulative_error_conditions.as_mut() {
            add_condition_count(conditions, error.condition(), 1);
        }
        self.errors.push(error);
        let expected_error_count = initial_count.saturating_add(1);

        debug_assert_eq!(
            self.errors.len(),
            expected_error_count,
            "error count should increase by 1"
        );
    }

    /// Add a simple error message (backward compatibility)
    pub fn add_error(&mut self, message: String) {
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

        debug_assert_eq!(
            self.errors.len(),
            expected_error_count,
            "error count should increase by 1"
        );
    }

    /// Add a warning message
    pub fn add_warning(&mut self, message: String) {
        debug_assert!(!message.is_empty(), "warning message cannot be empty");
        debug_assert!(
            !message.trim().is_empty(),
            "warning message cannot be only whitespace"
        );

        let initial_count = self.warnings.len();
        if let Some(total) = self.cumulative_warning_count.as_mut() {
            *total = total.saturating_add(1);
        }
        self.warnings.push(message);
        let expected_warning_count = initial_count.saturating_add(1);

        debug_assert_eq!(
            self.warnings.len(),
            expected_warning_count,
            "warning count should increase by 1"
        );
    }

    /// Merge another report into this one
    pub fn merge(&mut self, other: &ValidationReport) {
        let self_counts = self.issue_counts();
        let other_counts = other.issue_counts();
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

        if self.cumulative_error_conditions.is_some() || other.cumulative_error_conditions.is_some() {
            let mut conditions = self.cumulative_error_conditions.take().unwrap_or_else(|| {
                let mut conditions = BTreeMap::new();
                count_error_conditions(&mut conditions, &self.errors);
                conditions
            });
            if let Some(other_conditions) = &other.cumulative_error_conditions {
                for (condition, count) in other_conditions {
                    add_condition_count(&mut conditions, condition, *count);
                }
            } else {
                count_error_conditions(&mut conditions, &other.errors);
            }
            self.cumulative_error_conditions = Some(conditions);
        }
        self.errors.extend(other.errors.clone());
        if self.cumulative_error_count.is_some() || other.cumulative_error_count.is_some() {
            self.cumulative_error_count =
                Some(self_counts.errors.saturating_add(other_counts.errors));
        }
        if self.cumulative_warning_count.is_some() || other.cumulative_warning_count.is_some() {
            self.cumulative_warning_count =
                Some(self_counts.warnings.saturating_add(other_counts.warnings));
        }
        self.warnings.extend(other.warnings.clone());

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
        self.issue_counts().errors > 0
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

        let omitted = self.omitted_issue_counts();
        if omitted.has_violations() {
            push_line(
                &mut buf,
                format!(
                    "Validation details truncated: {} additional errors and {} additional warnings; exact totals are retained.",
                    omitted.errors, omitted.warnings
                ),
            );
        }
        if !self.issue_counts().has_violations() {
            push_line(&mut buf, "Validation passed successfully!");
        }

        buf
    }

    /// Functional core: format log entries as structured data.
    /// Returns a list of `LogEntry` values. The imperative shell is responsible
    /// for dispatching them to the tracing system.
    pub fn format_log_entries(&self, pipeline_name: &str) -> Vec<LogEntry> {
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
        let omitted = self.omitted_issue_counts();
        if omitted.has_violations() {
            entries.push(LogEntry {
                level: LogLevel::Warn,
                message: format!(
                    "Validation details truncated: {} additional errors and {} additional warnings",
                    omitted.errors, omitted.warnings
                ),
            });
        }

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
        if !self.issue_counts().has_violations() {
            entries.push(LogEntry {
                level: LogLevel::Info,
                message: format!("Validation passed successfully for pipeline '{pipeline_name}'"),
            });
        }
    }

    /// Functional core: format validation errors as a KV-format string.
    /// The caller provides the timestamp; no I/O is performed.
    pub fn format_kv(&self, timestamp: &str) -> String {
        let mut buf = String::new();

        // A warn-only run has no error records, so naming the file after errors was misleading.
        let heading = if self.errors.is_empty() && !self.warnings.is_empty() {
            "Validation Warnings"
        } else {
            "Validation Errors"
        };
        push_line(&mut buf, format!("# {heading} - {timestamp}"));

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
                            escape_kv_text(error.node_id()),
                            escape_kv_text(error.node_name()),
                            escape_kv_text(column),
                            row.map_or("null".to_string(), |row_index| row_index.to_string()),
                            original_row
                                .map_or("null".to_string(), |row_index| row_index.to_string()),
                            escape_kv_text(value.as_deref().unwrap_or("null")),
                            escape_kv_text(error.condition()),
                            escape_kv_text(error.message())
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
                            "type=\"aggregate\" node_id=\"{}\" node_name=\"{}\" group=\"{}\" affected_rows={} aggregate_values=\"{}\" condition=\"{}\" message=\"{}\"",
                            escape_kv_text(error.node_id()),
                            escape_kv_text(error.node_name()),
                            escape_kv_text(&format_group_by_values(group_by_values)),
                            affected_rows.len(),
                            escape_kv_text(&format_group_by_values(aggregate_values)),
                            escape_kv_text(error.condition()),
                            escape_kv_text(error.message())
                        ),
                    );
                }
            }
        }

        if !self.warnings.is_empty() {
            // The file heading already names warnings when there are no error records.
            if heading != "Validation Warnings" {
                push_line(&mut buf, "");
                push_line(&mut buf, "# Validation Warnings");
            }
            for warning in &self.warnings {
                push_line(
                    &mut buf,
                    format_warning_kv_line(warning),
                );
            }
        }

        let omitted = self.omitted_issue_counts();
        if omitted.has_violations() {
            push_line(
                &mut buf,
                format!(
                    "type=\"truncation\" omitted_errors={} omitted_warnings={} total_errors={} total_warnings={}",
                    omitted.errors,
                    omitted.warnings,
                    self.issue_counts().errors,
                    self.issue_counts().warnings
                ),
            );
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

        let omitted_errors = self.omitted_issue_counts().errors;
        if omitted_errors > 0 {
            summary.insert(
                ("[omitted validation details]".to_string(), "[all columns]".to_string()),
                u32::try_from(omitted_errors).unwrap_or(u32::MAX),
            );
        }

        summary
    }

    /// Summary keyed by node name, column label, and node id.
    ///
    /// [`Self::summary`] keys by node name, which is not unique; a display block that groups
    /// by this map keeps two same-named nodes apart. The key order sorts a name's columns
    /// together and its same-named nodes by id.
    pub fn summary_by_node_identity(&self) -> BTreeMap<(String, String, String), u32> {
        let mut summary = BTreeMap::new();

        for error in &self.errors {
            let column = match error {
                ValidationErrorRecord::RowLevel { column, .. } => column.clone(),
                ValidationErrorRecord::AggregateLevel {
                    group_by_values, ..
                } => format!("aggregate:{}", format_group_by_values(group_by_values)),
            };
            let key = (
                error.node_name().to_string(),
                column,
                error.node_id().to_string(),
            );
            let entry = summary.entry(key).or_insert(0u32);
            *entry = entry.saturating_add(1);
        }

        let omitted_errors = self.omitted_issue_counts().errors;
        if omitted_errors > 0 {
            summary.insert(
                (
                    "[omitted validation details]".to_string(),
                    "[all columns]".to_string(),
                    String::new(),
                ),
                u32::try_from(omitted_errors).unwrap_or(u32::MAX),
            );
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

    // Row keys are the enumerated row indices, matching the displayed rows.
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
    /// Returns `HashMap<(row_key, column), (Vec<error_messages>, Option<color>)>`.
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

fn add_condition_count(conditions: &mut BTreeMap<String, usize>, condition: &str, count: usize) {
    if let Some(total) = conditions.get_mut(condition) {
        *total = total.saturating_add(count);
    } else {
        conditions.insert(condition.to_string(), count);
    }
}

fn count_error_conditions(
    conditions: &mut BTreeMap<String, usize>,
    errors: &[ValidationErrorRecord],
) {
    for error in errors {
        add_condition_count(conditions, error.condition(), 1);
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

/// Pure: one key-value line for a warning, with the row and column the text carries.
fn format_warning_kv_line(warning: &str) -> String {
    match parse_failed_row_warning(warning) {
        Some(parsed) => format!(
            "type=\"warning\" rule=\"{}\" column=\"{}\" row={} original_row={} message=\"{}\"",
            escape_kv_text(parsed.rule_name),
            escape_kv_text(parsed.column),
            parsed.row,
            parsed.row,
            escape_kv_text(parsed.message)
        ),
        None => match parse_warning_rule_name(warning) {
            Some(rule) => format!(
                "type=\"warning\" rule=\"{}\" message=\"{}\"",
                escape_kv_text(rule),
                escape_kv_text(warning)
            ),
            None => format!("type=\"warning\" message=\"{}\"", escape_kv_text(warning)),
        },
    }
}

/// Escape text for a double-quoted key-value field so a record never spans lines
/// and the field reads back unchanged: backslash, quote, control characters, and
/// the Unicode line and paragraph separators become escapes.
fn escape_kv_text(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for character in input.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            _ if character.is_control() || matches!(character, '\u{2028}' | '\u{2029}') => {
                escaped.extend(character.escape_default());
            }
            _ => escaped.push(character),
        }
    }
    escaped
}

// Report publication lives in seaglass-validation-io. Polars DataFrame
// conversion remains in seaglass-pipeline as a backend adapter.

#[cfg(test)]
mod tests {
    #[test]
    fn failed_row_warnings_round_trip_through_the_parser() {
        let warning = format_failed_row_warning("age_nonnegative", 12, "age", "Age cannot be negative");
        let parsed = parse_failed_row_warning(&warning).expect("formatted warning should parse");
        assert_eq!(parsed.rule_name, "age_nonnegative");
        assert_eq!(parsed.row, 12);
        assert_eq!(parsed.column, "age");
        assert_eq!(parsed.message, "Age cannot be negative");

        // A message keeps its own punctuation and newlines.
        let tricky = format_failed_row_warning("r", 0, "note", "say \"hi\", then\nbye");
        let parsed = parse_failed_row_warning(&tricky).expect("tricky warning should parse");
        assert_eq!(parsed.message, "say \"hi\", then\nbye");

        // Any other text is not a failed-row warning.
        assert!(parse_failed_row_warning("plain warning").is_none());
        assert!(parse_failed_row_warning("Validation 'r' failed").is_none());
    }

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
    fn identity_summary_keeps_same_named_nodes_apart() {
        let mut report = ValidationReport::default();
        for (node_id, column) in [("a", "id"), ("a", "name"), ("b", "id")] {
            report.errors.push(ValidationErrorRecord::new_row_level(
                RowLevelErrorParams {
                    node_id: node_id.to_string(),
                    node_name: "Same".to_string(),
                    column: column.to_string(),
                    row: Some(0),
                    original_row: Some(0),
                    value: None,
                    condition: "non-empty".to_string(),
                    message: "missing".to_string(),
                    color: None,
                    tags: Vec::new(),
                },
            ));
        }

        let keys: Vec<(String, String, String)> = report
            .summary_by_node_identity()
            .into_keys()
            .collect();

        assert_eq!(
            keys,
            vec![
                ("Same".to_string(), "id".to_string(), "a".to_string()),
                ("Same".to_string(), "id".to_string(), "b".to_string()),
                ("Same".to_string(), "name".to_string(), "a".to_string()),
            ]
        );
        // The name-keyed legacy map cannot tell the two ids apart.
        assert_eq!(report.summary().values().copied().sum::<u32>(), 3);
        assert_eq!(report.summary().len(), 2);
    }

    #[test]
    fn warning_rule_names_are_read_from_aggregate_shaped_warnings() {
        assert_eq!(
            parse_warning_rule_name("Validation 'unique_id': dup id (id: 1)"),
            Some("unique_id")
        );
        // A failed-row warning is parsed by `parse_failed_row_warning`; this helper is its
        // fallback and must not mistake the row marker for the name/message separator.
        assert_eq!(
            parse_warning_rule_name("Validation 'r' failed at row 0 (column: v): bad"),
            None
        );
        assert_eq!(parse_warning_rule_name("Validation 'r' failed"), None);
        assert_eq!(parse_warning_rule_name("plain warning"), None);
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

    #[test]
    fn report_digest_covers_aggregate_values_and_bounded_facts_without_map_order() {
        let mut report = ValidationReport::new();
        let mut groups = HashMap::new();
        groups.insert("a".to_string(), "first".to_string());
        groups.insert("z".to_string(), "last".to_string());
        let mut values = HashMap::new();
        values.insert("sum".to_string(), "12".to_string());
        values.insert("count".to_string(), "2".to_string());
        report.errors.push(ValidationErrorRecord::new_aggregate_level(
            AggregateLevelErrorParams {
                node_id: "node".to_string(),
                node_name: "Node".to_string(),
                group_by_values: groups,
                affected_rows: vec![1, 3],
                affected_original_rows: vec![10, 30],
                aggregate_values: values,
                condition: "sum".to_string(),
                message: "mismatch".to_string(),
                color: None,
                tags: vec!["audit".to_string()],
            },
        ));
        let mut reordered = report.clone();
        {
            let ValidationErrorRecord::AggregateLevel {
                group_by_values,
                aggregate_values,
                ..
            } = &mut reordered.errors[0] else {
                panic!("aggregate fixture");
            };
            *group_by_values = [
                ("z".to_string(), "last".to_string()),
                ("a".to_string(), "first".to_string()),
            ]
            .into_iter()
            .collect();
            *aggregate_values = [
                ("count".to_string(), "2".to_string()),
                ("sum".to_string(), "12".to_string()),
            ]
            .into_iter()
            .collect();
        }
        assert_eq!(report.content_digest(), reordered.content_digest());
        let ValidationErrorRecord::AggregateLevel {
            aggregate_values, ..
        } = &mut reordered.errors[0] else {
            panic!("aggregate fixture");
        };
        aggregate_values.insert("sum".to_string(), "13".to_string());
        assert_ne!(report.content_digest(), reordered.content_digest());
        let mut changed_message = report.clone();
        let ValidationErrorRecord::AggregateLevel { message, .. } =
            &mut changed_message.errors[0]
        else {
            panic!("aggregate fixture");
        };
        message.replace_range(0..1, "M");
        assert_ne!(report.content_digest(), changed_message.content_digest());

        let mut bounded = ValidationReport::new();
        bounded.absorb_bounded(report.clone(), 0);
        let original = bounded.content_digest();
        bounded
            .cumulative_error_conditions
            .as_mut()
            .unwrap()
            .insert("sum".to_string(), 2);
        assert_ne!(original, bounded.content_digest());
        let mut count_changed = bounded.clone();
        count_changed.cumulative_error_count = Some(2);
        assert_ne!(bounded.content_digest(), count_changed.content_digest());
        let mut warning_count_changed = bounded.clone();
        warning_count_changed.cumulative_warning_count = Some(1);
        assert_ne!(bounded.content_digest(), warning_count_changed.content_digest());
        let mut explicitly_empty_bounded = ValidationReport::new();
        explicitly_empty_bounded.absorb_bounded(ValidationReport::new(), 0);
        assert_ne!(
            ValidationReport::new().content_digest(),
            explicitly_empty_bounded.content_digest()
        );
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

    const KV_TIMESTAMP: &str = "2026-10-29T00:00:00Z";
    const HOSTILE_TEXT: &str = "a\"b\\c\nd\re\tf\u{1b}[2Jg\u{2028}h";

    /// Decode one `key="..."` field of a key-value record the way a consumer would.
    fn kv_field(record: &str, key: &str) -> Option<String> {
        let marker = format!(" {key}=\"");
        let start = record.find(&marker)? + marker.len();
        let mut decoded = String::new();
        let mut characters = record[start..].chars();
        while let Some(character) = characters.next() {
            match character {
                '"' => return Some(decoded),
                '\\' => match characters.next()? {
                    'n' => decoded.push('\n'),
                    'r' => decoded.push('\r'),
                    't' => decoded.push('\t'),
                    'u' => {
                        assert_eq!(characters.next(), Some('{'));
                        let digits: String =
                            characters.by_ref().take_while(|d| *d != '}').collect();
                        decoded.push(char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?);
                    }
                    escaped => decoded.push(escaped),
                },
                other => decoded.push(other),
            }
        }
        None
    }

    #[test]
    fn kv_report_keeps_one_record_per_line_and_reads_back_unchanged() {
        let mut report = ValidationReport::default();
        report
            .errors
            .push(ValidationErrorRecord::new_row_level(RowLevelErrorParams {
                node_id: HOSTILE_TEXT.to_string(),
                node_name: HOSTILE_TEXT.to_string(),
                column: HOSTILE_TEXT.to_string(),
                row: Some(1),
                original_row: Some(1),
                value: Some(HOSTILE_TEXT.to_string()),
                condition: HOSTILE_TEXT.to_string(),
                message: HOSTILE_TEXT.to_string(),
                color: None,
                tags: Vec::new(),
            }));
        report.warnings.push(HOSTILE_TEXT.to_string());

        let kv = report.format_kv(KV_TIMESTAMP);

        let lines: Vec<&str> = kv.lines().collect();
        assert_eq!(
            lines.len(),
            5,
            "header, row, blank, warnings header, warning: {kv:?}"
        );
        assert!(lines[1].starts_with("type=\"row\" "), "{kv:?}");
        for field in [
            "node_id",
            "node_name",
            "column",
            "value",
            "condition",
            "message",
        ] {
            assert_eq!(
                kv_field(lines[1], field).as_deref(),
                Some(HOSTILE_TEXT),
                "{field}: {kv:?}"
            );
        }
        assert_eq!(
            kv_field(lines[4], "message").as_deref(),
            Some(HOSTILE_TEXT),
            "{kv:?}"
        );
    }

    #[test]
    fn kv_report_heading_names_warnings_when_there_are_no_errors() {
        let mut report = ValidationReport::default();
        report.warnings.push("Validation 'r' failed".to_string());

        let kv = report.format_kv(KV_TIMESTAMP);

        assert_eq!(
            kv,
            format!("# Validation Warnings - {KV_TIMESTAMP}\ntype=\"warning\" message=\"Validation 'r' failed\"\n"),
            "a warn-only report names warnings once"
        );

        report.errors.push(ValidationErrorRecord::new_row_level(RowLevelErrorParams {
            node_id: "node".to_string(),
            node_name: "Node".to_string(),
            column: "v".to_string(),
            row: Some(0),
            original_row: Some(0),
            value: Some("1".to_string()),
            condition: "v > 1".to_string(),
            message: "small".to_string(),
            color: None,
            tags: Vec::new(),
        }));
        let kv = report.format_kv(KV_TIMESTAMP);
        assert!(
            kv.starts_with(&format!("# Validation Errors - {KV_TIMESTAMP}")),
            "{kv:?}"
        );
    }

    #[test]
    fn kv_report_appends_a_warnings_section_after_errors() {
        // Errors and warnings together: the heading names errors, then a blank line and a
        // `# Validation Warnings` section carry the warning records.
        let mut report = ValidationReport::default();
        report.errors.push(ValidationErrorRecord::new_row_level(RowLevelErrorParams {
            node_id: "node".to_string(),
            node_name: "Node".to_string(),
            column: "v".to_string(),
            row: Some(0),
            original_row: Some(0),
            value: Some("1".to_string()),
            condition: "v > 1".to_string(),
            message: "small".to_string(),
            color: None,
            tags: Vec::new(),
        }));
        report
            .warnings
            .push("Validation 'w' failed at row 0 (column: v): warn".to_string());

        let kv = report.format_kv(KV_TIMESTAMP);

        assert!(
            kv.starts_with(&format!("# Validation Errors - {KV_TIMESTAMP}\ntype=\"row\"")),
            "{kv}"
        );
        assert!(
            kv.contains("\n\n# Validation Warnings\ntype=\"warning\""),
            "{kv}"
        );
    }

    #[test]
    fn kv_report_records_omitted_details_when_totals_exceed_the_records() {
        // The guide promises a `type="truncation"` line; nothing pinned its numbers.
        let mut report = ValidationReport::default();
        report.errors.push(ValidationErrorRecord::new_row_level(RowLevelErrorParams {
            node_id: "node".to_string(),
            node_name: "Node".to_string(),
            column: "v".to_string(),
            row: Some(0),
            original_row: Some(0),
            value: Some("1".to_string()),
            condition: "v > 1".to_string(),
            message: "small".to_string(),
            color: None,
            tags: Vec::new(),
        }));
        report.record_issue_totals(
            ValidationReportIssueCounts {
                errors: 5,
                warnings: 2,
            },
            BTreeMap::new(),
        );

        let kv = report.format_kv(KV_TIMESTAMP);

        assert!(
            kv.contains(
                "type=\"truncation\" omitted_errors=4 omitted_warnings=2 total_errors=5 total_warnings=2"
            ),
            "{kv}"
        );
    }

    #[test]
    fn kv_report_aggregate_records_are_sorted_and_cleanly_quoted() {
        let group_by_values = HashMap::from([
            ("zeta".to_string(), "last".to_string()),
            ("alpha".to_string(), "first".to_string()),
        ]);
        let aggregate_values = HashMap::from([("count_result".to_string(), "2".to_string())]);
        let mut report = ValidationReport::default();
        report
            .errors
            .push(ValidationErrorRecord::new_aggregate_level(
                AggregateLevelErrorParams {
                    node_id: "node".to_string(),
                    node_name: "Node".to_string(),
                    group_by_values,
                    affected_rows: vec![0, 1],
                    affected_original_rows: vec![0, 1],
                    aggregate_values,
                    condition: "COUNT(x) GROUP BY x <= 1".to_string(),
                    message: "duplicates".to_string(),
                    color: None,
                    tags: Vec::new(),
                },
            ));

        let kv = report.format_kv(KV_TIMESTAMP);

        let record = kv.lines().nth(1).unwrap_or_default();
        assert!(record.starts_with("type=\"aggregate\" "), "{kv:?}");
        assert!(record.contains(" affected_rows=2 "), "{kv:?}");
        assert_eq!(
            kv_field(record, "group").as_deref(),
            Some("{alpha: first, zeta: last}"),
            "{kv:?}"
        );
        assert_eq!(
            kv_field(record, "aggregate_values").as_deref(),
            Some("{count_result: 2}"),
            "{kv:?}"
        );
    }
}
