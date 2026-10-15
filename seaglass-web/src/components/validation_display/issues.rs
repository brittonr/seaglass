//! Issue summary and rows for validation display.

use dioxus::prelude::*;

#[component]
pub(super) fn SummaryHeader(tally: super::model::SummaryTally) -> Element {
    rsx! {
        div { class: "validation-summary flex gap-md text-sm",
            if tally.errors > 0 {
                span { class: "text-error", "⚠️ {tally.errors} error(s)" }
            }
            if tally.warnings > 0 {
                span { class: "text-warning", "⚡ {tally.warnings} warning(s)" }
            }
            if tally.infos > 0 {
                span { class: "text-primary", "ℹ️ {tally.infos} info" }
            }
        }
    }
}

#[component]
pub(super) fn SectionList(
    issues: Vec<(u64, super::model::Issue)>,
    kind: super::model::SectionKind,
    mut expanded_issues: Signal<std::collections::HashSet<u64>>,
    visibility: super::model::SectionVisibility,
) -> Element {
    let should_hide = super::model::should_hide_section(issues.len(), visibility);
    if should_hide {
        return rsx! {};
    }

    let class_name = kind.class_name;
    rsx! {
        div { class: "validation-{class_name}",
            for (index, issue) in issues {
                Row {
                    key: "{index}",
                    issue: issue.clone(),
                    kind,
                    state: super::model::IssueState {
                        is_expanded: expanded_issues().contains(&index),
                        show_details: visibility.show_details,
                    },
                    on_toggle: move |_| {
                        let mut expanded = expanded_issues.write();
                        if expanded.contains(&index) {
                            expanded.remove(&index);
                        } else {
                            expanded.insert(index);
                        }
                    },
                }
            }
        }
    }
}

#[component]
fn Row(
    issue: super::model::Issue,
    kind: super::model::SectionKind,
    state: super::model::IssueState,
    on_toggle: EventHandler<MouseEvent>,
) -> Element {
    let has_details = super::model::has_issue_details(&issue);
    let class_name = kind.class_name;
    let icon = kind.icon;

    rsx! {
        div {
            key: "{class_name}-{issue.message}",
            class: "validation-issue validation-{class_name}",
            div { class: "issue-header",
                span { "{icon}" }
                span { "{issue.message}" }
                if has_details && state.show_details {
                    button {
                        class: "btn btn-icon btn-sm",
                        onclick: on_toggle,
                        if state.is_expanded { "▼" } else { "▶" }
                    }
                }
            }
            if state.is_expanded && has_details {
                div { class: "issue-details",
                    if !issue.affected_columns.is_empty() {
                        div {
                            strong { "Affected columns: " }
                            span { "{issue.affected_columns.join(\", \")}" }
                        }
                    }
                    if !issue.affected_transformations.is_empty() {
                        div {
                            strong { "Used by: " }
                            ul {
                                for transformation in &issue.affected_transformations {
                                    li { key: "{transformation}", "{transformation}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
