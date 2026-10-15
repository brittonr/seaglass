//! Secondary controls for transformation configuration.

use dioxus::prelude::*;

#[derive(Props, Clone, PartialEq)]
pub(super) struct Props {
    pub available_columns: Vec<String>,
    pub selected_transformation: Signal<String>,
    pub params_signal: Signal<String>,
    pub output_mode_signal: Signal<String>,
    pub custom_column_signal: Signal<String>,
    pub is_show_output_mode: bool,
}

#[component]
pub(super) fn Secondary(props: Props) -> Element {
    let mut output_mode_signal = props.output_mode_signal;
    let mut custom_column_signal = props.custom_column_signal;
    let mut params_signal = props.params_signal;

    rsx! {
        div {
            class: "transformation-secondary-controls",
            "data-testid": "transform-secondary-controls",
            if props.is_show_output_mode {
                select {
                    class: "output-mode-select compact",
                    "data-testid": "output-mode-select",
                    value: "{output_mode_signal}",
                    title: "Choose where to put the transformation result",
                    onchange: move |event: Event<FormData>| output_mode_signal.set(event.value()),
                    option { value: "replace", "Replace Original" }
                    option { value: "newcolumn", "Create New Column" }
                }
                if output_mode_signal.read().as_str() == "newcolumn" {
                    input {
                        class: "custom-column-name compact",
                        placeholder: "New column name (e.g. column_uppercase)",
                        title: "Enter a name for the new column that will be created",
                        value: "{custom_column_signal}",
                        oninput: move |event| custom_column_signal.set(event.value()),
                    }
                }
            }
            super::params::Renderer {
                transformation_type: (props.selected_transformation)(),
                params_string: props.params_signal.read().clone(),
                available_columns: props.available_columns.clone(),
                on_params_change: move |new_params| params_signal.set(new_params),
            }
        }
    }
}
