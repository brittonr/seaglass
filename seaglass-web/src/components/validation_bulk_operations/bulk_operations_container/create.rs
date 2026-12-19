//! Create-collection dialog shell.

use dioxus::prelude::*;
use seaglass_ui::components::buttons::{Button, ButtonVariant};

const DESCRIPTION_TEXTAREA_ROWS: i32 = 3;
const MODAL_STYLE: &str =
    "width: 500px; max-width: 90vw; border: 2px solid var(--color-border-primary);";

#[derive(Props, Clone, PartialEq)]
pub(super) struct Props {
    pub on_create: EventHandler<(String, String, Vec<String>)>,
    pub on_close: EventHandler<()>,
}

#[component]
pub(super) fn Dialog(props: Props) -> Element {
    let name = use_signal(String::new);
    let description = use_signal(String::new);
    let tags_input = use_signal(String::new);
    let mut error = use_signal(|| Option::<String>::None);

    let handle_create = move |_| {
        let Some(name_val) = super::model::collection_name(&name.read()) else {
            error.set(Some("Collection name is required".to_string()));
            return;
        };

        let tags =
            seaglass_validation_viewmodel::validation_form_logic::parse_tags(&tags_input.read());
        debug_assert_ne!(name_val.len(), 0);
        debug_assert_eq!(name_val.trim(), name_val);

        props
            .on_create
            .call((name_val, description.read().clone(), tags));
    };

    rsx! {
        div { class: "modal flex items-center justify-center",
            onclick: move |_| { props.on_close.call(()); },

            div { class: "modal-content",
                style: MODAL_STYLE,
                onclick: move |e| { e.stop_propagation(); },

                h3 { class: "text-xl mb-lg", "Create New Collection" }

                Fields { name, description, tags_input, error }

                div { class: "flex justify-end gap-sm mt-lg",
                    Button {
                        variant: ButtonVariant::Secondary,
                        onclick: move |_| { props.on_close.call(()); },
                        "Cancel"
                    }
                    Button {
                        variant: ButtonVariant::Primary,
                        is_disabled: name.read().trim().is_empty(),
                        onclick: handle_create,
                        "Create Collection"
                    }
                }
            }
        }
    }
}

#[component]
fn Fields(
    name: Signal<String>,
    description: Signal<String>,
    tags_input: Signal<String>,
    error: Signal<Option<String>>,
) -> Element {
    let mut name = name;
    let mut description = description;
    let mut tags_input = tags_input;
    let mut error = error;

    rsx! {
        div { class: "form-group mb-md",
            label { class: "form-label",
                "Collection Name "
                span { class: "required-marker", "*" }
            }
            input {
                class: "form-input",
                r#type: "text",
                placeholder: "Enter collection name...",
                value: "{name}",
                oninput: move |e| { name.set(e.value()); error.set(None); },
            }
        }
        div { class: "form-group mb-md",
            label { class: "form-label", "Description" }
            textarea {
                class: "form-textarea",
                placeholder: "Add a description for this collection...",
                rows: DESCRIPTION_TEXTAREA_ROWS,
                value: "{description}",
                oninput: move |e| { description.set(e.value()); },
            }
        }
        div { class: "form-group mb-md",
            label { class: "form-label", "Tags" }
            input {
                class: "form-input",
                r#type: "text",
                placeholder: "Add tags separated by commas...",
                value: "{tags_input}",
                oninput: move |e| { tags_input.set(e.value()); },
            }
            p { class: "form-help-text text-xs text-secondary mt-xs",
                "Example: validation, data-quality, production"
            }
        }
        if let Some(err) = error.read().as_ref() {
            div { class: "text--error mb-sm text-sm", "{err}" }
        }
    }
}
