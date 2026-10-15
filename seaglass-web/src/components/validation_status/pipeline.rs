//! Pipeline-level validation summary rendering.

use dioxus::prelude::*;

#[component]
pub fn Summary(summaries: Vec<(String, super::model::Report)>) -> Element {
    let counts = super::model::total_counts(&summaries);
    let expanded = use_signal(|| false);

    if !super::model::should_render_pipeline(counts) {
        return rsx! {};
    }

    rsx! {
        div {
            class: "pipeline-validation-summary info-card my-md",

            Header {
                counts,
                expanded,
            }

            if expanded() {
                div {
                    class: "mt-md pt-md border-t",

                    for (node_id, summary) in summaries {
                        if super::model::should_render_node(&summary) {
                            NodeSummary {
                                key: "{node_id}",
                                node_id: node_id.clone(),
                                summary
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Header(counts: super::model::Counts, expanded: Signal<bool>) -> Element {
    let mut expanded = expanded;

    rsx! {
        div {
            class: "flex items-center justify-between cursor-pointer",
            onclick: move |_| { expanded.set(!expanded()); },

            div { class: "flex items-center gap-md",
                if counts.errors > 0 {
                    span { class: "text--error font-bold", "⚠️ {counts.errors} error(s)" }
                }

                if counts.warnings > 0 {
                    span { class: "text--warning", "⚡ {counts.warnings} warning(s)" }
                }
            }

            button {
                class: "btn btn-icon btn-sm",
                if expanded() { "▼" } else { "▶" }
            }
        }
    }
}

#[component]
fn NodeSummary(node_id: String, summary: super::model::Report) -> Element {
    let mut expanded = use_signal(|| false);

    rsx! {
        div { class: "mb-sm",
            div {
                class: "flex items-center gap-sm cursor-pointer py-xs",
                onclick: move |_| { expanded.set(!expanded()); },

                span { class: "font-bold", "Node: {node_id}" }

                if summary.has_errors() {
                    span { class: "text--error text-xs", {format!("({} errors)", summary.errors.len())} }
                }

                if !summary.warnings.is_empty() {
                    span { class: "text--warning text-xs", {format!("({} warnings)", summary.warnings.len())} }
                }
            }

            if expanded() {
                div { class: "ml-lg text-xs",
                    for (index, error) in summary
                        .errors
                        .iter()
                        .take(seaglass_constants::ui_constants::MAX_VALIDATION_PREVIEW)
                        .enumerate() {
                        div {
                            key: "{index}",
                            class: "text--error my-xs",
                            {seaglass_validation_viewmodel::validation_display::format_error_summary(error)}
                        }
                    }

                    if summary.errors.len() > seaglass_constants::ui_constants::MAX_VALIDATION_PREVIEW {
                        div {
                            class: "text-secondary italic",
                            {format!("...and {} more errors", summary
                                    .errors
                                    .len()
                                    .saturating_sub(seaglass_constants::ui_constants::MAX_VALIDATION_PREVIEW))}
                        }
                    }
                }
            }
        }
    }
}
