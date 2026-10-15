//! Rendering helpers for the validation create form.

use dioxus::prelude::*;

const TAG_PRESET_COUNT: usize = 5;
const EXPRESSION_TEXTAREA_ROWS: i32 = 2;

#[component]
pub(super) fn Body(
    mut name: Signal<String>,
    mut description: Signal<String>,
    mut expression: Signal<String>,
    mut error_message: Signal<String>,
    mut mode: Signal<super::model::Mode>,
    mut color: Signal<String>,
    mut tags: Signal<String>,
    mut show_examples: Signal<bool>,
    on_submit: EventHandler<()>,
) -> Element {
    let syntax_examples =
        seaglass_viewmodel::display::ui_display_helpers::validation_syntax_examples();

    rsx! {
        FieldsGrid { name, expression, error_message, mode }

        ActionRow {
            color, tags, description, show_examples,
            on_submit: move |_| on_submit.call(()),
        }

        TagPills { tags }

        if show_examples() {
            div {
                class: "text-xs",
                style: "margin-top: var(--space-xs); padding: var(--space-xs); background: var(--color-bg-secondary);",
                for (desc, example) in syntax_examples {
                    div {
                        key: "{desc}",
                        span { class: "text-secondary", "{desc}: " }
                        code { class: "text-primary", "{example}" }
                    }
                }
            }
        }
    }
}

#[component]
fn FieldsGrid(
    mut name: Signal<String>,
    mut expression: Signal<String>,
    mut error_message: Signal<String>,
    mut mode: Signal<super::model::Mode>,
) -> Element {
    rsx! {
        div { class: "form-inline-grid", style: "margin-top: var(--space-sm);",
            label { "Name:" }
            input {
                r#type: "text", placeholder: "e.g. Age Range Check",
                value: name.read().to_string(),
                oninput: move |event| { name.set(event.value()); },
            }

            label { "Expr:" }
            textarea {
                placeholder: "e.g. age >= 0 AND age <= 120", rows: EXPRESSION_TEXTAREA_ROWS,
                value: expression.read().to_string(),
                oninput: move |event| { expression.set(event.value()); },
            }

            label { "Error:" }
            input {
                r#type: "text", placeholder: "e.g. Age must be between 0 and 120",
                value: error_message.read().to_string(),
                oninput: move |event| { error_message.set(event.value()); },
            }

            label { "Mode:" }
            select {
                class: "form-select",
                value: format!("{:?}", *mode.read()),
                onchange: move |event| {
                    mode.set(seaglass_validation_viewmodel::validation_form_logic::parse_validation_mode(&event.value()));
                },
                option { value: "Warn", "Warn" }
                option { value: "Strict", "Strict" }
                option { value: "Collect", "Collect" }
                option { value: "Skip", "Skip" }
            }
        }
    }
}

#[component]
fn ActionRow(
    mut color: Signal<String>,
    mut tags: Signal<String>,
    mut description: Signal<String>,
    mut show_examples: Signal<bool>,
    on_submit: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "flex items-center gap-sm", style: "margin-top: var(--space-xs);",
            input {
                class: "form-input", style: "flex: 1; min-width: 0;",
                r#type: "text", placeholder: "Color", title: "Highlight color (optional)",
                value: color.read().to_string(),
                oninput: move |event| { color.set(event.value()); },
            }
            input {
                class: "form-input", style: "flex: 2; min-width: 0;",
                r#type: "text", placeholder: "Tags (comma-separated)", title: "Tags (optional)",
                value: tags.read().to_string(),
                oninput: move |event| { tags.set(event.value()); },
            }
            button {
                class: "btn btn-primary btn-sm",
                onclick: move |_| on_submit.call(()),
                "Add"
            }
        }
        div { class: "flex items-center gap-sm", style: "margin-top: var(--space-xs);",
            input {
                class: "form-input", style: "flex: 1; min-width: 0;",
                r#type: "text", placeholder: "Description (optional)",
                value: description.read().to_string(),
                oninput: move |event| { description.set(event.value()); },
            }
            button {
                class: "btn btn-sm",
                onclick: move |_| show_examples.set(!show_examples()),
                if show_examples() { "Examples ▲" } else { "Examples ▼" }
            }
        }
    }
}

#[component]
fn TagPills(mut tags: Signal<String>) -> Element {
    rsx! {
        div {
            class: "flex items-center gap-xs flex-wrap",
            style: "margin-top: var(--space-xs); font-size: var(--font-size-xs);",
            span { class: "text-secondary", "Tags:" }
            for (tag, _color) in tag_presets() {
                span {
                    key: "{tag}",
                    class: "badge cursor-pointer",
                    style: "font-size: var(--font-size-xs); padding: 0 var(--space-xs);",
                    title: "Click to add",
                    onclick: {
                        let tag = tag.to_string();
                        move |_| {
                            let current = tags.read().to_string();
                            let new_tags = seaglass_validation_viewmodel::validation_form_logic::append_tag(&current, &tag);
                            if new_tags != current { tags.set(new_tags); }
                        }
                    },
                    "{tag}"
                }
            }
        }
    }
}

fn tag_presets() -> [(&'static str, &'static str); TAG_PRESET_COUNT] {
    [
        ("required", "var(--color-error)"),
        ("format", seaglass_constants::VALIDATION_INFO),
        ("range", "var(--color-warning)"),
        ("financial", "var(--color-success)"),
        ("data-quality", "var(--color-accent-primary)"),
    ]
}
