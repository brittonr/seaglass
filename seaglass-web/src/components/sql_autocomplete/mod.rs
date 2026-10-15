//! SQL autocomplete component
//!
//! This module provides a SQL-aware autocomplete input component with
//! context-sensitive suggestions for columns, operators, and values.

mod handlers;
pub mod types;
mod ui;

use dioxus::prelude::*;

/// Hook for managing component state.
fn use_state_values(
    initial_value: String,
) -> (
    Signal<String>,
    Signal<usize>,
    Signal<Vec<crate::services::sql_service::Suggestion>>,
    Signal<usize>,
    Signal<bool>,
) {
    let current_value = use_signal(|| initial_value);
    let cursor_position = use_signal(|| 0);
    let suggestions = use_signal(Vec::<crate::services::sql_service::Suggestion>::new);
    let selected_index = use_signal(|| 0);
    let show_suggestions = use_signal(|| false);

    (
        current_value,
        cursor_position,
        suggestions,
        selected_index,
        show_suggestions,
    )
}

/// Update state when props change.
fn use_props_sync(
    mut current_value: Signal<String>,
    mut cursor_position: Signal<usize>,
    props_value: String,
) {
    use_effect(move || {
        let current = current_value();
        if *current != props_value {
            drop(current);
            current_value.set(props_value.clone());
            cursor_position.set(props_value.len());
        }
    });
}

/// Update suggestions based on current editor facts.
fn use_suggestion_updates(
    current_value: Signal<String>,
    cursor_position: Signal<usize>,
    mut suggestions: Signal<Vec<crate::services::sql_service::Suggestion>>,
    mut selected_index: Signal<usize>,
    available_columns: Vec<String>,
) {
    use_effect(move || {
        let value = current_value();
        let new_suggestions = match crate::services::sql_service::generate_editor_suggestions(
            crate::services::sql_service::SqlAutocompleteEditorFacts {
                value: &value,
                cursor_position: cursor_position(),
                available_columns: &available_columns,
            },
        ) {
            Ok(new_suggestions) => new_suggestions,
            Err(_error) => Vec::new(),
        };

        suggestions.set(new_suggestions);
        selected_index.set(0);
    });
}

/// SQL autocomplete input component with context-aware suggestions.
#[component]
pub fn SqlAutocomplete(props: types::PropsModel) -> Element {
    let (current_value, cursor_position, suggestions, mut selected_index, show_suggestions) =
        use_state_values(String::new());

    use_props_sync(current_value, cursor_position, props.value.clone());

    use_suggestion_updates(
        current_value,
        cursor_position,
        suggestions,
        selected_index,
        props.available_columns.clone(),
    );

    let keyboard_events = handlers::build_keyboard_events(handlers::KeyboardArgs {
        suggestions,
        selected_index,
        show_suggestions,
        current_value,
        cursor_position,
        on_change: props.on_change,
    });

    let input_events = handlers::build_input_events(handlers::InputArgs {
        current_value,
        cursor_position,
        show_suggestions,
        on_change: props.on_change,
    });

    rsx! {
        div {
            class: "sql-autocomplete-container",
            style: "position: relative; width: 100%;",

            ui::SqlInput {
                value: current_value(),
                placeholder: props.placeholder.clone(),
                is_disabled: props.is_disabled,
                class: props.class.clone(),
                on_input: input_events.on_input,
                on_key_down: keyboard_events,
                on_blur: input_events.on_blur,
                on_focus: input_events.on_focus,
            }

            if show_suggestions() && !suggestions().is_empty() {
                ui::SuggestionDropdown {
                    suggestions: suggestions(),
                    selected_index: selected_index(),
                    on_suggestion_click: EventHandler::new(move |suggestion: crate::services::sql_service::Suggestion| {
                        handlers::select_suggestion(
                            suggestion,
                            current_value,
                            cursor_position,
                            show_suggestions,
                            props.on_change
                        );
                    }),
                    on_suggestion_hover: EventHandler::new(move |index: usize| {
                        selected_index.set(index);
                    }),
                }
            }
        }
    }
}
