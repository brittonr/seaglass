//! UI components for SQL autocomplete
//!
//! This module contains the visual components for the autocomplete dropdown.

use dioxus::prelude::*;

/// SQL Input component
#[component]
pub fn SqlInput(
    value: String,
    placeholder: String,
    is_disabled: bool,
    class: String,
    on_input: EventHandler<Event<FormData>>,
    on_key_down: EventHandler<KeyboardEvent>,
    on_blur: EventHandler<Event<FocusData>>,
    on_focus: EventHandler<Event<FocusData>>,
) -> Element {
    rsx! {
        input {
            r#type: "text",
            class: format!("form-input {}", class),
            value: value,
            placeholder: placeholder,
            disabled: is_disabled,
            oninput: on_input,
            onkeydown: on_key_down,
            onblur: on_blur,
            onfocus: on_focus,
            style: "{seaglass_viewmodel::display::style_builders::sql_input_style(seaglass_constants::space::MD, seaglass_constants::radius::MD)}",
        }
    }
}

/// Suggestion dropdown component
#[component]
pub fn SuggestionDropdown(
    suggestions: Vec<crate::services::sql_service::Suggestion>,
    selected_index: usize,
    on_suggestion_click: EventHandler<crate::services::sql_service::Suggestion>,
    on_suggestion_hover: EventHandler<usize>,
) -> Element {
    rsx! {
        div {
            class: "sql-autocomplete-dropdown",
            "data-testid": "sql-autocomplete",
            style: "{seaglass_viewmodel::display::style_builders::sql_autocomplete_dropdown_style(seaglass_constants::dimensions::DROPDOWN_DEFAULT_MAX_HEIGHT, seaglass_constants::radius::MD, seaglass_constants::z_index::MODAL, seaglass_constants::space::XS)}",

            for (index, suggestion) in suggestions.iter().enumerate() {
                SuggestionItem {
                    key: "{suggestion.text}_{suggestion.suggestion_type:?}",
                    suggestion: suggestion.clone(),
                    is_selected: index == selected_index,
                    on_click: EventHandler::new({
                        let suggestion = suggestion.clone();
                        let on_suggestion_click = on_suggestion_click;
                        move |_| on_suggestion_click.call(suggestion.clone())
                    }),
                    on_hover: EventHandler::new({
                        let on_suggestion_hover = on_suggestion_hover;
                        move |_| on_suggestion_hover.call(index)
                    }),
                }
            }
        }
    }
}

/// Individual suggestion item component
#[component]
fn SuggestionItem(
    suggestion: crate::services::sql_service::Suggestion,
    is_selected: bool,
    on_click: EventHandler<Event<MouseData>>,
    on_hover: EventHandler<Event<MouseData>>,
) -> Element {
    let class_name = if is_selected {
        "sql-suggestion selected"
    } else {
        "sql-suggestion"
    };

    rsx! {
        div {
            class: class_name,
            style: "{seaglass_viewmodel::display::style_builders::sql_suggestion_item_style(seaglass_constants::space::MD, seaglass_constants::space::LG)}",
            onmousedown: on_click,
            onmouseenter: on_hover,

            SuggestionText { display: suggestion.display.clone() }
            SuggestionTypeDisplay {
                suggestion_type: suggestion.suggestion_type.clone(),
                description: suggestion.description.clone()
            }
        }
    }
}

/// Suggestion text component
#[component]
fn SuggestionText(display: String) -> Element {
    rsx! {
        span {
            class: "sql-suggestion-text",
            style: "font-family: var(--font-mono); font-weight: 500;",
            "{display}"
        }
    }
}

/// Suggestion type display component
#[component]
fn SuggestionTypeDisplay(
    suggestion_type: crate::services::sql_service::SuggestionType,
    description: String,
) -> Element {
    rsx! {
        span {
            class: match suggestion_type {
                crate::services::sql_service::SuggestionType::Column => "sql-suggestion-type suggestion-type-column",
                crate::services::sql_service::SuggestionType::ComparisonOperator => "sql-suggestion-type suggestion-type-operator",
                crate::services::sql_service::SuggestionType::LogicalOperator => "sql-suggestion-type suggestion-type-operator",
                crate::services::sql_service::SuggestionType::Keyword => "sql-suggestion-type suggestion-type-keyword",
                crate::services::sql_service::SuggestionType::Function => "sql-suggestion-type suggestion-type-function",
                crate::services::sql_service::SuggestionType::Value => "sql-suggestion-type suggestion-type-value",
            },
            style: "{seaglass_viewmodel::display::style_builders::sql_suggestion_type_style(seaglass_constants::font_size::SM_MD, seaglass_constants::space::LG)}",
            "{description}"
        }
    }
}
