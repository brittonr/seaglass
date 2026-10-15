//! Presentational controls view for flow zoom/run controls.

use dioxus::prelude::*;
use seaglass_display_model::node_templates::{NodeTemplateCategory, NodeTemplateRecord};
use seaglass_ui_model::flow::navigation::{
    MinimapNodeProjection, NavigationSearchResult, NavigationStatusFilter,
};

#[component]
fn FlowIconButton(
    test_id: &'static str,
    title: &'static str,
    label: &'static str,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        div {
            "data-testid": test_id,
            seaglass_ui::components::button::Button {
                variant: seaglass_ui::components::button::ButtonVariant::Secondary,
                scale: seaglass_ui::components::button::ButtonSize::Small,
                onclick,
                class: "btn-compact",
                div {
                    title: title,
                    "{label}"
                }
            }
        }
    }
}

#[component]
fn ExecutionStatusBar(
    exec_state: seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState,
    exec_status_text: String,
) -> Element {
    let status_class = match exec_state {
        seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Success {
            ..
        } => "exec-status exec-status-success",
        seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Error {
            ..
        } => "exec-status exec-status-error",
        seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Running {
            ..
        } => "exec-status exec-status-running",
        seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Idle => {
            "exec-status"
        }
    };
    let failure_receipt = match &exec_state {
        seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Error {
            failure_receipt,
            ..
        } => failure_receipt.as_ref(),
        _ => None,
    };

    rsx! {
        div {
            class: "execution-status-bar",
            "data-testid": "execution-status-bar",
            span {
                class: status_class,
                "data-testid": "execution-status-text",
                "{exec_status_text}"
            }
            if let Some(receipt) = failure_receipt {
                button {
                    class: "exec-status-receipt-action",
                    "data-testid": "failure-receipt-copy",
                    "data-receipt-json": "{seaglass_viewmodel::display::pipeline_run_logic::failure_receipt_export_json(receipt)}",
                    title: "{seaglass_viewmodel::display::pipeline_run_logic::failure_receipt_action_label(receipt)}",
                    "Copy receipt"
                }
            }
        }
    }
}

fn status_button_class(active: bool) -> &'static str {
    if active {
        return "node-navigation-filter active";
    }
    "node-navigation-filter"
}

fn minimap_point_style(point: &MinimapNodeProjection) -> String {
    format!("left: {}px; top: {}px;", point.x, point.y)
}

fn template_category_label(category: NodeTemplateCategory) -> &'static str {
    match category {
        NodeTemplateCategory::Blank => "blank",
        NodeTemplateCategory::Source => "source",
        NodeTemplateCategory::Transform => "transform",
        NodeTemplateCategory::Validation => "validation",
        NodeTemplateCategory::Join => "join",
        NodeTemplateCategory::Query => "query",
        NodeTemplateCategory::Sink => "sink",
    }
}

fn template_requires_shell_input(template: &NodeTemplateRecord) -> bool {
    !template.required_shell_inputs.is_empty()
}

fn template_button_label(template: &NodeTemplateRecord) -> String {
    if template.required_shell_inputs.is_empty() {
        return template.label.to_string();
    }
    format!("{} (choose file/path first)", template.label)
}

#[component]
fn NavigationFilterButton(
    test_id: &'static str,
    label: &'static str,
    active: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        button {
            class: status_button_class(active),
            "data-testid": test_id,
            "aria-label": "Filter node graph by {label} status",
            onclick,
            "{label}"
        }
    }
}

#[component]
fn NavigationSearchResults(
    navigation_results: Vec<NavigationSearchResult>,
    on_navigation_jump_node: EventHandler<String>,
) -> Element {
    rsx! {
        div {
            class: "node-navigation-results",
            "data-testid": "node-navigation-results",
            if navigation_results.is_empty() {
                div {
                    class: "node-navigation-empty",
                    "data-testid": "node-navigation-empty",
                    "No matching nodes"
                }
            } else {
                for result in navigation_results {
                    {
                        let node_id = result.node_id.clone();
                        rsx! {
                            button {
                                key: "{node_id}",
                                class: "node-navigation-result",
                                "data-testid": "node-navigation-result-{node_id}",
                                "data-node-id": "{node_id}",
                                "data-node-status": "{result.status.label()}",
                                "aria-label": "Jump to node {result.label}",
                                onclick: move |_| on_navigation_jump_node.call(node_id.clone()),
                                span { class: "node-navigation-result-name", "{result.label}" }
                                span { class: "node-navigation-result-kind", "{result.kind}" }
                                span { class: "node-navigation-result-status", "{result.status.label()}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn NavigationMinimap(navigation_minimap: Vec<MinimapNodeProjection>) -> Element {
    rsx! {
        div {
            class: "node-navigation-minimap",
            "data-testid": "node-navigation-minimap",
            role: "img",
            "aria-label": "Node graph overview minimap",
            for point in navigation_minimap {
                {
                    let point_style = minimap_point_style(&point);
                    rsx! {
                        span {
                            key: "{point.node_id}",
                            class: "node-navigation-minimap-point",
                            style: "{point_style}",
                            "data-testid": "node-navigation-minimap-point-{point.node_id}",
                            "data-node-id": "{point.node_id}",
                            "data-node-status": "{point.status.label()}",
                            "aria-label": "Node {point.node_id} overview point"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn NodeTemplatePanel(
    template_query: String,
    template_results: Vec<NodeTemplateRecord>,
    on_template_query: EventHandler<String>,
    on_add_template_node: EventHandler<String>,
) -> Element {
    rsx! {
        section {
            class: "node-template-panel",
            "data-testid": "node-template-panel",
            "aria-label": "Add node from template",
            div {
                class: "node-template-search-row",
                input {
                    class: "node-template-search",
                    "data-testid": "node-template-search",
                    "aria-label": "Search add node templates",
                    r#type: "search",
                    placeholder: "Search templates…",
                    value: template_query,
                    oninput: move |event| on_template_query.call(event.value()),
                }
            }
            div {
                class: "node-template-results",
                "data-testid": "node-template-results",
                if template_results.is_empty() {
                    div {
                        class: "node-template-empty",
                        "data-testid": "node-template-empty",
                        "No matching templates"
                    }
                } else {
                    for template in template_results {
                        {
                            let template_id = template.id.to_string();
                            let disabled = template_requires_shell_input(&template);
                            let button_label = template_button_label(&template);
                            let category = template_category_label(template.category);
                            rsx! {
                                button {
                                    key: "{template_id}",
                                    class: "node-template-result",
                                    "data-testid": "node-template-result-{template_id}",
                                    "data-template-id": "{template_id}",
                                    "data-template-category": "{category}",
                                    "aria-label": "Add node template {template.label}",
                                    disabled,
                                    onclick: move |_| {
                                        if !disabled {
                                            on_add_template_node.call(template_id.clone());
                                        }
                                    },
                                    span { class: "node-template-result-name", "{button_label}" }
                                    span { class: "node-template-result-kind", "{category}" }
                                    span { class: "node-template-result-description", "{template.description}" }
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
fn NavigationPanel(
    navigation_query: String,
    navigation_filter: NavigationStatusFilter,
    navigation_results: Vec<NavigationSearchResult>,
    navigation_minimap: Vec<MinimapNodeProjection>,
    on_navigation_query: EventHandler<String>,
    on_navigation_filter_all: EventHandler<MouseEvent>,
    on_navigation_filter_running: EventHandler<MouseEvent>,
    on_navigation_filter_completed: EventHandler<MouseEvent>,
    on_navigation_filter_error: EventHandler<MouseEvent>,
    on_navigation_jump_node: EventHandler<String>,
    on_navigation_jump_upstream: EventHandler<MouseEvent>,
    on_navigation_jump_downstream: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        section {
            class: "node-navigation-panel",
            "data-testid": "node-navigation-panel",
            "aria-label": "Node graph navigation",
            div {
                class: "node-navigation-search-row",
                input {
                    class: "node-navigation-search",
                    "data-testid": "node-navigation-search",
                    "aria-label": "Search node graph by name, type, or status",
                    r#type: "search",
                    placeholder: "Search nodes…",
                    value: navigation_query,
                    oninput: move |event| on_navigation_query.call(event.value()),
                }
                span {
                    class: "node-navigation-active-filter",
                    "data-testid": "node-navigation-active-filter",
                    "Filter: {navigation_filter.label()}"
                }
            }
            div {
                class: "node-navigation-filter-row",
                "data-testid": "node-navigation-filter-row",
                NavigationFilterButton {
                    test_id: "node-navigation-filter-all",
                    label: "all",
                    active: matches!(navigation_filter, NavigationStatusFilter::Any),
                    onclick: on_navigation_filter_all,
                }
                NavigationFilterButton {
                    test_id: "node-navigation-filter-running",
                    label: "running",
                    active: matches!(navigation_filter, NavigationStatusFilter::Only(seaglass_ui_model::flow::navigation::NodeNavigationStatus::Running)),
                    onclick: on_navigation_filter_running,
                }
                NavigationFilterButton {
                    test_id: "node-navigation-filter-completed",
                    label: "completed",
                    active: matches!(navigation_filter, NavigationStatusFilter::Only(seaglass_ui_model::flow::navigation::NodeNavigationStatus::Completed)),
                    onclick: on_navigation_filter_completed,
                }
                NavigationFilterButton {
                    test_id: "node-navigation-filter-error",
                    label: "error",
                    active: matches!(navigation_filter, NavigationStatusFilter::Only(seaglass_ui_model::flow::navigation::NodeNavigationStatus::Error)),
                    onclick: on_navigation_filter_error,
                }
            }
            div {
                class: "node-navigation-jump-row",
                "data-testid": "node-navigation-jump-row",
                button {
                    class: "node-navigation-jump",
                    "data-testid": "node-navigation-jump-upstream",
                    "aria-label": "Jump to upstream node",
                    onclick: on_navigation_jump_upstream,
                    "Upstream"
                }
                button {
                    class: "node-navigation-jump",
                    "data-testid": "node-navigation-jump-downstream",
                    "aria-label": "Jump to downstream node",
                    onclick: on_navigation_jump_downstream,
                    "Downstream"
                }
            }
            NavigationSearchResults {
                navigation_results,
                on_navigation_jump_node,
            }
            NavigationMinimap { navigation_minimap }
        }
    }
}

#[component]
pub(super) fn ControlsPanel(
    zoom_percent: i32,
    run_state: super::RunButtonState,
    exec_state: seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState,
    exec_status_text: String,
    navigation_query: String,
    navigation_filter: NavigationStatusFilter,
    navigation_results: Vec<NavigationSearchResult>,
    navigation_minimap: Vec<MinimapNodeProjection>,
    template_query: String,
    template_results: Vec<NodeTemplateRecord>,
    zoom_in: EventHandler<MouseEvent>,
    zoom_out: EventHandler<MouseEvent>,
    reset_view: EventHandler<MouseEvent>,
    fit_to_content: EventHandler<MouseEvent>,
    on_run: EventHandler<MouseEvent>,
    on_navigation_query: EventHandler<String>,
    on_navigation_filter_all: EventHandler<MouseEvent>,
    on_navigation_filter_running: EventHandler<MouseEvent>,
    on_navigation_filter_completed: EventHandler<MouseEvent>,
    on_navigation_filter_error: EventHandler<MouseEvent>,
    on_navigation_jump_node: EventHandler<String>,
    on_navigation_jump_upstream: EventHandler<MouseEvent>,
    on_navigation_jump_downstream: EventHandler<MouseEvent>,
    on_template_query: EventHandler<String>,
    on_add_template_node: EventHandler<String>,
) -> Element {
    rsx! {
        div {
            class: "flow-controls",
            FlowIconButton {
                test_id: "flow-zoom-in",
                title: "Zoom In (Ctrl + Mouse Wheel)",
                label: "+",
                onclick: zoom_in,
            }
            FlowIconButton {
                test_id: "flow-zoom-out",
                title: "Zoom Out (Ctrl + Mouse Wheel)",
                label: "−",
                onclick: zoom_out,
            }
            div {
                class: "zoom-level",
                title: "Current zoom level",
                "{zoom_percent}%"
            }
            FlowIconButton {
                test_id: "flow-zoom-reset",
                title: "Reset View (Ctrl+0)",
                label: "⌂",
                onclick: reset_view,
            }
            FlowIconButton {
                test_id: "flow-zoom-fit",
                title: "Fit to Content",
                label: "⛶",
                onclick: fit_to_content,
            }
            NavigationPanel {
                navigation_query,
                navigation_filter,
                navigation_results,
                navigation_minimap,
                on_navigation_query,
                on_navigation_filter_all,
                on_navigation_filter_running,
                on_navigation_filter_completed,
                on_navigation_filter_error,
                on_navigation_jump_node,
                on_navigation_jump_upstream,
                on_navigation_jump_downstream,
            }
            NodeTemplatePanel {
                template_query,
                template_results,
                on_template_query,
                on_add_template_node,
            }
            span { class: "flow-controls-divider" }
            div {
                "data-testid": "flow-run-pipeline",
                seaglass_ui::components::button::Button {
                    variant: seaglass_ui::components::button::ButtonVariant::Primary,
                    scale: seaglass_ui::components::button::ButtonSize::Small,
                    onclick: on_run,
                    is_disabled: !run_state.can_run,
                    "{run_state.run_label}"
                }
            }
            if !matches!(
                &exec_state,
                seaglass_viewmodel::display::pipeline_run_logic::ExecutionDisplayState::Idle
            ) {
                ExecutionStatusBar {
                    exec_state,
                    exec_status_text,
                }
            }
        }
    }
}
