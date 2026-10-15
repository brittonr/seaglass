//! Validation edit form component for editing existing validation rules.

use dioxus::prelude::*;
use dioxus_radio::prelude::Radio;

mod model;
mod submit;
mod view;

/// Props for the validation edit form component.
#[derive(Props, Clone, PartialEq)]
pub struct Props {
    pub node_id: String,
    pub index: usize,
    pub validation: model::Rule,
    pub on_close: EventHandler<()>,
    pub pipeline_radio: Radio<model::PipelineData, model::Channel>,
    pub command_history_radio: Radio<model::History, model::Channel>,
}

/// Form for editing existing validation rules.
#[component]
pub fn ValidationEditForm(props: Props) -> Element {
    debug_assert!(!props.node_id.is_empty());
    debug_assert!(!props.validation.name.is_empty());

    let name = use_signal(|| props.validation.name.clone());
    let description = use_signal(|| props.validation.description.clone().unwrap_or_default());
    let expression = use_signal(|| props.validation.expression.clone().unwrap_or_default());
    let error_message = use_signal(|| props.validation.error_message.clone());
    let mode = use_signal(|| props.validation.mode.clone());
    let color = use_signal(|| props.validation.color.clone().unwrap_or_default());
    let tags = use_signal(|| props.validation.tags.join(", "));
    let show_examples = use_signal(|| false);

    let node_id = props.node_id.clone();
    let index = props.index;
    let mut pipeline_radio = props.pipeline_radio;
    let mut history_radio = props.command_history_radio;
    let on_close = props.on_close;
    let signals = model::ValueSignals {
        name,
        description,
        expression,
        error_message,
        mode,
        color,
        tags,
    };
    let update_rule = move |_| {
        submit::update(submit::Args {
            node_id: &node_id,
            index,
            signals,
            pipeline_radio: &mut pipeline_radio,
            history_radio: &mut history_radio,
            on_close: &on_close,
        });
    };

    rsx! {
        div {
            class: "validation-edit-form-overlay fullscreen-overlay",
            "data-testid": "validation-edit-form",
            div {
                class: "validation-edit-form modal-content w-90pct",
                onclick: move |e| { e.stop_propagation(); },

                view::Header { on_close: props.on_close }
                view::BasicFields {
                    name,
                    description,
                    expression,
                    error_message,
                    show_examples,
                }
                view::Settings {
                    mode,
                    color,
                    tags,
                }
                view::Actions {
                    on_close: props.on_close,
                    on_update: update_rule,
                }
            }
        }
    }
}
