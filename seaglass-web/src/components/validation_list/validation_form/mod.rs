//! Validation form component for adding new validation rules.
//! Uses collapsible inline-grid layout for density.

use dioxus::prelude::*;
use dioxus_radio::prelude::Radio;

mod model;
mod submit;
mod view;

// Re-export pure functions from viewmodel for backward compatibility.
#[allow(unused_imports)]
pub use seaglass_validation_viewmodel::validation_form_logic::{
    append_tag, build_validation, validate_form_inputs, ValidationDraft,
};

#[derive(Props, Clone, PartialEq)]
pub struct Props {
    pub node_id: String,
    pub pipeline_radio: Radio<model::PipelineData, model::Channel>,
    pub command_history_radio: Radio<model::History, model::Channel>,
}

#[component]
pub fn ValidationForm(props: Props) -> Element {
    debug_assert_ne!(props.node_id.len(), 0);
    debug_assert!(props.node_id.len() <= props.node_id.capacity());

    let mut expanded = use_signal(|| false);
    let name = use_signal(String::new);
    let description = use_signal(String::new);
    let expression = use_signal(String::new);
    let error_message = use_signal(String::new);
    let mode = use_signal(|| model::Mode::Warn);
    let color = use_signal(String::new);
    let tags = use_signal(String::new);
    let show_examples = use_signal(|| false);

    let signals = model::ValueSignals {
        name,
        description,
        expression,
        error_message,
        mode,
        color,
        tags,
    };
    let mut submit = submit::handler(submit::Args {
        node_id: props.node_id.clone(),
        pipeline_radio: props.pipeline_radio,
        history_radio: props.command_history_radio,
        signals,
    });

    rsx! {
        div {
            class: "validation-form",
            "data-testid": "validation-form",
            style: "border: 1px solid var(--color-border); padding: var(--space-sm); margin-top: var(--space-sm);",

            div {
                class: "flex items-center justify-between",
                style: "cursor: pointer;",
                onclick: move |_| expanded.set(!expanded()),
                span {
                    class: "text-xs font-bold uppercase",
                    if expanded() { "▼ Add Rule" } else { "▶ Add Rule" }
                }
            }

            if expanded() {
                view::Body {
                    name,
                    description,
                    expression,
                    error_message,
                    mode,
                    color,
                    tags,
                    show_examples,
                    on_submit: move |_| submit(()),
                }
            }
        }
    }
}
