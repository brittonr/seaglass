//! UI component for managing validation tag colors

use dioxus::prelude::*;
use seaglass_constants::colors::DEFAULT_TAG_COLOR;
use seaglass_ui_model::ValidationTagColorPolicy;
use seaglass_viewmodel::display::tag_color_logic;

/// Component for managing tag colors
#[component]
pub fn TagColorManager() -> Element {
    let mut tag_colors = use_signal(|| ValidationTagColorPolicy::with_defaults().colors);

    let new_tag_name = use_signal(String::new);
    let new_tag_color = use_signal(|| String::from(DEFAULT_TAG_COLOR));
    let mut editing_tag = use_signal(|| None::<String>);

    rsx! {
        div {
            class: "tag-color-manager",
            "data-testid": "tag-color-manager",

            h3 { "Validation Tag Colors" }

            div {
                class: "tag-color-info",
                p {
                    "Define colors for validation tags. When a validation has a tag, "
                    "it will automatically use the tag's color unless an explicit color is set."
                }
            }

            AddTagForm {
                tag_colors,
                new_tag_name,
                new_tag_color,
            }

            // List existing tag colors
            div {
                class: "tag-color-list",
                {
                    // Clone the HashMap to avoid borrowing issues
                    let colors_map = tag_colors().clone();
                    colors_map.into_iter().map(|(tag, color)| {
                        let tag_for_edit = tag.clone();
                        let tag_for_update = tag.clone();
                        let tag_for_delete = tag.clone();
                        let tag_for_key = tag.clone();
                        let tag_for_display = tag.clone();

                        rsx! {
                            TagColorRow {
                                key: "{tag_for_key}",
                                tag: tag_for_display,
                                color: color,
                                is_editing: editing_tag() == Some(tag.clone()),
                                on_edit: move |_| editing_tag.set(Some(tag_for_edit.clone())),
                                on_update: move |new_color: String| {
                                    tag_colors.write().insert(tag_for_update.clone(), new_color);
                                    editing_tag.set(None);
                                },
                                on_delete: move |_| {
                                    tag_colors.write().remove(&tag_for_delete);
                                }
                            }
                        }
                    })
                }
            }
        }
    }
}

/// Form for adding a new tag color.
#[component]
fn AddTagForm(
    mut tag_colors: Signal<std::collections::HashMap<String, String>>,
    mut new_tag_name: Signal<String>,
    mut new_tag_color: Signal<String>,
) -> Element {
    rsx! {
        div {
            class: "add-tag-form",
            input {
                class: "form-input",
                r#type: "text",
                placeholder: "Tag name",
                value: "{new_tag_name}",
                oninput: move |e| { new_tag_name.set(e.value()); }
            }
            input {
                r#type: "color",
                value: "{new_tag_color}",
                oninput: move |e| { new_tag_color.set(e.value()); }
            }
            button {
                class: "btn btn-sm btn-primary",
                onclick: move |_| {
                    let tag = new_tag_name();
                    let color = new_tag_color();
                    if let Ok(updated) = tag_color_logic::add_tag_color(
                        &tag_colors(),
                        tag_color_logic::TagColorUpdate { tag: &tag, color: &color },
                    ) {
                        tag_colors.set(updated);
                        new_tag_name.set(String::new());
                        new_tag_color.set(DEFAULT_TAG_COLOR.to_string());
                    }
                },
                "Add Tag Color"
            }
        }
    }
}

/// Individual tag color row
#[component]
fn TagColorRow(
    tag: String,
    color: String,
    is_editing: bool,
    on_edit: EventHandler<()>,
    on_update: EventHandler<String>,
    on_delete: EventHandler<()>,
) -> Element {
    let mut temp_color = use_signal(|| color.clone());

    rsx! {
        div {
            class: "tag-color-row",

            span {
                class: "tag-name",
                "{tag}"
            }

            if is_editing {
                input {
                    r#type: "color",
                    value: "{temp_color}",
                    oninput: move |e| { temp_color.set(e.value()); },
                    onblur: move |_| {
                        on_update.call(temp_color());
                    }
                }
            } else {
                div {
                    class: "color-display",
                    style: "background-color: {color}; width: 30px; height: 20px; border: var(--border-width) solid var(--color-border-secondary); display: inline-block;",
                    onclick: move |_| { on_edit.call(()); },
                    title: "Click to edit"
                }
            }

            button {
                class: "btn btn-sm btn-danger",
                onclick: move |_| { on_delete.call(()); },
                "×"
            }
        }
    }
}
