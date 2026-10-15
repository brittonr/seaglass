//! Rendering helpers for validation table rows and controls.

use dioxus::prelude::*;
use dioxus_radio::prelude::Radio;

#[component]
fn Header(rule_count: usize) -> Element {
    rsx! {
        div {
            class: "text-xs text-secondary",
            style: "margin-bottom: var(--space-xs);",
            "Active ({rule_count})"
        }
    }
}

#[component]
fn Row(
    index: usize,
    rule: super::model::Rule,
    rules_len: usize,
    is_collapsed: bool,
    on_toggle_collapse: EventHandler<usize>,
    handlers: super::handlers::ActionSet,
) -> Element {
    let collapse_indicator = if is_collapsed { "\u{25b8}" } else { "\u{25be}" };
    let card_class = if is_collapsed {
        "validation-rule-card collapsed"
    } else {
        "validation-rule-card"
    };
    let enabled_class = if rule.enabled {
        "validation-row enabled border p-xs"
    } else {
        "validation-row disabled border p-xs opacity-50"
    };

    rsx! {
        div {
            key: "validation-{rule.index}",
            class: "{enabled_class} {card_class}",
            style: "margin-bottom: var(--space-xs);",
            RowHeader {
                index,
                rule: rule.clone(),
                rules_len,
                collapse_indicator: collapse_indicator.to_string(),
                on_toggle_collapse,
                handlers,
            }
            if !is_collapsed {
                RowDetail {
                    expr_text: rule.expression.as_deref().unwrap_or("<no expr>").to_string(),
                    error_message: rule.error_message.clone(),
                }
            }
        }
    }
}

#[component]
fn RowHeader(
    index: usize,
    rule: super::model::Rule,
    rules_len: usize,
    collapse_indicator: String,
    on_toggle_collapse: EventHandler<usize>,
    handlers: super::handlers::ActionSet,
) -> Element {
    rsx! {
        div {
            class: "flex items-center gap-xs",
            span {
                class: "collapse-toggle text-xs",
                onclick: move |event| { event.stop_propagation(); on_toggle_collapse.call(index); },
                "{collapse_indicator}"
            }
            strong { class: "text-xs", "{rule.name}" }
            span { class: "badge text-xs", "{rule.mode:?}" }
            div {
                style: "{seaglass_viewmodel::display::style_builders::validation_color_swatch_style(\"10px\", \"10px\", &rule.get_display_color(), \"2px\", \"0\")}"
            }
            for tag in &rule.tags {
                span {
                    key: "{tag}",
                    class: "badge text-xs",
                    style: seaglass_viewmodel::display::ui_display_helpers::tag_style_with_default_policy(tag),
                    "{tag}"
                }
            }
            ActionButtons {
                index,
                is_enabled: rule.enabled,
                rules_len,
                handlers,
            }
        }
    }
}

#[component]
fn ActionButtons(
    index: usize,
    is_enabled: bool,
    rules_len: usize,
    handlers: super::handlers::ActionSet,
) -> Element {
    rsx! {
        div { class: "flex gap-xs", style: "margin-left: auto;",
            button {
                class: "btn btn-sm btn-compact text-xs",
                title: if is_enabled { "Disable" } else { "Enable" },
                onclick: move |_| handlers.toggle.call(index),
                if is_enabled { "\u{2713}" } else { "\u{2717}" }
            }
            button {
                class: "btn btn-sm btn-compact text-xs",
                disabled: index == 0,
                onclick: move |_| handlers.move_up.call(index),
                "\u{2191}"
            }
            button {
                class: "btn btn-sm btn-compact text-xs",
                disabled: index >= rules_len.saturating_sub(1),
                onclick: move |_| handlers.move_down.call(index),
                "\u{2193}"
            }
            button {
                class: "btn btn-sm btn-compact text-xs",
                onclick: move |_| handlers.edit.call(index),
                "\u{270f}"
            }
            button {
                class: "btn btn-sm btn-danger btn-compact text-xs",
                onclick: move |_| handlers.delete.call(index),
                "\u{00d7}"
            }
        }
    }
}

#[component]
fn RowDetail(expr_text: String, error_message: String) -> Element {
    rsx! {
        div { class: "flex items-center gap-sm text-xs", style: "overflow: hidden;",
            code {
                class: "text-secondary",
                style: "white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 60%;",
                title: "{expr_text}", "{expr_text}"
            }
            span {
                class: "text-error",
                style: "white-space: nowrap; overflow: hidden; text-overflow: ellipsis; flex: 1; min-width: 0;",
                title: "{error_message}", "Error: {error_message}"
            }
        }
    }
}

#[component]
pub(super) fn EditSection(
    node_id: String,
    edit_idx: usize,
    rules: Vec<super::model::Rule>,
    mut editing_index: Signal<Option<usize>>,
    pipeline_radio: Radio<super::model::PipelineData, super::model::Channel>,
    history_radio: Radio<super::model::History, super::model::Channel>,
) -> Element {
    rsx! {
        if edit_idx < rules.len() {
            super::super::validation_edit_form::ValidationEditForm {
                node_id: node_id,
                index: edit_idx,
                validation: rules[edit_idx].clone(),
                on_close: move |_| {
                    editing_index.set(None);
                },
                pipeline_radio: pipeline_radio,
                command_history_radio: history_radio,
            }
        }
    }
}

#[component]
pub(super) fn FilterBar(
    current: super::model::SeverityFilter,
    mut severity_filter: Signal<super::model::SeverityFilter>,
) -> Element {
    let button_view = |label: &str, variant: super::model::SeverityFilter| {
        let is_active = current == variant;
        let class = if is_active {
            "validation-filter-btn active"
        } else {
            "validation-filter-btn"
        };
        rsx! {
            button { class: class, onclick: move |_| severity_filter.set(variant), "{label}" }
        }
    };
    rsx! {
        div { class: "validation-filter-bar",
            {button_view("ALL", super::model::SeverityFilter::All)}
            {button_view("ERRORS", super::model::SeverityFilter::Errors)}
            {button_view("WARNINGS", super::model::SeverityFilter::Warnings)}
        }
    }
}

#[component]
pub(super) fn Body(
    filtered: Vec<(usize, super::model::Rule)>,
    rules_len: usize,
    collapsed_set: Signal<std::collections::HashSet<usize>>,
    on_toggle_collapse: EventHandler<usize>,
    handlers: super::handlers::ActionSet,
) -> Element {
    rsx! {
        Header { rule_count: filtered.len() }
        div { class: "validation-table-list flex flex-col gap-sm",
            for (index, rule) in filtered.iter() {
                Row {
                    key: "val-{rule.name}",
                    index: *index,
                    rule: rule.clone(),
                    rules_len,
                    is_collapsed: collapsed_set().contains(index),
                    on_toggle_collapse: on_toggle_collapse.clone(),
                    handlers: handlers.clone(),
                }
            }
        }
    }
}
