use dioxus::prelude::*;
use seaglass_validation_viewmodel::validation_service_types::CrossPipelineValidationType;

fn field_updater(
    current: &seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    on_change: EventHandler<seaglass_viewmodel::display::rule_builder_state::RuleBuilderState>,
    setter: fn(&mut seaglass_viewmodel::display::rule_builder_state::RuleBuilderState, String),
) -> impl FnMut(String) {
    let current = current.clone();
    move |value: String| {
        let mut next = current.clone();
        setter(&mut next, value);
        on_change.call(next);
    }
}

fn parse_type(value: &str) -> CrossPipelineValidationType {
    match value {
        "ExactMatch" => CrossPipelineValidationType::ExactMatch,
        "FuzzyMatch" => CrossPipelineValidationType::FuzzyMatch,
        "RangeCheck" => CrossPipelineValidationType::RangeCheck,
        "RowCount" => CrossPipelineValidationType::RowCount,
        "Aggregation" => CrossPipelineValidationType::Aggregation,
        _ => CrossPipelineValidationType::ExactMatch,
    }
}

/// Build select options from a list of names with a placeholder.
fn select_options(placeholder: &str, items: &[String]) -> Vec<(String, String)> {
    let mut options = vec![(String::new(), placeholder.to_string())];
    options.extend(items.iter().map(|item| (item.clone(), item.clone())));
    options
}

#[component]
pub fn CrossPipelineRuleForm(
    state: seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    available_pipelines: Vec<String>,
    available_columns: Vec<String>,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    rsx! {
        div {
            class: "custom-rule-container",
            "data-testid": "cross-pipeline-rule-form",

            h3 { class: "custom-rule-header", "🔗 Cross-Pipeline Configuration" }

            CpSourceRow {
                state: state.clone(),
                available_pipelines: available_pipelines.clone(),
                available_columns: available_columns.clone(),
                on_state_change,
            }
            CpTargetRow {
                state: state.clone(),
                available_pipelines,
                available_columns,
                on_state_change,
            }
            CpValidationRow { state: state.clone(), on_state_change }
        }
    }
}

/// Source pipeline and column selectors.
#[component]
fn CpSourceRow(
    state: seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    available_pipelines: Vec<String>,
    available_columns: Vec<String>,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    rsx! {
        div {
            class: "form-row cross-pipeline-grid",
            crate::components::advanced_validation::utils::FormField {
                label: "Source Pipeline".to_string(),
                is_required: true,
                crate::components::advanced_validation::utils::FormSelect {
                    value: state.cp_source_pipeline.clone(),
                    options: select_options("Select source pipeline...", &available_pipelines),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.cp_source_pipeline = value,
                    ),
                }
            }
            crate::components::advanced_validation::utils::FormField {
                label: "Source Column".to_string(),
                is_required: true,
                crate::components::advanced_validation::utils::FormSelect {
                    value: state.cp_source_column.clone(),
                    options: select_options("Select source column...", &available_columns),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.cp_source_column = value,
                    ),
                }
            }
        }
    }
}

/// Target pipeline and column selectors.
#[component]
fn CpTargetRow(
    state: seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    available_pipelines: Vec<String>,
    available_columns: Vec<String>,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    rsx! {
        div {
            class: "form-row cross-pipeline-grid",
            crate::components::advanced_validation::utils::FormField {
                label: "Target Pipeline".to_string(),
                is_required: true,
                crate::components::advanced_validation::utils::FormSelect {
                    value: state.cp_target_pipeline.clone(),
                    options: select_options("Select target pipeline...", &available_pipelines),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.cp_target_pipeline = value,
                    ),
                }
            }
            crate::components::advanced_validation::utils::FormField {
                label: "Target Column".to_string(),
                is_required: true,
                crate::components::advanced_validation::utils::FormSelect {
                    value: state.cp_target_column.clone(),
                    options: select_options("Select target column...", &available_columns),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.cp_target_column = value,
                    ),
                }
            }
        }
    }
}

/// Validation type, tolerance, and aggregation type.
#[component]
fn CpValidationRow(
    state: seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    rsx! {
        div {
            class: "form-row cross-pipeline-grid",
            crate::components::advanced_validation::utils::FormField {
                label: "Validation Type".to_string(),
                is_required: true,
                crate::components::advanced_validation::utils::FormSelect {
                    value: format!("{:?}", state.cp_validation_type),
                    options: vec![
                        ("ExactMatch".to_string(), "Exact Match".to_string()),
                        ("FuzzyMatch".to_string(), "Fuzzy Match".to_string()),
                        ("RangeCheck".to_string(), "Range Check".to_string()),
                        ("RowCount".to_string(), "Row Count".to_string()),
                        ("Aggregation".to_string(), "Aggregation".to_string()),
                    ],
                    is_disabled: false,
                    on_change: {
                        let current = state.clone();
                        move |value: String| {
                            let mut next = current.clone();
                            next.cp_validation_type = parse_type(&value);
                            on_state_change.call(next);
                        }
                    },
                }
            }
            crate::components::advanced_validation::utils::FormField {
                label: "Tolerance".to_string(),
                is_required: false,
                crate::components::advanced_validation::utils::FormInput {
                    value: state.cp_tolerance.clone(),
                    placeholder: "0.01".to_string(),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.cp_tolerance = value,
                    ),
                }
            }
        }
        crate::components::advanced_validation::utils::FormField {
            label: "Aggregation Type".to_string(),
            is_required: false,
            crate::components::advanced_validation::utils::FormSelect {
                value: state.cp_aggregation_type.clone(),
                options: vec![
                    (String::new(), "Select aggregation...".to_string()),
                    ("sum".to_string(), "Sum".to_string()),
                    ("avg".to_string(), "Average".to_string()),
                    ("count".to_string(), "Count".to_string()),
                    ("min".to_string(), "Minimum".to_string()),
                    ("max".to_string(), "Maximum".to_string()),
                ],
                is_disabled: false,
                on_change: field_updater(
                    &state,
                    on_state_change,
                    |state, value| state.cp_aggregation_type = value,
                ),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    const PLACEHOLDER: &str = "Select item...";
    const FIRST_INDEX: usize = 0;
    const SECOND_INDEX: usize = 1;
    const OPTION_COUNT: usize = 2;

    #[test]
    fn parse_type_accepts_known_value() {
        assert_eq!(
            super::parse_type("FuzzyMatch"),
            super::CrossPipelineValidationType::FuzzyMatch,
        );
    }

    #[test]
    fn parse_type_defaults_unknown_value() {
        assert_eq!(
            super::parse_type("not-a-validation-type"),
            super::CrossPipelineValidationType::ExactMatch,
        );
    }

    #[test]
    fn select_options_prepends_placeholder() {
        let items = vec!["alpha".to_string()];
        let options = super::select_options(PLACEHOLDER, &items);

        assert_eq!(options.len(), OPTION_COUNT);
        assert_eq!(
            options[FIRST_INDEX],
            (String::new(), PLACEHOLDER.to_string())
        );
        assert_eq!(
            options[SECOND_INDEX],
            ("alpha".to_string(), "alpha".to_string()),
        );
    }

    #[test]
    fn select_options_handles_empty_items() {
        let options = super::select_options(PLACEHOLDER, &[]);

        assert_eq!(options, vec![(String::new(), PLACEHOLDER.to_string())]);
    }
}
