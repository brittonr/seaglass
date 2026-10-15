//! Multi-column selector input component.
//!
//! Tiger Style: Complex input isolated in its own module.

use dioxus::prelude::*;

const COLUMN_SEPARATOR: &str = ", ";

/// Multi-column selector with search and dropdown.
#[component]
pub fn MultiColumnSelectorInput(
    mut value_signal: Signal<String>,
    available_columns: Vec<String>,
    on_change: EventHandler<()>,
) -> Element {
    let show_dropdown = use_signal(|| false);
    let search_term = use_signal(String::new);
    let selected_columns = use_memo(move || parse_selected_columns(&value_signal.read()));
    let filtered_columns = use_memo(move || {
        let search = search_term().to_lowercase();
        available_columns
            .iter()
            .filter(|col| search.is_empty() || col.to_lowercase().contains(&search))
            .cloned()
            .collect::<Vec<String>>()
    });

    rsx! {
        div {
            class: "form-control relative",
            "data-testid": "multi-col-selector",
            SelectedTags { selected_columns: selected_columns(), value_signal, on_change }
            DropdownToggle { selected_columns: selected_columns(), show_dropdown }
            if show_dropdown() {
                ColumnDropdown {
                    show_dropdown,
                    search_term,
                    filtered_columns: filtered_columns(),
                    selected_columns: selected_columns(),
                    value_signal,
                    on_change,
                }
            }
        }
    }
}

/// Tags for currently selected columns with remove buttons.
#[component]
fn SelectedTags(
    selected_columns: Vec<String>,
    mut value_signal: Signal<String>,
    on_change: EventHandler<()>,
) -> Element {
    if selected_columns.is_empty() {
        return rsx! {};
    }
    rsx! {
        div {
            class: "flex flex-wrap gap-1 mb-2",
            for column in selected_columns.iter() {
                div {
                    key: "{column}",
                    class: "badge badge-primary gap-1",
                    "{column}"
                    seaglass_ui::primitives::TerminalButton {
                        variant: seaglass_ui::primitives::ButtonVariant::Ghost,
                        scale: seaglass_ui::primitives::ButtonSize::Small,
                        onclick: Some(EventHandler::new({
                            let col = column.clone();
                            move |_| {
                                let mut selected = parse_selected_columns(&value_signal.read());
                                if let Some(pos) = selected.iter().position(|candidate| candidate == &col) {
                                    selected.remove(pos);
                                }
                                value_signal.set(selected.join(COLUMN_SEPARATOR));
                                on_change.call(());
                            }
                        })),
                        "x"
                    }
                }
            }
        }
    }
}

/// Toggle button showing selection count and chevron.
#[component]
fn DropdownToggle(selected_columns: Vec<String>, mut show_dropdown: Signal<bool>) -> Element {
    rsx! {
        seaglass_ui::primitives::TerminalButton {
            variant: seaglass_ui::primitives::ButtonVariant::Secondary,
            scale: seaglass_ui::primitives::ButtonSize::Medium,
            is_full_width: true,
            onclick: Some(EventHandler::new(move |_| { show_dropdown.set(!show_dropdown()); })),
            if selected_columns.is_empty() { "Select columns..." }
            else { "{selected_columns.len()} columns selected" }
            svg {
                class: "w-4 h-4 ml-auto",
                fill: "none",
                stroke: "currentColor",
                view_box: "0 0 24 24",
                path {
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    stroke_width: "2",
                    d: if show_dropdown() { "M5 15l7-7 7 7" } else { "M19 9l-7 7-7-7" },
                }
            }
        }
    }
}

/// Dropdown with search, checkbox list, and done button.
#[component]
fn ColumnDropdown(
    mut show_dropdown: Signal<bool>,
    mut search_term: Signal<String>,
    filtered_columns: Vec<String>,
    selected_columns: Vec<String>,
    mut value_signal: Signal<String>,
    on_change: EventHandler<()>,
) -> Element {
    rsx! {
        div {
            class: "absolute z-50 mt-1 w-full bg-primary border border max-h-300 overflow-y-auto",
            onclick: move |evt| { evt.stop_propagation(); },
            div {
                class: "p-2 border-b border",
                div {
                    class: "flex items-center gap-2",
                    seaglass_ui::primitives::TerminalInput {
                        scale: Some(seaglass_ui::primitives::InputSize::Small),
                        class: Some("flex-1".to_string()),
                        placeholder: Some("Search columns...".to_string()),
                        value: Some(search_term()),
                        oninput: Some(EventHandler::new(move |evt: String| { search_term.set(evt); })),
                    }
                    seaglass_ui::primitives::TerminalButton {
                        variant: seaglass_ui::primitives::ButtonVariant::Ghost,
                        scale: seaglass_ui::primitives::ButtonSize::Small,
                        onclick: Some(EventHandler::new(move |_| { show_dropdown.set(false); })),
                        "x"
                    }
                }
            }
            div {
                class: "p-1",
                for column in filtered_columns.iter() {
                    label {
                        key: "{column}",
                        class: "flex items-center p-sm cursor-pointer",
                        input {
                            r#type: "checkbox",
                            class: "checkbox checkbox-sm mr-2",
                            checked: selected_columns.contains(column),
                            onchange: {
                                let col = column.clone();
                                move |_| {
                                    let mut selected = parse_selected_columns(&value_signal.read());
                                    if let Some(pos) = selected.iter().position(|candidate| candidate == &col) {
                                        selected.remove(pos);
                                    } else {
                                        selected.push(col.clone());
                                    }
                                    value_signal.set(selected.join(COLUMN_SEPARATOR));
                                    on_change.call(());
                                }
                            },
                        }
                        span {
                            class: if selected_columns.contains(column) { "font-medium" } else { "" },
                            "{column}"
                        }
                    }
                }
            }
            div {
                class: "p-2 border-t border",
                seaglass_ui::primitives::TerminalButton {
                    variant: seaglass_ui::primitives::ButtonVariant::Primary,
                    scale: seaglass_ui::primitives::ButtonSize::Small,
                    is_full_width: true,
                    onclick: Some(EventHandler::new(move |_| { show_dropdown.set(false); })),
                    "Done"
                }
            }
        }
    }
}

/// Parse selected columns from comma-separated string.
fn parse_selected_columns(value: &str) -> Vec<String> {
    if value.is_empty() {
        Vec::new()
    } else {
        value
            .split(',')
            .map(|segment| segment.trim().to_string())
            .filter(|segment| !segment.is_empty())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_COLUMN: &str = "name";
    const SECOND_COLUMN: &str = "email";

    #[test]
    fn parse_selected_columns_accepts_comma_separated_names() {
        assert_eq!(
            parse_selected_columns("name, email"),
            vec![FIRST_COLUMN.to_string(), SECOND_COLUMN.to_string()]
        );
    }

    #[test]
    fn parse_selected_columns_rejects_empty_segments() {
        assert!(parse_selected_columns(" , , ").is_empty());
    }
}
