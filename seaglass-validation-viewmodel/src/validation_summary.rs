//! Functional core: validation summary formatting for CLI output.
//!
//! Pure functions that take validation reports, extract durable summary facts,
//! and produce human-readable summary strings. No I/O — callers print to stderr
//! or wherever.

use seaglass_types::pipeline::validation_report::{
    ValidationReport, ValidationReportBoundaryError, ValidationReportBoundaryOwner,
    ValidationReportSummaryFacts,
};
use std::fmt::{self, Write};

const SUMMARY_BUFFER_CAPACITY: usize = 512;
const FIELD_VALIDATION_SUMMARY: &str = "validation_summary";
const REASON_FORMATTER_WRITE_FAILED: &str = "formatter write failed";

/// Summary facts for one display node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationSummaryNodeFacts {
    /// Display name selected by the caller.
    pub node_name: String,
    /// Durable facts extracted from the shared report contract.
    pub facts: ValidationReportSummaryFacts,
}

/// Collect checked report facts for the validation summary adapter.
pub fn collect_validation_summary_facts(
    nodes: &[(String, &ValidationReport)],
) -> Result<Vec<ValidationSummaryNodeFacts>, ValidationReportBoundaryError> {
    let mut active_nodes = Vec::new();

    for (node_name, report) in nodes {
        let facts = report.try_summary_facts()?;
        if facts.has_violations() {
            active_nodes.push(ValidationSummaryNodeFacts {
                node_name: node_name.clone(),
                facts,
            });
        }
    }

    Ok(active_nodes)
}

/// Fallible formatter that surfaces contract/fact and formatter diagnostics.
pub fn try_format_validation_summary(
    nodes: &[(String, &ValidationReport)],
) -> Result<Option<String>, ValidationReportBoundaryError> {
    let facts = collect_validation_summary_facts(nodes)?;
    format_validation_summary_facts(&facts)
}

/// Compatibility wrapper for existing callers.
///
/// Returns `None` for clean reports and for invalid compatibility inputs. Call
/// `try_format_validation_summary` when ownership diagnostics are required.
pub fn format_validation_summary(nodes: &[(String, &ValidationReport)]) -> Option<String> {
    try_format_validation_summary(nodes).ok().flatten()
}

/// Format already-checked summary facts.
pub fn format_validation_summary_facts(
    nodes: &[ValidationSummaryNodeFacts],
) -> Result<Option<String>, ValidationReportBoundaryError> {
    if nodes.is_empty() {
        return Ok(None);
    }

    let mut buf = String::with_capacity(SUMMARY_BUFFER_CAPACITY);
    write_validation_summary_facts(&mut buf, nodes)?;
    Ok(Some(buf))
}

/// Write summary facts into any `fmt::Write` adapter.
pub fn write_validation_summary_facts(
    writer: &mut impl Write,
    nodes: &[ValidationSummaryNodeFacts],
) -> Result<(), ValidationReportBoundaryError> {
    write_summary(writer, nodes).map_err(|_| formatter_boundary_error())
}

fn write_summary(writer: &mut impl Write, nodes: &[ValidationSummaryNodeFacts]) -> fmt::Result {
    append_line(writer, format_args!("Validation Summary:\n"))?;

    let mut total_errors = 0usize;
    let mut total_warnings = 0usize;

    for node in nodes {
        append_line(writer, format_args!("  Node \"{}\":\n", node.node_name))?;

        for (condition, count) in &node.facts.error_conditions {
            append_line(
                writer,
                format_args!("    ✗ {condition}: {count} violation(s)\n"),
            )?;
        }

        for warning in &node.facts.warnings {
            append_line(writer, format_args!("    ⚠ {warning}\n"))?;
        }

        total_errors = total_errors.saturating_add(node.facts.issue_counts.errors);
        total_warnings = total_warnings.saturating_add(node.facts.issue_counts.warnings);
    }

    let node_count = nodes.len();
    let total_violations = total_errors.saturating_add(total_warnings);
    append_line(
        writer,
        format_args!(
            "\n  {total_violations} violation(s) across {node_count} node(s) ({total_errors} error(s), {total_warnings} warning(s))\n",
        ),
    )?;

    Ok(())
}

fn append_line(buf: &mut impl Write, args: std::fmt::Arguments<'_>) -> fmt::Result {
    buf.write_fmt(args)
}

fn formatter_boundary_error() -> ValidationReportBoundaryError {
    ValidationReportBoundaryError::new(
        ValidationReportBoundaryOwner::Formatter,
        FIELD_VALIDATION_SUMMARY,
        REASON_FORMATTER_WRITE_FAILED,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_types::pipeline::validation_error::ValidationErrorRecord;

    const FIELD_NODE_ID: &str = "node_id";
    const EXPECTED_SINGLE_ERROR_COUNT: usize = 1;

    #[test]
    fn no_violations_returns_none() {
        let report = ValidationReport::new();
        let nodes = vec![("Clean".to_string(), &report)];

        assert!(format_validation_summary(&nodes).is_none());
        assert!(expect_summary_result(&nodes).is_none());
    }

    #[test]
    fn empty_nodes_returns_none() {
        let nodes: Vec<(String, &ValidationReport)> = vec![];

        assert!(format_validation_summary(&nodes).is_none());
        assert!(expect_summary_result(&nodes).is_none());
    }

    #[test]
    fn single_error_formats_correctly() {
        let mut report = ValidationReport::new();
        report.add_error("test error".to_string());
        let nodes = vec![("Validate".to_string(), &report)];
        let summary = expect_formatted_summary(&nodes);

        assert!(summary.contains("Node \"Validate\""));
        assert!(summary.contains("1 violation(s)"));
        assert!(summary.contains("1 error(s)"));
    }

    #[test]
    fn warnings_included() {
        let mut report = ValidationReport::new();
        report.add_warning("some warning".to_string());
        let nodes = vec![("Check".to_string(), &report)];
        let summary = expect_formatted_summary(&nodes);

        assert!(summary.contains("⚠ some warning"));
        assert!(summary.contains("0 error(s), 1 warning(s)"));
    }

    #[test]
    fn summary_adapter_uses_checked_contract_facts() {
        let mut report = ValidationReport::new();
        report.add_error("test error".to_string());
        let nodes = vec![("Validate".to_string(), &report)];

        let facts = expect_collected_facts(&nodes);

        assert_eq!(facts.len(), EXPECTED_SINGLE_ERROR_COUNT);
        assert_eq!(facts[0].node_name, "Validate");
        assert_eq!(
            facts[0].facts.issue_counts.errors,
            EXPECTED_SINGLE_ERROR_COUNT
        );
    }

    #[test]
    fn invalid_record_surfaces_contract_error_and_compatibility_returns_none() {
        let mut report = ValidationReport::new();
        report.errors.push(invalid_empty_node_id_error());
        let nodes = vec![("Validate".to_string(), &report)];

        let error = expect_summary_error(&nodes);

        assert_eq!(error.owner(), ValidationReportBoundaryOwner::Contract);
        assert_eq!(error.field(), FIELD_NODE_ID);
        assert!(format_validation_summary(&nodes).is_none());
    }

    #[test]
    fn formatter_failures_report_formatter_owner() {
        let mut report = ValidationReport::new();
        report.add_error("test error".to_string());
        let nodes = vec![("Validate".to_string(), &report)];
        let facts = expect_collected_facts(&nodes);
        let mut writer = FailingWriter;

        let error = match write_validation_summary_facts(&mut writer, &facts) {
            Ok(()) => panic!("expected formatter failure"),
            Err(error) => error,
        };

        assert_eq!(error.owner(), ValidationReportBoundaryOwner::Formatter);
        assert_eq!(error.field(), FIELD_VALIDATION_SUMMARY);
        assert_eq!(error.reason(), REASON_FORMATTER_WRITE_FAILED);
    }

    struct FailingWriter;

    impl Write for FailingWriter {
        fn write_str(&mut self, _s: &str) -> fmt::Result {
            Err(fmt::Error)
        }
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

    fn expect_summary_result(nodes: &[(String, &ValidationReport)]) -> Option<String> {
        match try_format_validation_summary(nodes) {
            Ok(summary) => summary,
            Err(error) => panic!("expected summary result, got {error}"),
        }
    }

    fn expect_formatted_summary(nodes: &[(String, &ValidationReport)]) -> String {
        match expect_summary_result(nodes) {
            Some(summary) => summary,
            None => panic!("expected formatted summary"),
        }
    }

    fn expect_collected_facts(
        nodes: &[(String, &ValidationReport)],
    ) -> Vec<ValidationSummaryNodeFacts> {
        match collect_validation_summary_facts(nodes) {
            Ok(facts) => facts,
            Err(error) => panic!("expected summary facts, got {error}"),
        }
    }

    fn expect_summary_error(
        nodes: &[(String, &ValidationReport)],
    ) -> ValidationReportBoundaryError {
        match try_format_validation_summary(nodes) {
            Ok(summary) => panic!("expected summary error, got {summary:?}"),
            Err(error) => error,
        }
    }
}
