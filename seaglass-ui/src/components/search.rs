//! Compatibility searchable select backed by Meteorite widgets.

use dioxus::prelude::*;

const MAX_OPTION_COUNT: usize = 10_000;
const MAX_PLACEHOLDER_BYTES: usize = 100;

#[derive(Props, Clone, PartialEq)]
pub struct SearchableSelectProps {
    /// Current selected value
    pub value: String,
    /// Event handler for when selection changes
    pub on_change: EventHandler<String>,
    /// List of available options to show in dropdown
    pub options: Vec<String>,
    /// Placeholder text when no value is selected
    #[props(default = "Select option".to_string())]
    pub placeholder: String,
    /// Whether the component is disabled
    #[props(default = false)]
    pub is_disabled: bool,
    /// Custom CSS class
    #[props(default = "searchable-select".to_string())]
    pub class: String,
    /// Test ID for E2E test selectors
    #[props(default)]
    pub testid: Option<&'static str>,
}

/// A reusable searchable select component with dropdown and filtering functionality
#[component]
pub fn SearchableSelect(props: SearchableSelectProps) -> Element {
    debug_assert_ne!(props.options.len(), 0);
    debug_assert!(props.options.len() <= MAX_OPTION_COUNT);
    debug_assert!(props.placeholder.len() <= MAX_PLACEHOLDER_BYTES);

    rsx! {
        met_widgets::searchable_select::SearchableSelect {
            value: props.value,
            on_change: props.on_change,
            options: props.options,
            placeholder: props.placeholder,
            disabled: props.is_disabled,
            size: met_core::Size::Md,
            class: props.class,
            testid: props.testid,
            classes: searchable_select_legacy_classes(),
        }
    }
}

fn searchable_select_legacy_classes() -> met_widgets::searchable_select::SearchableSelectClasses {
    met_widgets::searchable_select::SearchableSelectClasses {
        root: "searchable-select".to_string(),
        input: "searchable-select__input".to_string(),
        dropdown: "searchable-select__dropdown".to_string(),
        empty: "searchable-select__no-results".to_string(),
        option: "searchable-select__option".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searchable_select_classes_preserve_legacy_hooks() {
        let classes = searchable_select_legacy_classes();

        assert_eq!(classes.root, "searchable-select");
        assert_eq!(classes.input, "searchable-select__input");
        assert_eq!(classes.dropdown, "searchable-select__dropdown");
        assert_eq!(classes.empty, "searchable-select__no-results");
        assert_eq!(classes.option, "searchable-select__option");
    }
}
