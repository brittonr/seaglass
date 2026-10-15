use dioxus::prelude::*;

#[derive(Props, Clone, PartialEq)]
pub struct Props {
    /// Current selected value.
    pub value: String,
    /// Event handler for when selection changes.
    pub on_change: EventHandler<String>,
    /// List of available columns to show in dropdown.
    pub available_columns: Vec<String>,
    /// Placeholder text when no value is selected.
    #[props(default = "Select column".to_string())]
    pub placeholder: String,
    /// Whether the component is disabled.
    #[props(default = false)]
    pub is_disabled: bool,
    /// Custom CSS class.
    #[props(default = "column-select".to_string())]
    pub class: String,
    /// Test ID for E2E test selectors.
    #[props(default)]
    pub testid: Option<&'static str>,
}

/// A reusable column selector component with dropdown and search functionality.
#[component]
pub fn View(props: Props) -> Element {
    let mut is_open = use_signal(|| false);
    let mut search_term = use_signal(String::new);
    let filtered_columns = use_memo(move || {
        seaglass_viewmodel::display::column_panel_logic::filter_columns_by_search(
            &props.available_columns,
            &search_term(),
        )
    });
    let on_input_focus = {
        let value = props.value.clone();
        move |_| {
            is_open.set(true);
            search_term.set(value.clone());
        }
    };
    let on_input_blur = move |_| {
        spawn(async move {
            crate::services::debounce_service::debounce_delay(
                crate::services::debounce_service::delays::BLUR_HIDE_DELAY,
            )
            .await;
            is_open.set(false);
        });
    };
    let on_input_change = move |event: Event<FormData>| {
        search_term.set(event.value());
        is_open.set(true);
    };
    let mut on_column_select = {
        let on_change = props.on_change;
        move |name: String| {
            on_change.call(name.clone());
            search_term.set(name);
            is_open.set(false);
        }
    };
    let on_key_down = make_key_handler(
        props.value.clone(),
        is_open,
        search_term,
        filtered_columns,
        on_column_select,
    );
    use_effect({
        let value = props.value.clone();
        move || {
            if !is_open() {
                search_term.set(value.clone());
            }
        }
    });

    rsx! {
        div {
            class: "column-select-container {props.class}",
            "data-testid": props.testid.unwrap_or_default(),
            style: "position: relative;",

            input {
                class: "form-input form-input-column",
                "data-testid": props.testid.map(|testid| format!("{testid}-input")).unwrap_or_default(),
                value: "{search_term}",
                placeholder: "{props.placeholder}",
                disabled: props.is_disabled,
                onfocus: on_input_focus,
                onblur: on_input_blur,
                oninput: on_input_change,
                onkeydown: on_key_down,
                autocomplete: "off",
            }

            if is_open() && !props.is_disabled {
                Dropdown {
                    filtered_columns: filtered_columns(),
                    on_select: move |name: String| on_column_select(name),
                }
            }
        }
    }
}

/// Keyboard handler for column select (Escape, Enter, ArrowDown).
fn make_key_handler(
    value: String,
    mut is_open: Signal<bool>,
    mut search_term: Signal<String>,
    filtered_columns: Memo<Vec<String>>,
    mut on_column_select: impl FnMut(String) + 'static,
) -> impl FnMut(KeyboardEvent) {
    move |event: KeyboardEvent| match event.key() {
        Key::Escape => {
            is_open.set(false);
            search_term.set(value.clone());
        }
        Key::Enter => {
            let filtered = filtered_columns();
            let search = search_term();
            if let Some(selection) = super::model::enter_selection(&filtered, &search) {
                on_column_select(selection);
            }
            event.prevent_default();
        }
        Key::ArrowDown => {
            is_open.set(true);
            event.prevent_default();
        }
        _ => {}
    }
}

/// Dropdown list of filtered column options.
#[component]
fn Dropdown(filtered_columns: Vec<String>, on_select: EventHandler<String>) -> Element {
    rsx! {
        div {
            class: "column-select-dropdown",
            style: "{seaglass_viewmodel::display::style_builders::column_select_dropdown_style(seaglass_constants::dimensions::DROPDOWN_DEFAULT_MAX_HEIGHT)}",

            if filtered_columns.is_empty() {
                div {
                    class: "column-select-no-results",
                    "No columns found"
                }
            } else {
                for name in filtered_columns.iter() {
                    div {
                        key: "{name}",
                        class: "column-select-option",
                        onmousedown: {
                            let name = name.clone();
                            move |_| on_select.call(name.clone())
                        },
                        "{name}"
                    }
                }
            }
        }
    }
}
