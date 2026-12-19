//! Validation results panel showing structured errors and warning-mode findings.
//!
//! Groups errors by originating rule with collapsible sections and lists warnings separately.

use crate::commands::CommandHistory;
use crate::models::DataChannel;
use crate::services::highlight_service::set_highlighted_rows;
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::{Pipeline, ValidationErrorRecord};
use seaglass_validation_viewmodel::validation_display::{
    extract_validation_display_data, PipelineValidationSummary,
};
use seaglass_validation_viewmodel::validation_results_logic::{
    group_validation_results, ValidationResultGroup,
};

/// Validation results display panel — groups errors by rule.
#[component]
pub fn ValidationResultsPanel() -> Element {
    let global_radio = use_radio::<Pipeline, DataChannel>(DataChannel::NodeCreated);
    let command_history_radio = use_radio::<CommandHistory, DataChannel>(DataChannel::AppHistory);

    let pipeline = global_radio.read();
    let selected_node_id = pipeline.selected_node_id.clone();
    let display_data = extract_validation_display_data(&pipeline, selected_node_id.as_deref());
    let validation_summary = display_data.summary;
    let selected_report = selected_node_id
        .as_deref()
        .and_then(|id| pipeline.get_node_by_id(id))
        .and_then(|node| node.validation_report.as_ref());
    let warnings = selected_report
        .map(|report| report.warnings.as_slice())
        .unwrap_or(&[]);
    let warning_count = selected_report
        .map(|report| report.issue_counts().warnings)
        .unwrap_or(0);
    let all_errors: Vec<ValidationErrorRecord> = display_data
        .aggregate_errors
        .iter()
        .chain(display_data.row_errors.iter())
        .cloned()
        .collect();
    let grouped = group_validation_results(&all_errors);
    let has_content = validation_summary
        .as_ref()
        .is_some_and(|summary| summary.total_errors > 0)
        || warning_count > 0;

    // Expand/collapse state: first group expanded, rest collapsed
    let mut collapsed_set = use_signal(|| std::collections::HashSet::<usize>::new());
    let mut needs_init = use_signal(|| true);
    let group_count = grouped.groups.len();

    use_effect(move || {
        if needs_init() && group_count > 1 {
            let mut set = std::collections::HashSet::new();
            for i in 1..group_count {
                set.insert(i);
            }
            collapsed_set.set(set);
            needs_init.set(false);
        }
    });

    rsx! {
        div {
            class: "validation-results-panel w-full h-full flex flex-col bg-primary",
            "data-testid": "validation-panel",

            ResultsPanelHeader {
                selected_node_id: selected_node_id.clone(),
                radio: global_radio,
                command_history_radio,
            }

            div {
                class: "panel-content flex-1 overflow-y-auto p-md",

                if let Some(summary) = &validation_summary {
                    if summary.total_errors > 0 || warning_count > 0 {
                        ValidationSummaryBar { summary: summary.clone(), warning_count }
                    }
                }

                for (group_idx, group) in grouped.groups.iter().enumerate() {
                    ResultGroup {
                        key: "group-{group_idx}",
                        group_idx,
                        group: group.clone(),
                        collapsed_set,
                        all_errors: all_errors.clone(),
                        global_radio,
                    }
                }
                if warning_count > 0 {
                    section { class: "validation-warning-section",
                        h3 { class: "text-secondary text-xs font-semibold", "Warnings ({warning_count})" }
                        for (index, warning) in warnings.iter().enumerate() {
                            div {
                                key: "warning-{index}",
                                class: "validation-warning-item validation-item text-xs",
                                "{warning}"
                            }
                        }
                        if warnings.len() < warning_count {
                            p { class: "text-secondary text-xs", "Showing {warnings.len()} of {warning_count} warning details." }
                        }
                    }
                }

                if !has_content {
                    ValidationEmptyState { has_node: selected_node_id.is_some() }
                }
            }
        }
    }
}

/// A single collapsible error group in the results panel.
#[component]
fn ResultGroup(
    group_idx: usize,
    group: ValidationResultGroup,
    mut collapsed_set: Signal<std::collections::HashSet<usize>>,
    all_errors: Vec<ValidationErrorRecord>,
    mut global_radio: Radio<Pipeline, DataChannel>,
) -> Element {
    let is_collapsed = collapsed_set().contains(&group_idx);
    let indicator = if is_collapsed { "\u{25b8}" } else { "\u{25be}" };
    let (count, suffix) = (
        group.error_count,
        if group.error_count == 1 {
            "error"
        } else {
            "errors"
        },
    );
    let error_type = match (
        group.aggregate_errors.is_empty(),
        group.row_errors.is_empty(),
    ) {
        (true, false) => "row",
        (false, true) => "aggregate",
        _ => "mixed",
    };

    rsx! {
        div {
            class: "validation-result-group",
            div {
                class: "validation-group-header",
                onclick: move |_| {
                    let mut set = collapsed_set();
                    if set.contains(&group_idx) { set.remove(&group_idx); } else { set.insert(group_idx); }
                    collapsed_set.set(set);
                },
                span { class: "collapse-toggle text-xs", "{indicator}" }
                span { class: "font-semibold text-xs", " {group.rule_name}" }
                span { class: "text-secondary text-xs", " ({count} {error_type} {suffix})" }
            }
            if !is_collapsed {
                div {
                    class: "validation-group-body",
                    for row_err in &group.row_errors {
                        div {
                            key: "re-{row_err.row_label}-{row_err.column}",
                            class: "row-error-item validation-item",
                            div { class: "flex gap-sm text-xs",
                                span { class: "text-secondary font-semibold", "{row_err.row_label}" }
                                span { class: "text-secondary", "{row_err.column}" }
                                span { class: "text-error", "{row_err.condition}" }
                            }
                        }
                    }
                    for (ai, agg_err) in group.aggregate_errors.iter().enumerate() {
                        {
                            let efc = group.original_indices.get(group.row_errors.len().saturating_add(ai))
                                .and_then(|&i| all_errors.get(i).cloned());
                            rsx! {
                                div {
                                    key: "ae-{ai}-{agg_err.group_label}",
                                    class: "aggregate-error-card",
                                    onclick: { let efc = efc.clone(); move |_| {
                                        if let Some(ValidationErrorRecord::AggregateLevel { affected_original_rows, color, .. }) = &efc {
                                            set_highlighted_rows(&mut global_radio, affected_original_rows, color);
                                        }
                                    }},
                                    div { class: "aggregate-error-content text-xs",
                                        span { class: "text-error", "{agg_err.condition}" }
                                        span { class: "aggregate-separator", " | " }
                                        span { class: "aggregate-group-value", "{agg_err.group_label}" }
                                        span { class: "aggregate-count text-secondary", " ({agg_err.affected_count})" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ResultsPanelHeader(
    selected_node_id: Option<String>,
    mut radio: Radio<Pipeline, DataChannel>,
    mut command_history_radio: Radio<CommandHistory, DataChannel>,
) -> Element {
    rsx! {
        div { class: "validation-panel-header",
            if let Some(ref node_id) = selected_node_id {
                button {
                    class: "btn btn-primary btn-sm",
                    style: "margin-left: auto;",
                    title: "Re-run validations and update highlights in the data table",
                    onclick: {
                        let nid = node_id.clone();
                        move |_| {
                            if let Err(e) = crate::services::state::transform::apply_validations_for_node(
                                &nid, &mut radio, &mut command_history_radio,
                            ) {
                                tracing::error!("Failed to apply validations: {}", e);
                            }
                        }
                    },
                    "\u{25b6} Apply"
                }
            }
        }
    }
}

#[component]
fn ValidationSummaryBar(summary: PipelineValidationSummary, warning_count: usize) -> Element {
    let sampled_error_count = summary.row_errors.saturating_add(summary.aggregate_errors);
    let has_omitted_errors = summary.total_errors > sampled_error_count;
    rsx! {
        div { class: "validation-summary-section mb-md p-sm bg-secondary panel-elevated",
            div { class: "validation-summary-stats",
                div { class: "flex items-center gap-sm",
                    span { class: "text-secondary", "Errors:" }
                    span { class: "font-bold text-error", "{summary.total_errors}" }
                }
                if warning_count > 0 {
                    div { class: "flex items-center gap-sm",
                        span { class: "text-secondary", "Warnings:" }
                        span { class: "font-bold text-warning", "{warning_count}" }
                    }
                }
                if summary.row_errors > 0 {
                    div { class: "flex items-center gap-sm",
                        span { class: "text-secondary", if has_omitted_errors { "Rows (sample):" } else { "Rows:" } }
                        span { class: "font-semibold", "{summary.row_errors}" }
                    }
                }
                if summary.aggregate_errors > 0 {
                    div { class: "flex items-center gap-sm",
                        span { class: "text-secondary", if has_omitted_errors { "Agg (sample):" } else { "Agg:" } }
                        span { class: "font-semibold", "{summary.aggregate_errors}" }
                    }
                }
                if summary.affected_rows > 0 {
                    div { class: "flex items-center gap-sm",
                        span { class: "text-secondary", if has_omitted_errors { "Affected (sample):" } else { "Affected:" } }
                        span { class: "font-semibold text-warning", "{summary.affected_rows}" }
                    }
                }
            }
            if has_omitted_errors {
                p { class: "text-secondary text-xs", "Showing {sampled_error_count} of {summary.total_errors} error details." }
            }
        }
    }
}

#[component]
fn ValidationEmptyState(has_node: bool) -> Element {
    rsx! {
        div { class: "validation-empty-state",
            div { class: "validation-empty-icon", "\u{2713}" }
            if has_node {
                p { class: "validation-empty-text", "No validation findings" }
            } else {
                p { class: "validation-empty-text", "Select a node to view results" }
            }
        }
    }
}
