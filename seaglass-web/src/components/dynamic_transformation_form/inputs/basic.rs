//! Basic input components for transformation forms.
//!
//! Tiger Style: Small, focused input components.

use dioxus::prelude::*;

type ParameterDef = seaglass_viewmodel::display::transformation_registry_types::ParameterDef;
type Values = std::collections::HashMap<String, String>;

const COLUMN_PARAM: &str = "column";

/// Column selector dropdown input.
#[component]
pub fn ColumnSelectorInput(
    mut value_signal: Signal<String>,
    available_columns: Vec<String>,
    on_change: EventHandler<()>,
) -> Element {
    rsx! {
        crate::components::column::select::view::View {
            value: value_signal.read().clone(),
            on_change: move |new_value| {
                value_signal.set(new_value);
                on_change.call(());
            },
            available_columns,
            placeholder: "Select column".to_string(),
            class: "dynamic-column-select".to_string(),
        }
    }
}

/// Checkbox input for boolean parameters.
#[component]
pub fn CheckboxInput(
    #[allow(unused_variables)] param_def: ParameterDef,
    mut value_signal: Signal<String>,
    on_change: EventHandler<()>,
) -> Element {
    let is_checked = use_signal(move || *value_signal.read() == "true");

    rsx! {
        seaglass_ui::primitives::TerminalCheckbox {
            checked: is_checked,
            label: None,
            on_change: move |checked: bool| {
                value_signal.set(checked.to_string());
                on_change.call(());
            },
        }
    }
}

/// SQL autocomplete input for SQL expressions.
#[component]
pub fn SqlAutocompleteInput(
    param_def: ParameterDef,
    mut value_signal: Signal<String>,
    available_columns: Vec<String>,
    on_change: EventHandler<()>,
) -> Element {
    rsx! {
        div {
            class: "form-group-col",
            "data-testid": "basic-input",
            crate::components::sql_autocomplete::SqlAutocomplete {
                value: value_signal.read().clone(),
                on_change: move |new_value| {
                    value_signal.set(new_value);
                    on_change.call(());
                },
                available_columns,
                placeholder: param_def.description.clone(),
                is_disabled: false,
                class: "dynamic-sql-input".to_string(),
            }
            if param_def.required {
                div {
                    class: "help-text text-sm text-warning",
                    "* Required field"
                }
            }
        }
    }
}

/// Expression builder input for complex expressions.
#[component]
pub fn ExpressionBuilderInput(
    param_def: ParameterDef,
    mut value_signal: Signal<String>,
    available_columns: Vec<String>,
    current_params: Values,
    on_change: EventHandler<()>,
) -> Element {
    let column_name = current_params
        .get(COLUMN_PARAM)
        .cloned()
        .unwrap_or_default();

    rsx! {
        crate::components::expression_builder::ExpressionBuilder {
            value: value_signal.read().clone(),
            on_change: move |new_value| {
                value_signal.set(new_value);
                on_change.call(());
            },
            available_columns,
            column_name,
            placeholder: param_def.description.clone(),
        }
    }
}
