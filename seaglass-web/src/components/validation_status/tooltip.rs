//! Validation status tooltip rendering.

use dioxus::prelude::*;

#[component]
pub(super) fn Content(summary: super::model::Report) -> Element {
    let groups = super::model::groups(&summary);

    rsx! {
        div {
            class: "validation-tooltip tooltip-content",

            if !summary.errors.is_empty() {
                div {
                    class: "mb-sm",
                    if !groups.row_errors.is_empty() {
                        RowErrors { errors: groups.row_errors }
                    }
                    if !groups.aggregate_errors.is_empty() {
                        AggregateErrors { errors: groups.aggregate_errors }
                    }
                }
            }

            if !groups.warnings.is_empty() {
                Warnings { warnings: groups.warnings }
            }

            div { class: "tooltip-arrow" }
        }
    }
}

#[component]
fn RowErrors(errors: Vec<super::model::ErrorRecord>) -> Element {
    let keyed_errors = super::model::keyed_row_errors(
        &errors,
        seaglass_constants::ui_constants::MAX_VALIDATION_PREVIEW,
    );

    rsx! {
        h4 { class: "tooltip-title error", "Row-level Errors:" }
        ul {
            class: "m-0 pl-md text-xs",
            for item in keyed_errors.iter() {
                li {
                    key: "{item.key}",
                    class: "my-xs",
                    {
                        if let Some((column_message, row_info)) = seaglass_validation_viewmodel::validation_display::format_row_error(&item.error) {
                            rsx! {
                                "{column_message}"
                                if let Some(row_text) = row_info {
                                    span { class: "text-secondary", " {row_text}" }
                                }
                            }
                        } else {
                            rsx! { "" }
                        }
                    }
                }
            }
            if errors.len() > seaglass_constants::ui_constants::MAX_VALIDATION_PREVIEW {
                li {
                    class: "text-secondary italic",
                    {format!("...and {} more row errors", errors
                            .len()
                            .saturating_sub(seaglass_constants::ui_constants::MAX_VALIDATION_PREVIEW))}
                }
            }
        }
    }
}

#[component]
fn AggregateErrors(errors: Vec<super::model::ErrorRecord>) -> Element {
    rsx! {
        h4 { class: "tooltip-title error mt-sm", "Aggregate Errors:" }
        ul {
            class: "m-0 pl-md text-xs",
            for error in errors
                .iter()
                .take(seaglass_constants::ui_constants::MAX_AGGREGATE_ERRORS_PREVIEW) {
                li {
                    key: "{error.node_id()}_agg_{error.message()}",
                    class: "my-xs",
                    {
                        if let Some((formatted_msg, affected)) = seaglass_validation_viewmodel::validation_display::format_aggregate_error(error) {
                            rsx! {
                                "{formatted_msg}"
                                span { class: "text-secondary", " ({affected} rows)" }
                            }
                        } else {
                            rsx! { "" }
                        }
                    }
                }
            }
            if errors.len() > seaglass_constants::ui_constants::MAX_AGGREGATE_ERRORS_PREVIEW {
                li {
                    class: "text-secondary italic",
                    {format!("...and {} more aggregate errors", errors
                            .len()
                            .saturating_sub(seaglass_constants::ui_constants::MAX_AGGREGATE_ERRORS_PREVIEW))}
                }
            }
        }
    }
}

#[component]
fn Warnings(warnings: Vec<String>) -> Element {
    rsx! {
        div {
            h4 { class: "tooltip-title warning", "Warnings:" }
            ul {
                class: "m-0 pl-md text-xs",
                for warning in warnings
                    .iter()
                    .take(seaglass_constants::ui_constants::MAX_WARNINGS_PREVIEW) {
                    li {
                        key: "warning-{warning}",
                        class: "my-xs",
                        "{warning}"
                    }
                }
                if warnings.len() > seaglass_constants::ui_constants::MAX_WARNINGS_PREVIEW {
                    li {
                        class: "text-secondary italic",
                        {format!("...and {} more warnings", warnings
                            .len()
                            .saturating_sub(seaglass_constants::ui_constants::MAX_WARNINGS_PREVIEW))}
                    }
                }
            }
        }
    }
}
