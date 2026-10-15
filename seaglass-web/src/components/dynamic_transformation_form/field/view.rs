//! Rendering helpers for dynamic parameter fields.

use dioxus::prelude::*;

type ParameterDef = seaglass_viewmodel::display::transformation_registry_types::ParameterDef;
type Values = std::collections::HashMap<String, String>;

const DATE_FORMAT_OPTIONS: &[&str] = &[
    "%Y-%m-%d (2024-01-15)",
    "%d/%m/%Y (15/01/2024)",
    "%m/%d/%Y (01/15/2024)",
    "%Y-%m-%d %H:%M:%S (2024-01-15 14:30:00)",
    "%d %B %Y (15 January 2024)",
];

pub(super) fn render_by_hint(
    param_def: &ParameterDef,
    value_signal: Signal<String>,
    available_columns: Vec<String>,
    current_params: Values,
    on_change: EventHandler<()>,
) -> Element {
    match super::model::route_for_hint(&param_def.ui_hint) {
        super::model::Route::Text => render_text(value_signal, &param_def.description, on_change),
        super::model::Route::Number => render_number(value_signal, param_def, on_change),
        super::model::Route::Select => render_select(value_signal, param_def, on_change),
        super::model::Route::TextArea => {
            render_textarea(value_signal, &param_def.description, on_change)
        }
        super::model::Route::ColumnSelector => rsx! {
            super::super::inputs::ColumnSelectorInput { value_signal, available_columns, on_change }
        },
        super::model::Route::MultiColumnSelector => rsx! {
            super::super::inputs::MultiColumnSelectorInput { value_signal, available_columns, on_change }
        },
        super::model::Route::Checkbox => rsx! {
            super::super::inputs::CheckboxInput { param_def: param_def.clone(), value_signal, on_change }
        },
        super::model::Route::RegexBuilder => render_regex_builder(value_signal, on_change),
        super::model::Route::DatePicker => render_date_picker(value_signal, on_change),
        super::model::Route::SqlAutocomplete => rsx! {
            super::super::inputs::SqlAutocompleteInput {
                param_def: param_def.clone(),
                value_signal,
                available_columns,
                on_change,
            }
        },
        super::model::Route::MappingEditor => {
            super::rich::render_mapping(value_signal, param_def, available_columns, on_change)
        }
        super::model::Route::ExpressionBuilder => rsx! {
            super::super::inputs::ExpressionBuilderInput {
                param_def: param_def.clone(),
                value_signal,
                available_columns,
                current_params,
                on_change,
            }
        },
        super::model::Route::AggregationBuilder => rsx! {
            crate::components::aggregation_builder::AggregationBuilderInput {
                value_signal,
                available_columns,
                on_change,
            }
        },
        super::model::Route::SqlQueryEditor => super::rich::render_sql_query(
            value_signal,
            available_columns,
            current_params,
            on_change,
        ),
    }
}

fn render_text(
    mut value_signal: Signal<String>,
    description: &str,
    on_change: EventHandler<()>,
) -> Element {
    let desc = description.to_string();
    rsx! {
        seaglass_ui::primitives::TerminalInput {
            value: Some(value_signal.read().clone()),
            placeholder: Some(desc),
            oninput: Some(EventHandler::new(move |value: String| {
                value_signal.set(value);
                on_change.call(());
            })),
        }
    }
}

fn render_number(
    mut value_signal: Signal<String>,
    param_def: &ParameterDef,
    on_change: EventHandler<()>,
) -> Element {
    let placeholder = super::model::number_placeholder(param_def.default_value.as_ref());

    rsx! {
        seaglass_ui::primitives::TerminalInput {
            input_type: "number",
            value: Some(value_signal.read().clone()),
            placeholder: Some(placeholder),
            oninput: Some(EventHandler::new(move |value: String| {
                value_signal.set(value);
                on_change.call(());
            })),
        }
    }
}

fn render_select(
    mut value_signal: Signal<String>,
    param_def: &ParameterDef,
    on_change: EventHandler<()>,
) -> Element {
    let options = super::model::enum_options(&param_def.param_type);

    rsx! {
        seaglass_ui::primitives::TerminalSelect {
            value: value_signal.read().clone(),
            options,
            placeholder: "Select...",
            on_change: EventHandler::new(move |value: String| {
                value_signal.set(value);
                on_change.call(());
            }),
        }
    }
}

fn render_textarea(
    mut value_signal: Signal<String>,
    description: &str,
    on_change: EventHandler<()>,
) -> Element {
    let desc = description.to_string();
    rsx! {
        seaglass_ui::primitives::TerminalInput {
            value: Some(value_signal.read().clone()),
            placeholder: Some(desc),
            oninput: Some(EventHandler::new(move |value: String| {
                value_signal.set(value);
                on_change.call(());
            })),
            class: Some("input--textarea".to_string()),
        }
    }
}

fn render_regex_builder(mut value_signal: Signal<String>, on_change: EventHandler<()>) -> Element {
    rsx! {
        div {
            class: "form-group-row",
            seaglass_ui::primitives::TerminalInput {
                value: Some(value_signal.read().clone()),
                placeholder: Some("Enter regex pattern".to_string()),
                class: Some("flex-grow-1".to_string()),
                oninput: Some(EventHandler::new(move |value: String| {
                    value_signal.set(value);
                    on_change.call(());
                })),
            }
            seaglass_ui::primitives::TerminalButton {
                variant: seaglass_ui::primitives::ButtonVariant::Secondary,
                scale: seaglass_ui::primitives::ButtonSize::Small,
                onclick: Some(EventHandler::new(move |_| {})),
                "Test"
            }
        }
    }
}

fn render_date_picker(mut value_signal: Signal<String>, on_change: EventHandler<()>) -> Element {
    debug_assert!(value_signal().len() <= value_signal().capacity());
    debug_assert!(std::mem::align_of_val(&on_change) > 0);

    rsx! {
        div {
            class: "form-group-col",
            seaglass_ui::primitives::TerminalInput {
                value: Some(value_signal.read().clone()),
                placeholder: Some("%Y-%m-%d".to_string()),
                oninput: Some(EventHandler::new(move |value: String| {
                    value_signal.set(value);
                    on_change.call(());
                })),
            }
            seaglass_ui::primitives::TerminalSelect {
                value: "".to_string(),
                options: DATE_FORMAT_OPTIONS.iter().map(|option| (*option).to_string()).collect(),
                placeholder: "Common formats...",
                on_change: EventHandler::new(move |selected: String| {
                    if !selected.is_empty() {
                        let format = selected.split(' ').next().unwrap_or("").to_string();
                        value_signal.set(format);
                        on_change.call(());
                    }
                }),
            }
        }
    }
}
