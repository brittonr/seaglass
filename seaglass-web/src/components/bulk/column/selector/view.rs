use dioxus::prelude::*;

#[derive(Props, Clone, PartialEq)]
pub struct Props {
    /// List of available columns.
    pub available_columns: Vec<String>,
    /// Currently selected columns.
    pub selected_columns: std::collections::HashSet<String>,
    /// Event handler for when selection changes.
    pub on_selection_change: EventHandler<std::collections::HashSet<String>>,
    /// Title for the selector.
    #[props(default = "Select Columns".to_string())]
    pub title: String,
    /// Whether select-all actions are allowed.
    #[props(default = true)]
    pub can_select_all: bool,
    /// Whether the component is disabled.
    #[props(default = false)]
    pub is_disabled: bool,
    /// Custom CSS class.
    #[props(default = "bulk-column-selector".to_string())]
    pub class: String,
    /// Protected columns that cannot be removed.
    #[props(default = std::collections::HashSet::new())]
    pub protected_columns: std::collections::HashSet<String>,
    /// Dependencies for each column.
    #[props(default = std::collections::HashMap::new())]
    pub column_dependencies: std::collections::HashMap<String, Vec<String>>,
}

struct ListArgs {
    filtered_columns: Vec<String>,
    selected: Signal<std::collections::HashSet<String>>,
    is_disabled: bool,
    protected_columns: std::collections::HashSet<String>,
    column_dependencies: std::collections::HashMap<String, Vec<String>>,
    on_change: EventHandler<std::collections::HashSet<String>>,
}

/// Search input for filtering columns.
fn search_input(mut search_term: Signal<String>, is_disabled: bool) -> Element {
    rsx! {
        div {
            class: "bulk-selector-search",
            input {
                type: "text",
                placeholder: "Search columns...",
                value: "{search_term}",
                oninput: move |event| { search_term.set(event.value()); },
                disabled: is_disabled,
                class: "w-full p-md border",
            }
        }
    }
}

/// Bulk action buttons for selecting all/none/invert.
fn actions(
    mut selected: Signal<std::collections::HashSet<String>>,
    filtered_columns: Vec<String>,
    search_term: Signal<String>,
    on_change: EventHandler<std::collections::HashSet<String>>,
) -> Element {
    debug_assert!(filtered_columns.iter().all(|name| !name.is_empty()));
    debug_assert_eq!(
        filtered_columns.len(),
        filtered_columns
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
    );

    let select_all = {
        let on_change = on_change.clone();
        let columns = filtered_columns.clone();
        move |_| {
            let next = super::model::all_selected(&columns);
            selected.set(next.clone());
            on_change.call(next);
        }
    };

    let select_none = {
        let on_change = on_change.clone();
        move |_| {
            let next = super::model::none_selected();
            selected.set(next.clone());
            on_change.call(next);
        }
    };

    let invert_selection = {
        let on_change = on_change.clone();
        let columns = filtered_columns.clone();
        move |_| {
            let next = super::model::inverted(&selected(), &columns);
            selected.set(next.clone());
            on_change.call(next);
        }
    };

    let filtered_count = filtered_columns.len();

    rsx! {
        div {
            class: "bulk-selector-actions flex gap-md",

            button {
                onclick: select_all,
                class: "btn btn-secondary btn-compact",
                "Select All"
                if !search_term().is_empty() {
                    " ({filtered_count})"
                }
            }

            button {
                onclick: select_none,
                class: "btn btn-secondary btn-compact",
                "Select None"
            }

            button {
                onclick: invert_selection,
                class: "btn btn-secondary btn-compact",
                "Invert"
            }
        }
    }
}

/// Column list with checkboxes.
fn list(args: ListArgs) -> Element {
    let ListArgs {
        filtered_columns,
        selected,
        is_disabled,
        protected_columns,
        column_dependencies,
        on_change,
    } = args;
    debug_assert!(filtered_columns.iter().all(|name| !name.is_empty()));
    debug_assert!(protected_columns.iter().all(|name| !name.is_empty()));
    debug_assert!(column_dependencies.keys().all(|name| !name.is_empty()));

    rsx! {
        div {
            class: "bulk-selector-columns max-h-300 overflow-y-auto border p-md",

            if filtered_columns.is_empty() {
                div {
                    class: "text-center p-xl text-secondary",
                    "No columns match your search"
                }
            } else {
                for name in filtered_columns.iter() {
                    div {
                        key: "{name}",
                        class: "column-checkbox-item flex items-center p-sm mb-sm",

                        div {
                            class: "flex items-center w-full",

                            seaglass_ui::primitives::TerminalCheckbox {
                                checked: use_signal(move || selected().contains(name)),
                                label: name.clone(),
                                is_disabled: Some(is_disabled),
                                on_change: {
                                    let name = name.clone();
                                    let mut selected = selected;
                                    let on_change = on_change.clone();
                                    move |checked| {
                                        let mut current = selected.write();
                                        if checked {
                                            current.insert(name.clone());
                                        } else {
                                            current.remove(&name);
                                        }
                                        on_change.call(current.clone());
                                    }
                                },
                            }

                            if protected_columns.contains(name) {
                                crate::components::validation_display::ColumnValidationIndicator {
                                    column_name: name.clone(),
                                    is_protected: true,
                                    dependencies: column_dependencies.get(name)
                                        .cloned()
                                        .unwrap_or_default(),
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Preview of selected columns.
fn preview(selected: Signal<std::collections::HashSet<String>>) -> Element {
    let current = selected();
    let selected_count = current.len();
    debug_assert!(selected_count <= current.capacity());
    debug_assert!(current.iter().all(|name| !name.is_empty()));

    rsx! {
        if selected_count > 0 {
            div {
                class: "bulk-selector-preview p-md text-sm",
                style: "margin-top: var(--space-md); background: var(--color-background-secondary); font-size: var(--font-size-sm);",

                strong { "Selected: " }
                span {
                    class: "text-secondary",
                    {
                        let selected_list: Vec<String> = current.iter().cloned().collect();
                        super::model::preview_text(&selected_list)
                    }
                }
            }
        }
    }
}

/// A component for selecting multiple columns with bulk operations.
#[component]
pub fn View(props: Props) -> Element {
    let available_columns = props.available_columns.clone();
    let initial_selected = props.selected_columns.clone();
    let on_selection_change = props.on_selection_change;
    let title = props.title.clone();
    let can_select_all = props.can_select_all;
    let is_disabled = props.is_disabled;
    let class = props.class.clone();
    let protected_columns = props.protected_columns.clone();
    let column_dependencies = props.column_dependencies.clone();

    let mut selected = use_signal(|| initial_selected.clone());
    let search_term = use_signal(String::new);

    use_effect(move || {
        selected.set(initial_selected.clone());
    });

    let filtered_columns =
        use_memo(move || super::model::filter_available(&available_columns, &search_term()));

    let selected_count = selected().len();
    let total_count = props.available_columns.len();

    rsx! {
        div {
            class: "{class} flex flex-col gap-sm",
            "data-testid": "bulk-column-selector",
            div { class: "bulk-selector-header flex justify-between items-center",
                h3 { class: "m-0 text-base font-semibold", "{title}" }
                span { class: "text-sm text-secondary", "{selected_count} of {total_count} selected" }
            }
            {search_input(search_term, is_disabled)}

            if can_select_all && !is_disabled {
                {actions(selected, filtered_columns(), search_term, on_selection_change)}
            }

            {list(ListArgs {
                filtered_columns: filtered_columns(),
                selected,
                is_disabled,
                protected_columns,
                column_dependencies,
                on_change: on_selection_change,
            })}

            {preview(selected)}
        }
    }
}
