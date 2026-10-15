use dioxus::prelude::*;
use seaglass_validation_viewmodel::validation_service_types::{
    AdvancedValidationRule, RuleCategory,
};

fn new_state() -> seaglass_viewmodel::display::rule_builder_state::RuleBuilderState {
    seaglass_viewmodel::display::rule_builder_state::RuleBuilderState::new_at(
        crate::time::command_timestamp(),
    )
}

#[component]
pub fn RuleBuilderView(
    state: seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    available_columns: Vec<String>,
    available_pipelines: Vec<String>,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
    on_rule_save: EventHandler<AdvancedValidationRule>,
) -> Element {
    let local_state = use_signal(|| state.clone());

    rsx! {
        div {
            class: "rule-builder-view",
            "data-testid": "rule-builder-view",

            BasicInfoSection { local_state, on_state_change }

            RuleTypeConfig {
                local_state,
                available_columns,
                available_pipelines,
                on_state_change,
            }

            ActionButtons { local_state, on_state_change, on_rule_save }
        }
    }
}

/// Name, type, description, severity, execution context fields.
#[component]
fn BasicInfoSection(
    mut local_state: Signal<seaglass_viewmodel::display::rule_builder_state::RuleBuilderState>,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    rsx! {
        div {
            class: "form-section",
            h3 { class: "custom-rule-header", "📝 Basic Information" }

            NameAndTypeRow { local_state, on_state_change }

            crate::components::advanced_validation::utils::FormField {
                label: "Description".to_string(),
                is_required: true,
                crate::components::advanced_validation::utils::FormTextarea {
                    value: local_state().description.clone(),
                    placeholder: "Describe what this rule validates...".to_string(),
                    rows: super::model::DESCRIPTION_ROWS,
                    on_change: move |value: String| {
                        let mut state = local_state();
                        state.description = value;
                        local_state.set(state.clone());
                        on_state_change.call(state);
                    },
                }
            }

            SeverityAndContextRow { local_state, on_state_change }
        }
    }
}

/// Row with rule name and rule type selectors.
#[component]
fn NameAndTypeRow(
    mut local_state: Signal<seaglass_viewmodel::display::rule_builder_state::RuleBuilderState>,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    rsx! {
        div {
            class: "form-row cross-pipeline-grid",
            crate::components::advanced_validation::utils::FormField {
                label: "Rule Name".to_string(),
                is_required: true,
                crate::components::advanced_validation::utils::FormInput {
                    value: local_state().rule_name.clone(),
                    placeholder: "Enter rule name...".to_string(),
                    is_disabled: false,
                    on_change: move |value: String| {
                        let mut state = local_state();
                        state.rule_name = value;
                        local_state.set(state.clone());
                        on_state_change.call(state);
                    },
                }
            }
            crate::components::advanced_validation::utils::FormField {
                label: "Rule Type".to_string(),
                is_required: false,
                crate::components::advanced_validation::utils::FormSelect {
                    value: format!("{:?}", local_state().rule_type),
                    options: vec![
                        ("Custom".to_string(), "Custom Logic".to_string()),
                        ("DataQuality".to_string(), "Data Quality".to_string()),
                        ("CrossPipeline".to_string(), "Cross-Pipeline".to_string()),
                        ("Schema".to_string(), "Schema Validation".to_string()),
                        ("BusinessLogic".to_string(), "Business Logic".to_string()),
                    ],
                    is_disabled: false,
                    on_change: move |value: String| {
                        let mut state = local_state();
                        state.rule_type = super::model::parse_category(&value);
                        local_state.set(state.clone());
                        on_state_change.call(state);
                    },
                }
            }
        }
    }
}

/// Row with severity and execution context selectors.
#[component]
fn SeverityAndContextRow(
    mut local_state: Signal<seaglass_viewmodel::display::rule_builder_state::RuleBuilderState>,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    rsx! {
        div {
            class: "form-row cross-pipeline-grid",
            crate::components::advanced_validation::utils::FormField {
                label: "Severity".to_string(),
                is_required: false,
                crate::components::advanced_validation::utils::FormSelect {
                    value: format!("{:?}", local_state().severity),
                    options: vec![
                        ("Critical".to_string(), "🔴 Critical".to_string()),
                        ("Error".to_string(), "❌ Error".to_string()),
                        ("Warning".to_string(), "⚠️ Warning".to_string()),
                        ("Info".to_string(), "ℹ️ Info".to_string()),
                    ],
                    is_disabled: false,
                    on_change: move |value: String| {
                        let mut state = local_state();
                        state.severity = super::model::parse_severity(&value);
                        local_state.set(state.clone());
                        on_state_change.call(state);
                    },
                }
            }
            crate::components::advanced_validation::utils::FormField {
                label: "Execution Context".to_string(),
                is_required: false,
                crate::components::advanced_validation::utils::FormSelect {
                    value: format!("{:?}", local_state().execution_context),
                    options: vec![
                        ("PreExecution".to_string(), "Before Pipeline".to_string()),
                        ("PostNode".to_string(), "After Each Node".to_string()),
                        ("PostExecution".to_string(), "After Pipeline".to_string()),
                        ("OnDataChange".to_string(), "On Data Change".to_string()),
                    ],
                    is_disabled: false,
                    on_change: move |value: String| {
                        let mut state = local_state();
                        state.execution_context = super::model::parse_execution_context(&value);
                        local_state.set(state.clone());
                        on_state_change.call(state);
                    },
                }
            }
        }
    }
}

/// Render the rule-type-specific configuration form.
#[component]
fn RuleTypeConfig(
    mut local_state: Signal<seaglass_viewmodel::display::rule_builder_state::RuleBuilderState>,
    available_columns: Vec<String>,
    available_pipelines: Vec<String>,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    let propagate =
        move |new_state: seaglass_viewmodel::display::rule_builder_state::RuleBuilderState| {
            local_state.set(new_state.clone());
            on_state_change.call(new_state);
        };

    match local_state().rule_type {
        RuleCategory::DataQuality => rsx! {
            crate::components::advanced_validation::forms::data::quality::rule::form::DataQualityRuleForm {
                state: local_state(),
                available_columns,
                on_state_change: propagate,
            }
        },
        RuleCategory::CrossPipeline => {
            rsx! {
                crate::components::advanced_validation::forms::cross::pipeline::rule::form::CrossPipelineRuleForm {
                    state: local_state(),
                    available_pipelines,
                    available_columns,
                    on_state_change: propagate,
                }
            }
        }
        _ => rsx! {
            crate::components::advanced_validation::forms::custom::rule::form::CustomRuleForm {
                state: local_state(),
                available_columns,
                on_state_change: propagate,
            }
        },
    }
}

/// Reset and save buttons.
#[component]
fn ActionButtons(
    mut local_state: Signal<seaglass_viewmodel::display::rule_builder_state::RuleBuilderState>,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
    on_rule_save: EventHandler<AdvancedValidationRule>,
) -> Element {
    rsx! {
        div {
            class: "form-actions flex gap-md justify-end pt-lg border-t",
            button {
                class: "btn btn-secondary",
                onclick: move |_| {
                    let state = new_state();
                    local_state.set(state.clone());
                    on_state_change.call(state);
                },
                "🔄 Reset"
            }
            button {
                class: "btn btn-primary",
                onclick: move |_| {
                    match local_state().to_validation_rule_at(crate::time::command_timestamp()) {
                        Ok(rule) => on_rule_save.call(rule),
                        Err(error) => tracing::debug!("Validation error: {error}"),
                    }
                },
                "💾 Save Rule"
            }
        }
    }
}
