use dioxus::prelude::*;

/// Reusable form field component
#[component]
pub fn FormField(label: String, is_required: bool, children: Element) -> Element {
    rsx! {
        div {
            class: "form-field",
            label {
                class: "form-label",
                "{label}",
                if is_required {
                    span { class: "required-marker", " *" }
                }
            }
            {children}
        }
    }
}

/// Reusable form input component
#[component]
pub fn FormInput(
    value: String,
    placeholder: String,
    on_change: EventHandler<String>,
    is_disabled: bool,
) -> Element {
    rsx! {
        input {
            class: "form-input",
            r#type: "text",
            value: "{value}",
            placeholder: "{placeholder}",
            disabled: is_disabled,
            oninput: move |e| on_change.call(e.value())
        }
    }
}

/// Reusable form select component
#[component]
pub fn FormSelect(
    value: String,
    options: Vec<(String, String)>, // (value, label) pairs
    on_change: EventHandler<String>,
    is_disabled: bool,
) -> Element {
    rsx! {
        select {
            class: "form-select",
            value: "{value}",
            disabled: is_disabled,
            onchange: move |e| { on_change.call(e.value()); },
            for (opt_value, opt_label) in options {
                option {
                    key: "{opt_value}",
                    value: "{opt_value}",
                    selected: opt_value == value,
                    "{opt_label}"
                }
            }
        }
    }
}

/// Reusable form textarea component
#[component]
pub fn FormTextarea(
    value: String,
    placeholder: String,
    rows: u32,
    on_change: EventHandler<String>,
) -> Element {
    rsx! {
        textarea {
            class: "form-textarea",
            rows: rows,
            value: "{value}",
            placeholder: "{placeholder}",
            oninput: move |e| on_change.call(e.value())
        }
    }
}

/// Tag input component
#[component]
pub fn TagInput(
    tags: Vec<String>,
    placeholder: String,
    on_add: EventHandler<String>,
    on_remove: EventHandler<usize>,
) -> Element {
    let mut input_value = use_signal(String::new);

    rsx! {
        div {
            class: "form-group flex flex-wrap gap-sm p-sm border bg-secondary",

            // Display existing tags
            for (tag_index, tag) in tags.iter().enumerate() {
                div {
                    key: "tag-{tag}",
                    class: "badge badge-primary inline-flex items-center gap-xs",
                    "{tag}"
                    button {
                        class: "badge-remove-btn",
                        onclick: move |_| { on_remove.call(tag_index); },
                        "×"
                    }
                }
            }

            // Input for new tags
            input {
                class: "form-input-borderless flex-1",
                r#type: "text",
                value: "{input_value}",
                placeholder: "{placeholder}",
                oninput: move |e| { input_value.set(e.value()); },
                onkeydown: move |e| {
                    if e.key() == Key::Enter && !input_value().trim().is_empty() {
                        on_add.call(input_value().trim().to_string());
                        input_value.set(String::new());
                    }
                }
            }
        }
    }
}
