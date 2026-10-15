#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        reason = "the compatibility adapter imports the concrete Rats select parts required by the composite API"
    )
)]
//! Legacy terminal select API backed by Meteorite widgets.

use dioxus::prelude::*;
use met_widgets::select::{
    Select as MeteoriteSelect, SelectGroup, SelectItemIndicator, SelectList, SelectOption,
    SelectTrigger, SelectValue,
};

const SELECT_TRIGGER_LABEL: &str = "Select Trigger";
const SELECT_OPTIONS_LABEL: &str = "Select Options";

#[derive(Props, Clone, PartialEq)]
pub struct TerminalSelectProps {
    pub value: String,
    pub options: Vec<String>,
    #[props(default = "Select...")]
    pub placeholder: &'static str,
    #[props(default = "")]
    pub class: &'static str,
    #[props(default = false)]
    pub is_disabled: bool,
    #[props(default = false)]
    pub is_searchable: bool,
    pub on_change: EventHandler<String>,
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn TerminalSelect(props: TerminalSelectProps) -> Element {
    let selected_snapshot = props.value.clone();
    let selected: ReadSignal<Option<String>> =
        use_memo(move || non_empty_value(&selected_snapshot)).into();
    let is_disabled_snapshot = props.is_disabled;
    let disabled = use_memo(move || is_disabled_snapshot);
    let placeholder_snapshot = props.placeholder.to_string();
    let placeholder = use_memo(move || placeholder_snapshot.clone());
    let class = terminal_select_classes(props.class, props.is_searchable);

    rsx! {
        MeteoriteSelect {
            value: Some(selected),
            default_value: non_empty_value(&props.value),
            on_value_change: move |value: Option<String>| {
                props.on_change.call(value.unwrap_or_default());
            },
            disabled,
            placeholder,
            class,
            SelectTrigger {
                class: "select__trigger",
                aria_label: SELECT_TRIGGER_LABEL,
                SelectValue { class: "select__value" }
                span { class: "select__icon", "▼" }
            }
            SelectList {
                class: "select__content",
                aria_label: SELECT_OPTIONS_LABEL,
                SelectGroup { class: "select__group",
                    for (index, option) in props.options.iter().enumerate() {
                        SelectOption::<String> {
                            index,
                            class: "select__option",
                            value: option.clone(),
                            text_value: option.clone(),
                            span { class: "select__option-text", {option.clone()} }
                            SelectItemIndicator { span { class: "select__indicator", "✓" } }
                        }
                    }
                }
            }
        }
    }
}

fn non_empty_value(value: &str) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn terminal_select_classes(extra_class: &str, is_searchable: bool) -> String {
    let searchable_class = if is_searchable {
        "select--searchable"
    } else {
        ""
    };
    ["select", searchable_class, extra_class]
        .into_iter()
        .filter(|class| !class.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_value_maps_to_no_selection() {
        assert_eq!(non_empty_value(""), None);
    }

    #[test]
    fn searchable_class_preserves_extra_class() {
        assert_eq!(
            terminal_select_classes("consumer", true),
            "select select--searchable consumer"
        );
    }
}
