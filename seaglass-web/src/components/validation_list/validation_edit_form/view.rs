//! Rendering helpers for the validation edit form.

use dioxus::prelude::*;

#[component]
pub(super) fn Header(on_close: EventHandler<()>) -> Element {
    rsx! {
        div { class: "form-header form-header",
            h3 { class: "text-xl m-0", "Edit Validation Rule" }
            button {
                class: "btn btn-sm btn-ghost",
                onclick: move |_| { on_close.call(()); },
                "×"
            }
        }
    }
}

#[component]
pub(super) fn BasicFields(
    name: Signal<String>,
    description: Signal<String>,
    expression: Signal<String>,
    error_message: Signal<String>,
    show_examples: Signal<bool>,
) -> Element {
    let mut name = name;
    let mut description = description;
    let mut expression = expression;
    let mut error_message = error_message;
    let mut show_examples = show_examples;
    let syntax_examples =
        seaglass_viewmodel::display::ui_display_helpers::validation_syntax_examples();

    rsx! {
        div { class: "form-group form-group",
            label { class: "form-label", "Rule Name:" }
            input {
                class: "form-input form-control", r#type: "text",
                placeholder: "e.g., Age Range Check",
                value: name(),
                oninput: move |e| { name.set(e.value()); },
            }
        }

        div { class: "form-group form-group",
            label { class: "form-label", "Description (optional):" }
            input {
                class: "form-input form-control", r#type: "text",
                placeholder: "e.g., Ensures age is within valid range",
                value: description(),
                oninput: move |e| { description.set(e.value()); },
            }
        }

        div { class: "form-group form-group",
            label { class: "form-label", "Validation Expression:" }
            textarea {
                class: "form-textarea form-control font-mono",
                style: "{seaglass_viewmodel::display::style_builders::form_textarea_medium_style()}",
                placeholder: "e.g., age >= 0 AND age <= 120",
                value: expression(),
                oninput: move |e| { expression.set(e.value()); },
            }
            button {
                class: "btn btn-sm mt-sm text-sm",
                onclick: move |_| { show_examples.set(!show_examples()); },
                if show_examples() { "Hide Examples ▲" } else { "Show Examples ▼" }
            }
            if show_examples() {
                div { class: "syntax-examples panel-elevated mt-sm p-sm text-sm",
                    for (desc, example) in syntax_examples {
                        div { key: "{desc}", class: "mb-sm",
                            span { class: "text-secondary", "{desc}: " }
                            code { class: "code-block font-mono px-sm py-xs", "{example}" }
                        }
                    }
                }
            }
        }

        div { class: "form-group form-group",
            label { class: "form-label", "Error Message:" }
            input {
                class: "form-input form-control", r#type: "text",
                placeholder: "e.g., Age must be between 0 and 120",
                value: error_message(),
                oninput: move |e| { error_message.set(e.value()); },
            }
        }
    }
}

#[component]
pub(super) fn Settings(
    mode: Signal<super::model::Mode>,
    color: Signal<String>,
    tags: Signal<String>,
) -> Element {
    let mut mode = mode;
    let mut color = color;
    let mut tags = tags;

    rsx! {
        div { class: "form-group form-group",
            label { class: "form-label", "Validation Mode:" }
            select {
                class: "form-select form-control",
                value: format!("{:?}", mode()),
                onchange: move |e| {
                    mode.set(super::model::mode_from_text(e.value().as_str()));
                },
                option { value: "Warn", "Warn (Continue with warnings)" }
                option { value: "Strict", "Strict (Fail on errors)" }
                option { value: "Collect", "Collect (Gather all errors)" }
                option { value: "Skip", "Skip (Disable validation)" }
            }
        }

        div { class: "form-row form-row",
            div { class: "form-group flex-1",
                label { class: "form-label", "Highlight Color (optional):" }
                input {
                    class: "form-input form-control", r#type: "text",
                    placeholder: "e.g., #FF5733 or red",
                    value: color(),
                    oninput: move |e| { color.set(e.value()); },
                }
                if !color().is_empty() {
                    div {
                        class: "color-input-preview mt-sm",
                        style: "{seaglass_viewmodel::display::style_builders::color_preview_style(&color())}",
                    }
                }
            }
            div { class: "form-group flex-2",
                label { class: "form-label", "Tags (comma-separated, optional):" }
                input {
                    class: "form-input form-control", r#type: "text",
                    placeholder: "e.g., critical, data-quality, pii",
                    value: tags(),
                    oninput: move |e| { tags.set(e.value()); },
                }
            }
        }
    }
}

#[component]
pub(super) fn Actions(on_close: EventHandler<()>, on_update: EventHandler<MouseEvent>) -> Element {
    rsx! {
        div { class: "form-actions form-actions",
            button {
                class: "btn btn-secondary text-base",
                onclick: move |_| { on_close.call(()); },
                "Cancel"
            }
            button {
                class: "btn btn-primary text-base",
                onclick: on_update,
                "Update Validation"
            }
        }
    }
}
