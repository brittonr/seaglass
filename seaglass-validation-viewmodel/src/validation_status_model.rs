//! Pure validation-status display model for frontend shells.
//!
//! This module owns request/result facts for validation badges, tooltip groups,
//! and pipeline-summary counts. Frontend crates keep rendering, signals, events,
//! and browser/Dioxus lifetimes outside this owner boundary.

pub type Node = seaglass_types::pipeline::Node;
pub type Report = seaglass_types::pipeline::ValidationReport;
pub type ErrorRecord = seaglass_types::pipeline::ValidationErrorRecord;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Badge {
    pub icon: String,
    pub css_class: String,
    pub display_label: String,
    pub tooltip_text: String,
    pub error_count: usize,
    pub warning_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Groups {
    pub row_errors: Vec<ErrorRecord>,
    pub aggregate_errors: Vec<ErrorRecord>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub errors: usize,
    pub warnings: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyedError {
    pub key: String,
    pub error: ErrorRecord,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusFacts {
    pub execution_failed: bool,
    pub has_validation: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub row_level_errors: usize,
    pub aggregate_errors: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusData {
    pub icon: &'static str,
    pub message: String,
    pub css_class: &'static str,
    pub error_count: usize,
    pub warning_count: usize,
    pub row_level_errors: usize,
    pub aggregate_errors: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StatusFactError {
    #[error("classified validation status errors overflow total error arithmetic")]
    ClassifiedErrorCountOverflow {
        row_level_errors: usize,
        aggregate_errors: usize,
    },

    #[error("classified validation status errors exceed total error count")]
    ClassifiedErrorCountExceedsTotal {
        error_count: usize,
        row_level_errors: usize,
        aggregate_errors: usize,
    },
}

pub mod status_adapters {
    use super::{Node, Report, StatusFacts};
    use seaglass_types::pipeline::NodeExecutionState;

    pub fn from_node(node: &Node, summary: Option<&Report>) -> StatusFacts {
        from_execution_parts(&node.execution_state, summary, !node.validations.is_empty())
    }

    pub fn from_execution_parts(
        execution_state: &NodeExecutionState,
        validation_report: Option<&Report>,
        has_validation: bool,
    ) -> StatusFacts {
        let error_count = validation_report.map_or(0, |report| report.issue_counts().errors);
        let warning_count = validation_report.map_or(0, |report| report.issue_counts().warnings);
        let row_level_errors = validation_report.map_or(0, |report| {
            report
                .errors
                .iter()
                .filter(|error| error.is_row_level())
                .count()
        });
        let aggregate_errors = validation_report.map_or(0, |report| {
            report
                .errors
                .iter()
                .filter(|error| error.is_aggregate_level())
                .count()
        });

        StatusFacts {
            execution_failed: matches!(execution_state, NodeExecutionState::Error(_)),
            has_validation,
            error_count,
            warning_count,
            row_level_errors,
            aggregate_errors,
        }
    }
}

const ROW_KEY_SEPARATOR: &str = "_";
const EXECUTION_ERROR_ICON: &str = "❌";
const EXECUTION_ERROR_MESSAGE: &str = "Execution Error";
const EXECUTION_ERROR_CLASS: &str = "status-error";
const VALIDATION_ERROR_ICON: &str = "⚠️";
const VALIDATION_ERROR_CLASS: &str = "status-validation-error";
const WARNING_ICON: &str = "⚡";
const WARNING_CLASS: &str = "status-warning";
const VALIDATION_PASSED_ICON: &str = "✅";
const VALIDATION_PASSED_MESSAGE: &str = "Validation passed";
const VALIDATION_PASSED_CLASS: &str = "status-valid";

pub fn badge(node: &Node, summary: Option<&Report>) -> Option<Badge> {
    debug_assert!(node.validations.len() <= node.validations.capacity());
    debug_assert!(summary.is_none_or(|report| report.errors.len() <= report.errors.capacity()));

    let facts = status_adapters::from_node(node, summary);
    let status = status_data_from_facts(facts).ok().flatten()?;
    let row_errors = status.row_level_errors as u32;
    let aggregate_errors = status.aggregate_errors as u32;
    let (compact_label, full_label) = if summary.is_some_and(|report| {
        report.omitted_issue_counts().errors > 0
    }) {
        (status.message.clone(), status.message.clone())
    } else {
        (
            crate::validation_display::format_error_summary_compact(row_errors, aggregate_errors),
            crate::validation_display::format_error_summary_full(row_errors, aggregate_errors),
        )
    };

    Some(Badge {
        icon: status.icon.to_string(),
        css_class: status.css_class.to_string(),
        display_label: label_or_message(compact_label, &status.message),
        tooltip_text: label_or_message(full_label, &status.message),
        error_count: status.error_count,
        warning_count: status.warning_count,
    })
}

pub fn status_data_from_facts(facts: StatusFacts) -> Result<Option<StatusData>, StatusFactError> {
    validate_status_facts(facts)?;

    if facts.execution_failed {
        return Ok(Some(status_data(
            EXECUTION_ERROR_ICON,
            EXECUTION_ERROR_MESSAGE.to_string(),
            EXECUTION_ERROR_CLASS,
            facts,
        )));
    }

    if facts.error_count > 0 {
        return Ok(Some(validation_error_status(facts)));
    }

    if facts.warning_count > 0 {
        return Ok(Some(status_data(
            WARNING_ICON,
            format!("{} warning(s)", facts.warning_count),
            WARNING_CLASS,
            facts,
        )));
    }

    if facts.has_validation {
        return Ok(Some(status_data(
            VALIDATION_PASSED_ICON,
            VALIDATION_PASSED_MESSAGE.to_string(),
            VALIDATION_PASSED_CLASS,
            facts,
        )));
    }

    Ok(None)
}

fn validate_status_facts(facts: StatusFacts) -> Result<(), StatusFactError> {
    let classified_errors = facts
        .row_level_errors
        .checked_add(facts.aggregate_errors)
        .ok_or(StatusFactError::ClassifiedErrorCountOverflow {
            row_level_errors: facts.row_level_errors,
            aggregate_errors: facts.aggregate_errors,
        })?;

    if classified_errors > facts.error_count {
        return Err(StatusFactError::ClassifiedErrorCountExceedsTotal {
            error_count: facts.error_count,
            row_level_errors: facts.row_level_errors,
            aggregate_errors: facts.aggregate_errors,
        });
    }

    Ok(())
}

fn validation_error_status(facts: StatusFacts) -> StatusData {
    let sampled_count = facts.row_level_errors.saturating_add(facts.aggregate_errors);
    let message = if sampled_count < facts.error_count {
        format!("{} validation error(s) (details truncated)", facts.error_count)
    } else if facts.aggregate_errors > 0 && facts.row_level_errors > 0 {
        format!(
            "{} errors ({} row, {} aggregate)",
            facts.error_count, facts.row_level_errors, facts.aggregate_errors
        )
    } else if facts.aggregate_errors > 0 {
        format!("{} aggregate error(s)", facts.aggregate_errors)
    } else {
        format!("{} validation error(s)", facts.error_count)
    };

    status_data(
        VALIDATION_ERROR_ICON,
        message,
        VALIDATION_ERROR_CLASS,
        facts,
    )
}

fn status_data(
    icon: &'static str,
    message: String,
    css_class: &'static str,
    facts: StatusFacts,
) -> StatusData {
    StatusData {
        icon,
        message,
        css_class,
        error_count: facts.error_count,
        warning_count: facts.warning_count,
        row_level_errors: facts.row_level_errors,
        aggregate_errors: facts.aggregate_errors,
    }
}

pub fn groups(summary: &Report) -> Groups {
    Groups {
        row_errors: summary
            .errors
            .iter()
            .filter(|error| error.is_row_level())
            .cloned()
            .collect(),
        aggregate_errors: summary
            .errors
            .iter()
            .filter(|error| error.is_aggregate_level())
            .cloned()
            .collect(),
        warnings: summary.warnings.clone(),
    }
}

pub fn total_counts(summaries: &[(String, Report)]) -> Counts {
    Counts {
        errors: summaries
            .iter()
            .map(|(_, report)| report.issue_counts().errors)
            .sum(),
        warnings: summaries
            .iter()
            .map(|(_, report)| report.issue_counts().warnings)
            .sum(),
    }
}

pub fn should_render_pipeline(counts: Counts) -> bool {
    counts.errors > 0 || counts.warnings > 0
}

pub fn should_render_node(summary: &Report) -> bool {
    summary.has_errors() || !summary.warnings.is_empty()
}

pub fn keyed_row_errors(errors: &[ErrorRecord], preview_limit: usize) -> Vec<KeyedError> {
    errors
        .iter()
        .enumerate()
        .take(preview_limit)
        .map(|(preview_index, error)| KeyedError {
            key: row_error_key(preview_index, error),
            error: error.clone(),
        })
        .collect()
}

pub fn row_error_key(preview_index: usize, error: &ErrorRecord) -> String {
    let row_key = error
        .row()
        .unwrap_or_else(|| fallback_preview_row_key(preview_index));

    format!(
        "{}{}{}{}{}",
        error.node_id(),
        ROW_KEY_SEPARATOR,
        error.condition(),
        ROW_KEY_SEPARATOR,
        row_key
    )
}

fn fallback_preview_row_key(preview_index: usize) -> u64 {
    match u64::try_from(preview_index) {
        Ok(row_key) => row_key,
        Err(_) => u64::MAX,
    }
}

fn label_or_message(label: String, message: &str) -> String {
    if label.is_empty() {
        message.to_string()
    } else {
        label
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_types::pipeline::{NodeExecutionState, Validation};

    const NODE_ID: &str = "node-a";
    const NODE_NAME: &str = "Node A";
    const COLUMN_NAME: &str = "x";
    const CONDITION_TEXT: &str = "x > 0";
    const ERROR_MESSAGE: &str = "bad";
    const WARNING_TEXT: &str = "warn";
    const VALIDATION_NAME: &str = "positive-x";
    const VALIDATION_PASSED_LABEL: &str = "Validation passed";
    const VALIDATION_PASSED_ICON: &str = "✅";
    const EXECUTION_ERROR_LABEL: &str = "Execution Error";
    const EXECUTION_ERROR_ICON: &str = "❌";
    const EXECUTION_ERROR_TEXT: &str = "failed";
    const ROW_ERROR_COUNT: usize = 1;
    const AGGREGATE_ERROR_COUNT: usize = 1;
    const WARNING_COUNT: usize = 2;
    const EXPECTED_TOTAL_ERRORS: usize = 2;
    const EXPECTED_ROW_INDEX: usize = 0;
    const EXPLICIT_ROW_INDEX: usize = 7;
    const SECOND_PREVIEW_INDEX: usize = 1;
    const ROW_PREVIEW_LIMIT: usize = 1;
    const EMPTY_PREVIEW_LIMIT: usize = 0;
    const KEYED_ERROR_COUNT: usize = 1;
    const EXPECTED_EXPLICIT_ROW_KEY: &str = "node-a_x > 0_7";
    const EXPECTED_FALLBACK_ROW_KEY: &str = "node-a_x > 0_1";
    const WARNING_STATUS_ICON: &str = "⚡";
    const WARNING_STATUS_LABEL: &str = "2 warning(s)";
    const WARNING_STATUS_CLASS: &str = "status-warning";
    const MALFORMED_ERROR_COUNT: usize = 1;
    const MALFORMED_ROW_ERRORS: usize = 1;
    const MALFORMED_AGGREGATE_ERRORS: usize = 1;

    #[test]
    fn badge_accepts_valid_node_with_rule() {
        let node = node_with_validation();

        let result = badge(&node, None).expect("node with validation should show pass badge");

        assert_eq!(result.icon, VALIDATION_PASSED_ICON);
        assert_eq!(result.display_label, VALIDATION_PASSED_LABEL);
        assert_eq!(result.error_count, 0);
        assert_eq!(result.warning_count, 0);
    }

    #[test]
    fn badge_rejects_missing_status_facts() {
        let node = Node::new((NODE_ID).try_into().expect("valid fixture ID"), NODE_NAME);

        assert_eq!(badge(&node, None), None);
    }

    #[test]
    fn badge_reports_execution_adapter_failure() {
        let mut node = node_with_validation();
        node.execution_state = NodeExecutionState::Error(EXECUTION_ERROR_TEXT.to_string());

        let result = badge(&node, None).expect("execution failure should show status badge");

        assert_eq!(result.icon, EXECUTION_ERROR_ICON);
        assert_eq!(result.display_label, EXECUTION_ERROR_LABEL);
    }

    #[test]
    fn status_data_from_facts_accepts_valid_warning_facts() {
        let mut facts = empty_status_facts();
        facts.has_validation = true;
        facts.warning_count = WARNING_COUNT;

        let result = status_data_from_facts(facts)
            .expect("valid warning facts should not fail")
            .expect("warning facts should produce status data");

        assert_eq!(result.icon, WARNING_STATUS_ICON);
        assert_eq!(result.message, WARNING_STATUS_LABEL);
        assert_eq!(result.css_class, WARNING_STATUS_CLASS);
        assert_eq!(result.error_count, 0);
        assert_eq!(result.warning_count, WARNING_COUNT);
    }

    #[test]
    fn status_data_from_facts_rejects_malformed_error_partition() {
        let facts = StatusFacts {
            execution_failed: false,
            has_validation: true,
            error_count: MALFORMED_ERROR_COUNT,
            warning_count: 0,
            row_level_errors: MALFORMED_ROW_ERRORS,
            aggregate_errors: MALFORMED_AGGREGATE_ERRORS,
        };

        let result = status_data_from_facts(facts).expect_err("malformed facts must fail");

        assert_eq!(
            result,
            StatusFactError::ClassifiedErrorCountExceedsTotal {
                error_count: MALFORMED_ERROR_COUNT,
                row_level_errors: MALFORMED_ROW_ERRORS,
                aggregate_errors: MALFORMED_AGGREGATE_ERRORS,
            }
        );
    }

    #[test]
    fn groups_split_row_aggregate_and_warning_facts() {
        let report = mixed_report();

        let result = groups(&report);

        assert_eq!(result.row_errors.len(), ROW_ERROR_COUNT);
        assert_eq!(result.aggregate_errors.len(), AGGREGATE_ERROR_COUNT);
        assert_eq!(result.warnings.len(), WARNING_COUNT);
    }

    #[test]
    fn groups_accept_empty_report() {
        let report = Report::default();

        let result = groups(&report);

        assert!(result.row_errors.is_empty());
        assert!(result.aggregate_errors.is_empty());
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn total_counts_adds_errors_and_warnings() {
        let summaries = vec![(NODE_ID.to_string(), mixed_report())];

        assert_eq!(
            total_counts(&summaries),
            Counts {
                errors: EXPECTED_TOTAL_ERRORS,
                warnings: WARNING_COUNT,
            }
        );
    }

    #[test]
    fn sampled_report_badge_uses_exact_totals_and_discloses_omissions() {
        let mut report = Report::new();
        for _ in 0..3 {
            report.absorb_bounded(mixed_report(), 1);
        }
        let node = node_with_validation();
        let badge = badge(&node, Some(&report)).expect("sampled report has validation status");
        assert_eq!(badge.error_count, 6);
        assert_eq!(badge.warning_count, 6);
        assert!(badge.display_label.contains("6 validation error(s)"));
        assert!(badge.tooltip_text.contains("details truncated"));
        assert_eq!(
            total_counts(&[(NODE_ID.to_string(), report)]),
            Counts {
                errors: 6,
                warnings: 6
            }
        );
    }

    #[test]
    fn should_render_pipeline_accepts_nonempty_counts() {
        assert!(should_render_pipeline(Counts {
            errors: 0,
            warnings: WARNING_COUNT,
        }));
    }

    #[test]
    fn should_render_pipeline_rejects_empty_counts() {
        assert!(!should_render_pipeline(Counts {
            errors: 0,
            warnings: 0,
        }));
    }

    #[test]
    fn should_render_node_accepts_warnings() {
        let mut summary = Report::default();
        summary.warnings.push(WARNING_TEXT.to_string());

        assert!(should_render_node(&summary));
    }

    #[test]
    fn should_render_node_rejects_empty_report() {
        let summary = Report::default();

        assert!(!should_render_node(&summary));
    }

    #[test]
    fn row_error_key_uses_explicit_row_when_available() {
        let error = row_error_with_row(Some(EXPLICIT_ROW_INDEX));

        let result = row_error_key(EXPECTED_ROW_INDEX, &error);

        assert_eq!(result, EXPECTED_EXPLICIT_ROW_KEY);
    }

    #[test]
    fn row_error_key_falls_back_to_preview_index() {
        let error = row_error_with_row(None);

        let result = row_error_key(SECOND_PREVIEW_INDEX, &error);

        assert_eq!(result, EXPECTED_FALLBACK_ROW_KEY);
    }

    #[test]
    fn keyed_row_errors_respects_preview_limit() {
        let errors = vec![
            row_error_with_row(Some(EXPECTED_ROW_INDEX)),
            row_error_with_row(Some(EXPLICIT_ROW_INDEX)),
        ];

        let result = keyed_row_errors(&errors, ROW_PREVIEW_LIMIT);

        assert_eq!(result.len(), KEYED_ERROR_COUNT);
        assert_eq!(result[EXPECTED_ROW_INDEX].error, errors[EXPECTED_ROW_INDEX]);
    }

    #[test]
    fn keyed_row_errors_rejects_empty_preview_limit() {
        let errors = vec![row_error_with_row(Some(EXPECTED_ROW_INDEX))];

        let result = keyed_row_errors(&errors, EMPTY_PREVIEW_LIMIT);

        assert!(result.is_empty());
    }

    fn node_with_validation() -> Node {
        let mut node = Node::new((NODE_ID).try_into().expect("valid fixture ID"), NODE_NAME);
        node.validations.push(Validation::new(
            VALIDATION_NAME,
            CONDITION_TEXT,
            ERROR_MESSAGE,
        ));
        node
    }

    fn empty_status_facts() -> StatusFacts {
        StatusFacts {
            execution_failed: false,
            has_validation: false,
            error_count: 0,
            warning_count: 0,
            row_level_errors: 0,
            aggregate_errors: 0,
        }
    }

    fn mixed_report() -> Report {
        let mut report = Report::default();
        report.errors = vec![row_error(), aggregate_error()];
        report.warnings = vec![WARNING_TEXT.to_string(), WARNING_TEXT.to_string()];
        report
    }

    fn row_error() -> ErrorRecord {
        row_error_with_row(Some(EXPECTED_ROW_INDEX))
    }

    fn row_error_with_row(row: Option<usize>) -> ErrorRecord {
        ErrorRecord::RowLevel {
            node_id: NODE_ID.to_string(),
            node_name: NODE_NAME.to_string(),
            column: COLUMN_NAME.to_string(),
            row,
            original_row: row,
            value: None,
            condition: CONDITION_TEXT.to_string(),
            message: ERROR_MESSAGE.to_string(),
            color: None,
            tags: Vec::new(),
        }
    }

    fn aggregate_error() -> ErrorRecord {
        ErrorRecord::AggregateLevel {
            node_id: NODE_ID.to_string(),
            node_name: NODE_NAME.to_string(),
            group_by_values: std::collections::HashMap::new(),
            affected_rows: vec![EXPECTED_ROW_INDEX],
            affected_original_rows: vec![EXPECTED_ROW_INDEX],
            aggregate_values: std::collections::HashMap::new(),
            condition: CONDITION_TEXT.to_string(),
            message: ERROR_MESSAGE.to_string(),
            color: None,
            tags: Vec::new(),
        }
    }
}
