use dioxus::prelude::*;

/// Creates an update closure that clones the state, applies a field setter, and propagates.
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

fn column_options(available_columns: &[String]) -> Vec<(String, String)> {
    let mut options = vec![(String::new(), "Select a column...".to_string())];
    options.extend(
        available_columns
            .iter()
            .map(|column| (column.clone(), column.clone())),
    );
    options
}

#[component]
pub fn DataQualityRuleForm(
    state: seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    available_columns: Vec<String>,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    rsx! {
        div {
            class: "custom-rule-container",
            "data-testid": "data-quality-rule-form",

            h3 { class: "custom-rule-header", "📊 Data Quality Configuration" }

            DqColumnSelector {
                state: state.clone(),
                available_columns,
                on_state_change,
            }

            DqThresholdFields { state: state.clone(), on_state_change }
            DqRangeFields { state: state.clone(), on_state_change }

            crate::components::advanced_validation::utils::FormField {
                label: "Pattern (Regex)".to_string(),
                is_required: false,
                crate::components::advanced_validation::utils::FormInput {
                    value: state.dq_pattern.clone(),
                    placeholder: "e.g., ^[A-Z]{2}\\d{4}$".to_string(),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.dq_pattern = value,
                    ),
                }
            }
        }
    }
}

/// Target column selector row.
#[component]
fn DqColumnSelector(
    state: seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    available_columns: Vec<String>,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    rsx! {
        div {
            class: "form-row",
            crate::components::advanced_validation::utils::FormField {
                label: "Target Column".to_string(),
                is_required: true,
                crate::components::advanced_validation::utils::FormSelect {
                    value: state.dq_column.clone(),
                    options: column_options(&available_columns),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.dq_column = value,
                    ),
                }
            }
        }
    }
}

/// Completeness, null rate, outlier rate, z-score threshold fields.
#[component]
fn DqThresholdFields(
    state: seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    rsx! {
        div {
            class: "form-row cross-pipeline-grid",
            crate::components::advanced_validation::utils::FormField {
                label: "Min Completeness (0-1)".to_string(),
                is_required: false,
                crate::components::advanced_validation::utils::FormInput {
                    value: state.dq_min_completeness.clone(),
                    placeholder: "0.95".to_string(),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.dq_min_completeness = value,
                    ),
                }
            }
            crate::components::advanced_validation::utils::FormField {
                label: "Max Null Rate (0-1)".to_string(),
                is_required: false,
                crate::components::advanced_validation::utils::FormInput {
                    value: state.dq_max_null_rate.clone(),
                    placeholder: "0.05".to_string(),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.dq_max_null_rate = value,
                    ),
                }
            }
        }
        div {
            class: "form-row cross-pipeline-grid",
            crate::components::advanced_validation::utils::FormField {
                label: "Max Outlier Rate (0-1)".to_string(),
                is_required: false,
                crate::components::advanced_validation::utils::FormInput {
                    value: state.dq_max_outlier_rate.clone(),
                    placeholder: "0.02".to_string(),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.dq_max_outlier_rate = value,
                    ),
                }
            }
            crate::components::advanced_validation::utils::FormField {
                label: "Z-Score Threshold".to_string(),
                is_required: false,
                crate::components::advanced_validation::utils::FormInput {
                    value: state.dq_z_score_threshold.clone(),
                    placeholder: "2.0".to_string(),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.dq_z_score_threshold = value,
                    ),
                }
            }
        }
    }
}

/// Value range min/max fields.
#[component]
fn DqRangeFields(
    state: seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    rsx! {
        div {
            class: "form-row cross-pipeline-grid",
            crate::components::advanced_validation::utils::FormField {
                label: "Value Range Min".to_string(),
                is_required: false,
                crate::components::advanced_validation::utils::FormInput {
                    value: state.dq_value_range_min.clone(),
                    placeholder: "0".to_string(),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.dq_value_range_min = value,
                    ),
                }
            }
            crate::components::advanced_validation::utils::FormField {
                label: "Value Range Max".to_string(),
                is_required: false,
                crate::components::advanced_validation::utils::FormInput {
                    value: state.dq_value_range_max.clone(),
                    placeholder: "100".to_string(),
                    is_disabled: false,
                    on_change: field_updater(
                        &state,
                        on_state_change,
                        |state, value| state.dq_value_range_max = value,
                    ),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    const FIRST_INDEX: usize = 0;
    const SECOND_INDEX: usize = 1;
    const OPTION_COUNT: usize = 2;

    #[test]
    fn column_options_include_available_column() {
        let columns = vec!["amount".to_string()];
        let options = super::column_options(&columns);

        assert_eq!(options.len(), OPTION_COUNT);
        assert_eq!(
            options[SECOND_INDEX],
            ("amount".to_string(), "amount".to_string()),
        );
    }

    #[test]
    fn column_options_handles_no_columns() {
        let options = super::column_options(&[]);

        assert_eq!(
            options[FIRST_INDEX],
            (String::new(), "Select a column...".to_string()),
        );
        assert_eq!(options.len(), FIRST_INDEX + 1);
    }
}
