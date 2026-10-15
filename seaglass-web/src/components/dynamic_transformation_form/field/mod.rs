//! Dynamic parameter field component.

mod model;
mod rich;
mod view;

use dioxus::prelude::*;

type ParameterDef = seaglass_viewmodel::display::transformation_registry_types::ParameterDef;
type Values = std::collections::HashMap<String, String>;

#[component]
pub fn ParameterInput(
    param_def: ParameterDef,
    param_values: Signal<Values>,
    param_name: String,
    available_columns: Vec<String>,
    current_params: Values,
    on_change: EventHandler<()>,
) -> Element {
    debug_assert!(!param_name.is_empty());
    debug_assert!(available_columns.len() <= available_columns.capacity());

    let initial = param_values
        .read()
        .get(&param_name)
        .cloned()
        .unwrap_or_default();
    let mut value_signal = use_signal(move || initial);
    let sync_name = param_name.clone();
    use_effect(move || {
        let val = param_values
            .read()
            .get(&sync_name)
            .cloned()
            .unwrap_or_default();
        if value_signal() != val {
            value_signal.set(val);
        }
    });
    let is_required = param_def.required;
    let write_name = param_name.clone();
    let wrapped_on_change = EventHandler::new(move |()| {
        param_values
            .write()
            .insert(write_name.clone(), value_signal.read().clone());
        on_change.call(());
    });

    rsx! {
        div {
            class: "parameter-input-row mb-sm",
            "data-testid": "param-input",
            label {
                class: "inline-block text-sm min-w-100",
                "{super::helpers::format_label(&param_def.name)}"
                if is_required {
                    span { class: "text-error ml-xs", "*" }
                }
                ":"
            }
            div {
                class: "flex-1 inline-block",
                {view::render_by_hint(
                    &param_def,
                    value_signal,
                    available_columns.clone(),
                    current_params.clone(),
                    wrapped_on_change,
                )}
            }
            if !param_def.description.is_empty() {
                span {
                    class: "parameter-help",
                    title: "{param_def.description}",
                    "i"
                }
            }
        }
    }
}
