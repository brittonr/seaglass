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

/// Render user-authored text (node names, conditions, messages) on one line.
///
/// The formatter's own line breaks are structural; a newline inside a pipeline-authored name
/// or expression must not add one, or it forges a summary line in the console and `--log-file`.
fn escape_line_text(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.chars().any(|character| {
        character.is_control() || matches!(character, '\u{2028}' | '\u{2029}')
    }) {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_control() || matches!(character, '\u{2028}' | '\u{2029}') {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
    std::borrow::Cow::Owned(escaped)
}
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
        // An empty name marks findings the caller cannot attribute to one node (a merged report's
        // warnings); they still count as violations, but not as a node, and they get their own
        // block so they do not read as part of the node above.
        let unattributed = node.node_name.is_empty();
        if !unattributed {
            append_line(
                writer,
                format_args!("  Node \"{}\":\n", escape_line_text(&node.node_name)),
            )?;
        }

        for (condition, count) in &node.facts.error_conditions {
            append_line(
                writer,
                format_args!(
                    "    ✗ {}: {count} violation(s)\n",
                    escape_line_text(condition)
                ),
            )?;
        }

        // An unnamed entry's error conditions belong to no node; its warnings get their own
        // header so they do not read as conditions (the header used to print before them).
        if unattributed && !node.facts.warnings.is_empty() {
            append_line(writer, format_args!("  Warnings:\n"))?;
        }

        for warning in &node.facts.warnings {
            append_line(
                writer,
                format_args!("    ⚠ {}\n", escape_line_text(warning)),
            )?;
        }

        total_errors = total_errors.saturating_add(node.facts.issue_counts.errors);
        total_warnings = total_warnings.saturating_add(node.facts.issue_counts.warnings);
    }

    let node_count = nodes
        .iter()
        .filter(|node| !node.node_name.is_empty())
        .count();
    let total_violations = total_errors.saturating_add(total_warnings);
    if node_count == 0 {
        // Warnings carry no node, so a warn-only summary has no node count to claim.
        append_line(
            writer,
            format_args!(
                "\n  {total_violations} violation(s) ({total_errors} error(s), {total_warnings} warning(s))\n",
            ),
        )?;
    } else {
        append_line(
            writer,
            format_args!(
                "\n  {total_violations} violation(s) across {node_count} node(s) ({total_errors} error(s), {total_warnings} warning(s))\n",
            ),
        )?;
    }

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
    fn unnamed_entries_print_without_a_node_header_or_node_count() {
        let mut errors = ValidationReport::new();
        errors.add_error("test error".to_string());
        let mut warnings = ValidationReport::new();
        warnings.add_warning("some warning".to_string());
        let nodes = vec![
            ("A".to_string(), &errors),
            (String::new(), &warnings),
        ];

        let summary = expect_formatted_summary(&nodes);

        assert!(summary.contains("Node \"A\""), "{summary}");
        assert!(!summary.contains("Node \"\""), "{summary}");
        assert!(summary.contains("  Warnings:"), "{summary}");
        assert!(summary.contains("2 violation(s) across 1 node(s)"), "{summary}");
        assert!(summary.contains("1 warning(s)"), "{summary}");
        let warnings_at = summary.find("  Warnings:").unwrap_or_default();
        let condition_at = summary.find("✗ test error").unwrap_or_default();
        assert!(
            condition_at < warnings_at,
            "error conditions print before the warnings header: {summary}"
        );
    }

    #[test]
    fn warn_only_summary_claims_no_node_count() {
        let mut warnings = ValidationReport::new();
        warnings.add_warning("some warning".to_string());
        let nodes = vec![(String::new(), &warnings)];

        let summary = expect_formatted_summary(&nodes);

        assert!(summary.contains("  Warnings:"), "{summary}");
        assert!(summary.contains("1 violation(s) (0 error(s), 1 warning(s))"), "{summary}");
        assert!(!summary.contains("node(s)"), "{summary}");
    }

    #[test]
    fn control_characters_in_names_and_messages_stay_on_one_line() {
        // A JSON/`.sg` pipeline can put a newline in a node name or a rule expression. The
        // summary's own line breaks are structural; an embedded one must be escaped or it
        // forges a summary/log line.
        let mut report = ValidationReport::new();
        report.add_warning("r\nFORGED_WARNING".to_string());
        let nodes = vec![("N\nFORGED_NODE".to_string(), &report)];

        let summary = expect_formatted_summary(&nodes);

        assert!(summary.contains("Node \"N\\nFORGED_NODE\":"), "{summary}");
        assert!(summary.contains("⚠ r\\nFORGED_WARNING"), "{summary}");
        assert!(
            !summary
                .lines()
                .any(|line| line.trim_start().starts_with("FORGED_")),
            "no embedded newline starts a summary line: {summary}"
        );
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
