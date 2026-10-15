//! Event handlers for SQL autocomplete.
//!
//! This module contains keyboard and input event handlers.

use dioxus::prelude::*;

/// Input event callbacks container.
pub struct InputEvents {
    pub on_input: EventHandler<Event<FormData>>,
    pub on_blur: EventHandler<Event<FocusData>>,
    pub on_focus: EventHandler<Event<FocusData>>,
}

pub(crate) struct KeyboardArgs {
    pub suggestions: Signal<Vec<crate::services::sql_service::Suggestion>>,
    pub selected_index: Signal<usize>,
    pub show_suggestions: Signal<bool>,
    pub current_value: Signal<String>,
    pub cursor_position: Signal<usize>,
    pub on_change: EventHandler<String>,
}

pub(crate) struct InputArgs {
    pub current_value: Signal<String>,
    pub cursor_position: Signal<usize>,
    pub show_suggestions: Signal<bool>,
    pub on_change: EventHandler<String>,
}

struct SuggestionAcceptArgs {
    suggestions: Signal<Vec<crate::services::sql_service::Suggestion>>,
    selected_index: Signal<usize>,
    show_suggestions: Signal<bool>,
    current_value: Signal<String>,
    cursor_position: Signal<usize>,
    on_change: EventHandler<String>,
}

/// Create keyboard event callbacks.
pub(crate) fn build_keyboard_events(mut args: KeyboardArgs) -> EventHandler<KeyboardEvent> {
    EventHandler::new(move |evt: KeyboardEvent| match evt.key() {
        Key::ArrowDown => {
            handle_arrow_down(
                args.suggestions,
                args.selected_index,
                args.show_suggestions,
                evt,
            );
        }
        Key::ArrowUp => {
            handle_arrow_up(
                args.suggestions,
                args.selected_index,
                args.show_suggestions,
                evt,
            );
        }
        Key::Enter | Key::Tab => {
            handle_suggestion_accept(
                SuggestionAcceptArgs {
                    suggestions: args.suggestions,
                    selected_index: args.selected_index,
                    show_suggestions: args.show_suggestions,
                    current_value: args.current_value,
                    cursor_position: args.cursor_position,
                    on_change: args.on_change,
                },
                evt,
            );
        }
        Key::Escape => args.show_suggestions.set(false),
        _ => {}
    })
}

/// Create input event callbacks.
pub(crate) fn build_input_events(mut args: InputArgs) -> InputEvents {
    InputEvents {
        on_input: EventHandler::new(move |evt: Event<FormData>| {
            let new_value = evt.value();
            args.cursor_position.set(new_value.len());
            args.current_value.set(new_value.clone());
            args.on_change.call(new_value);
            args.show_suggestions.set(true);
        }),
        on_blur: EventHandler::new(move |_| {
            spawn(async move {
                crate::services::debounce_service::debounce_delay(
                    crate::services::debounce_service::delays::AUTOCOMPLETE_HIDE_DELAY,
                )
                .await;
                args.show_suggestions.set(false);
            });
        }),
        on_focus: EventHandler::new(move |_| {
            args.show_suggestions.set(true);
        }),
    }
}

/// Handle arrow down navigation.
fn handle_arrow_down(
    suggestions: Signal<Vec<crate::services::sql_service::Suggestion>>,
    mut selected_index: Signal<usize>,
    show_suggestions: Signal<bool>,
    evt: KeyboardEvent,
) {
    let suggestion_count = suggestions().len();
    debug_assert!(suggestion_count <= suggestions().capacity());
    debug_assert_eq!(suggestions().len(), suggestion_count);
    if show_suggestions() && suggestion_count > 0 {
        selected_index.set(selected_index().saturating_add(1) % suggestion_count);
        evt.prevent_default();
    }
}

/// Handle arrow up navigation.
fn handle_arrow_up(
    suggestions: Signal<Vec<crate::services::sql_service::Suggestion>>,
    mut selected_index: Signal<usize>,
    show_suggestions: Signal<bool>,
    evt: KeyboardEvent,
) {
    let suggestion_count = suggestions().len();
    debug_assert!(suggestion_count <= suggestions().capacity());
    debug_assert_eq!(suggestions().len(), suggestion_count);
    if show_suggestions() && suggestion_count > 0 {
        selected_index.set(if selected_index() == 0 {
            suggestion_count.saturating_sub(1)
        } else {
            selected_index().saturating_sub(1)
        });
        evt.prevent_default();
    }
}

/// Handle suggestion acceptance (Enter/Tab).
fn handle_suggestion_accept(args: SuggestionAcceptArgs, evt: KeyboardEvent) {
    let SuggestionAcceptArgs {
        suggestions,
        selected_index,
        mut show_suggestions,
        mut current_value,
        cursor_position,
        on_change,
    } = args;

    debug_assert!(current_value().len() <= current_value().capacity());
    debug_assert!(suggestions().len() <= suggestions().capacity());

    if !show_suggestions() || suggestions().is_empty() {
        return;
    }

    evt.prevent_default();

    let suggestions_snapshot = suggestions();
    let Some(suggestion) = suggestions_snapshot.get(selected_index()) else {
        return;
    };
    let value = current_value();
    let new_value = match crate::services::sql_service::apply_editor_suggestion(
        crate::services::sql_service::SqlAutocompleteSelectionFacts {
            value: &value,
            cursor_position: cursor_position(),
            suggestion_text: &suggestion.text,
        },
    ) {
        Ok(new_value) => new_value,
        Err(_error) => {
            show_suggestions.set(false);
            return;
        }
    };

    on_change.call(new_value.clone());
    current_value.set(new_value);
    show_suggestions.set(false);
}

/// Handle suggestion selection from click.
pub(crate) fn select_suggestion(
    suggestion: crate::services::sql_service::Suggestion,
    mut current_value: Signal<String>,
    cursor_position: Signal<usize>,
    mut show_suggestions: Signal<bool>,
    on_change: EventHandler<String>,
) {
    let value = current_value();
    let new_value = match crate::services::sql_service::apply_editor_suggestion(
        crate::services::sql_service::SqlAutocompleteSelectionFacts {
            value: &value,
            cursor_position: cursor_position(),
            suggestion_text: &suggestion.text,
        },
    ) {
        Ok(new_value) => new_value,
        Err(_error) => {
            show_suggestions.set(false);
            return;
        }
    };

    on_change.call(new_value.clone());
    current_value.set(new_value);
    show_suggestions.set(false);
}
