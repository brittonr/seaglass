use dioxus::prelude::*;
use seaglass_validation_viewmodel::validation_service_types::{
    AdvancedValidationRule, CrossPipelineValidationType, ValidationTemplate,
};

type RuleBuilderState = seaglass_viewmodel::display::rule_builder_state::RuleBuilderState;
type TabKind = crate::components::advanced_validation::state::tab::state::Kind;

fn new_rule_builder_state() -> RuleBuilderState {
    RuleBuilderState::new_at(crate::time::command_timestamp())
}

fn rule_builder_state_from_rule(rule: AdvancedValidationRule) -> RuleBuilderState {
    RuleBuilderState::from_rule_at(rule, crate::time::command_timestamp())
}

fn rule_builder_state_from_template(template: ValidationTemplate) -> RuleBuilderState {
    RuleBuilderState::from_template_at(template, crate::time::command_timestamp())
}

#[derive(Props, Clone, PartialEq)]
struct TabContentProps {
    selected_tab: Signal<TabKind>,
    rule_builder_state: Signal<RuleBuilderState>,
    current_rules: Signal<Vec<AdvancedValidationRule>>,
    available_columns: Vec<String>,
    available_pipelines: Vec<String>,
    on_rule_created: EventHandler<AdvancedValidationRule>,
    on_rule_updated: EventHandler<AdvancedValidationRule>,
    on_rule_deleted: EventHandler<String>,
}

#[component]
pub fn AdvancedValidationPanel(
    is_panel_visible: bool,
    pipeline_name: String,
    available_columns: Vec<String>,
    available_pipelines: Vec<String>,
    on_close: EventHandler<()>,
    on_rule_created: EventHandler<AdvancedValidationRule>,
    on_rule_updated: EventHandler<AdvancedValidationRule>,
    on_rule_deleted: EventHandler<String>,
) -> Element {
    debug_assert!(pipeline_name.len() <= pipeline_name.capacity());
    debug_assert!(available_columns.len() <= available_columns.capacity());

    let selected_tab = use_signal(|| TabKind::RuleBuilder);
    let mut current_rules = use_signal(Vec::<AdvancedValidationRule>::new);
    let rule_builder_state = use_signal(new_rule_builder_state);
    let mut show_bulk_operations = use_signal(|| false);

    if !is_panel_visible {
        return rsx! {};
    }

    let close_bulk_operations = move |_| show_bulk_operations.set(false);

    rsx! {
        div {
            class: "panel panel-advanced-validation modal flex items-center justify-center",
            "data-testid": "advanced-validation-panel",
            div {
                class: "panel-body modal-content advanced-validation-modal",
                PanelHeader { pipeline_name, show_bulk_operations, on_close }
                TabNav { selected_tab }
                TabContent {
                    selected_tab,
                    rule_builder_state,
                    current_rules,
                    available_columns,
                    available_pipelines,
                    on_rule_created,
                    on_rule_updated,
                    on_rule_deleted,
                }
            }
            if show_bulk_operations() {
                crate::components::validation_bulk_operations::BulkOperationsContainer {
                    is_panel_visible: true,
                    current_rules: current_rules(),
                    on_close: close_bulk_operations,
                    on_rules_updated: move |rules: Vec<AdvancedValidationRule>| {
                        current_rules.set(rules);
                    },
                }
            }
        }
    }
}

#[component]
fn PanelHeader(
    pipeline_name: String,
    mut show_bulk_operations: Signal<bool>,
    on_close: EventHandler<()>,
) -> Element {
    rsx! {
        div {
            class: "panel-header modal-header flex justify-between items-center advanced-validation-header",
            div {
                h2 { class: "text-2xl font-semibold text-primary m-0", "🔍 Advanced Validation Rules" }
                p { class: "text-sm text-secondary mt-xs m-0", "Pipeline: {pipeline_name}" }
            }
            div {
                class: "flex gap-sm items-center",
                button {
                    class: "btn btn-secondary",
                    onclick: move |_| { show_bulk_operations.set(true); },
                    "📦 Bulk Operations"
                }
                button {
                    class: "btn btn-icon btn-ghost",
                    onclick: move |_| { on_close.call(()); },
                    "✕"
                }
            }
        }
    }
}

#[component]
fn TabNav(mut selected_tab: Signal<TabKind>) -> Element {
    rsx! {
        div {
            class: "tabs tabs-navigation bg-secondary border-b",
            for tab in TabKind::all() {
                button {
                    key: "{tab:?}",
                    class: if selected_tab() == tab { "tab active" } else { "tab" },
                    onclick: move |_| { selected_tab.set(tab); },
                    "{tab.icon()} {tab.label()}"
                }
            }
        }
    }
}

#[component]
fn TabContent(props: TabContentProps) -> Element {
    let mut selected_tab = props.selected_tab;
    let mut rule_builder_state = props.rule_builder_state;
    let mut current_rules = props.current_rules;
    let available_columns = props.available_columns;
    let available_pipelines = props.available_pipelines;
    let on_rule_created = props.on_rule_created;
    let on_rule_updated = props.on_rule_updated;
    let on_rule_deleted = props.on_rule_deleted;

    rsx! {
        div {
            class: "tab-content advanced-validation-content",
            match selected_tab() {
                TabKind::RuleBuilder => rsx! {
                    crate::components::advanced_validation::forms::rule::builder::view::RuleBuilderView {
                        state: rule_builder_state(),
                        available_columns,
                        available_pipelines,
                        on_state_change: move |state| rule_builder_state.set(state),
                        on_rule_save: move |rule: AdvancedValidationRule| {
                            on_rule_created.call(rule.clone());
                            let mut rules = current_rules();
                            rules.push(rule);
                            current_rules.set(rules);
                            rule_builder_state.set(new_rule_builder_state());
                        },
                    }
                },
                TabKind::RuleLibrary => rsx! {
                    crate::components::advanced_validation::views::rule::library::view::RuleLibraryView {
                        rules: current_rules(),
                        on_rule_edit: move |rule| {
                            rule_builder_state.set(rule_builder_state_from_rule(rule));
                            selected_tab.set(TabKind::RuleBuilder);
                        },
                        on_rule_delete: move |id: String| {
                            on_rule_deleted.call(id.clone());
                            let mut rules = current_rules();
                            rules.retain(|rule| rule.id != id);
                            current_rules.set(rules);
                        },
                        on_rule_toggle: move |(id, enabled): (String, bool)| {
                            let mut rules = current_rules();
                            if let Some(rule) = rules.iter_mut().find(|rule| rule.id == id) {
                                rule.enabled = enabled;
                                on_rule_updated.call(rule.clone());
                            }
                            current_rules.set(rules);
                        },
                    }
                },
                TabKind::CrossPipeline => rsx! {
                    crate::components::advanced_validation::views::cross::pipeline::view::CrossPipelineView {
                        available_pipelines,
                        available_columns,
                        on_validation_run: move |_: (
                            String,
                            String,
                            CrossPipelineValidationType,
                        )| {},
                    }
                },
                TabKind::Templates => rsx! {
                    crate::components::advanced_validation::views::templates::view::ValidationTemplatesView {
                        on_template_select: move |template| {
                            rule_builder_state.set(rule_builder_state_from_template(template));
                            selected_tab.set(TabKind::RuleBuilder);
                        },
                    }
                },
            }
        }
    }
}
