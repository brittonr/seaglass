//! Mapping editor input component.
//!
//! Tiger Style: Complex input isolated in its own module.

use dioxus::prelude::*;

type ParameterDef = seaglass_viewmodel::display::transformation_registry_types::ParameterDef;
type MappingPairs = Vec<(String, String)>;

/// Pure: update signal and notify after mapping change.
fn sync_mappings(
    data: &[(String, String)],
    mut value_signal: Signal<String>,
    on_change: &EventHandler<()>,
) {
    let json = seaglass_viewmodel::display::format_helpers::serialize_column_mapping(data);
    value_signal.set(json);
    on_change.call(());
}

/// Editor for key-value mapping parameters (e.g., value replacements).
#[component]
pub fn MappingEditorInput(
    #[allow(unused_variables)] param_def: ParameterDef,
    mut value_signal: Signal<String>,
    on_change: EventHandler<()>,
) -> Element {
    let mut mappings = use_signal(|| parse_mappings(&value_signal.read()));

    rsx! {
        div {
            class: "mapping-editor-input transform-container",
            "data-testid": "mapping-editor",
            div {
                class: "mapping-header panel-header-bar",
                span { class: "text-sm font-medium", "Value Mappings" }
                seaglass_ui::primitives::TerminalButton {
                    variant: seaglass_ui::primitives::ButtonVariant::Ghost,
                    scale: seaglass_ui::primitives::ButtonSize::Small,
                    onclick: Some(EventHandler::new(move |_| {
                        let mut current = mappings();
                        current.push(("".to_string(), "".to_string()));
                        mappings.set(current);
                    })),
                    "+ Add"
                }
            }
            MappingList { mappings, value_signal, on_change }
            details {
                class: "mt-xs text-xs",
                summary { class: "cursor-pointer text-secondary", "View JSON" }
                pre { class: "bg-secondary p-xs text-xs mt-xs max-h-100 overflow-y-auto", "{value_signal}" }
            }
        }
    }
}

/// Scrollable list of mapping rows with empty state.
#[component]
fn MappingList(
    mut mappings: Signal<MappingPairs>,
    value_signal: Signal<String>,
    on_change: EventHandler<()>,
) -> Element {
    rsx! {
        div {
            class: "mapping-list form-group-col max-h-200 overflow-y-auto",
            if mappings().is_empty() {
                div {
                    class: "text-xs text-secondary text-center p-md",
                    "No mappings defined. Click 'Add' to create one."
                }
            }
            for (idx, (from, to)) in mappings().iter().enumerate() {
                MappingRow {
                    key: "map-{from}-{to}",
                    index: idx,
                    from: from.clone(),
                    to: to.clone(),
                    mappings,
                    value_signal,
                    on_change: on_change.clone(),
                }
            }
        }
    }
}

/// Single from-to mapping row with edit and delete controls.
#[component]
fn MappingRow(
    index: usize,
    from: String,
    to: String,
    mut mappings: Signal<MappingPairs>,
    value_signal: Signal<String>,
    on_change: EventHandler<()>,
) -> Element {
    rsx! {
        div {
            class: "mapping-row flex gap-xs items-center",
            seaglass_ui::primitives::TerminalInput {
                scale: Some(seaglass_ui::primitives::InputSize::Small),
                class: Some("flex-1".to_string()),
                placeholder: Some("From value".to_string()),
                value: Some(from),
                oninput: Some(EventHandler::new(move |value: String| {
                    let mut current = mappings();
                    if let Some(mapping) = current.get_mut(index) {
                        mapping.0 = value;
                    }
                    mappings.set(current.clone());
                    sync_mappings(&current, value_signal, &on_change);
                })),
            }
            span { class: "text-secondary", "->" }
            seaglass_ui::primitives::TerminalInput {
                scale: Some(seaglass_ui::primitives::InputSize::Small),
                class: Some("flex-1".to_string()),
                placeholder: Some("To value".to_string()),
                value: Some(to),
                oninput: Some(EventHandler::new(move |value: String| {
                    let mut current = mappings();
                    if let Some(mapping) = current.get_mut(index) {
                        mapping.1 = value;
                    }
                    mappings.set(current.clone());
                    sync_mappings(&current, value_signal, &on_change);
                })),
            }
            seaglass_ui::primitives::TerminalButton {
                variant: seaglass_ui::primitives::ButtonVariant::Error,
                scale: seaglass_ui::primitives::ButtonSize::Small,
                onclick: Some(EventHandler::new(move |_| {
                    let mut current = mappings();
                    if index < current.len() {
                        current.remove(index);
                    }
                    mappings.set(current.clone());
                    sync_mappings(&current, value_signal, &on_change);
                })),
                "x"
            }
        }
    }
}

/// Parse existing mappings from JSON string.
fn parse_mappings(value: &str) -> MappingPairs {
    seaglass_viewmodel::display::format_helpers::parse_column_mapping(value)
        .unwrap_or_else(|| vec![(String::new(), String::new())])
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE_COLUMN: &str = "old";
    const TARGET_COLUMN: &str = "new";

    #[test]
    fn parse_mappings_accepts_valid_json_pairs() {
        let pairs = vec![(SOURCE_COLUMN.to_string(), TARGET_COLUMN.to_string())];
        let json = seaglass_viewmodel::display::format_helpers::serialize_column_mapping(&pairs);

        assert_eq!(parse_mappings(&json), pairs);
    }

    #[test]
    fn parse_mappings_rejects_invalid_json_with_blank_row() {
        assert_eq!(
            parse_mappings("not json"),
            vec![(String::new(), String::new())]
        );
    }
}
