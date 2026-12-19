//! Compatibility select API backed by Meteorite widgets.

use dioxus::prelude::*;

/// Props for the Select component
#[derive(Props, Clone, PartialEq)]
pub struct SelectProps {
    /// Selected value
    pub value: String,

    /// Options to display
    pub options: Vec<String>,

    /// Placeholder text
    #[props(default = "Select...")]
    pub placeholder: &'static str,

    /// Additional CSS classes
    #[props(default = "")]
    pub class: &'static str,

    /// Whether the select is disabled
    #[props(default = false)]
    pub is_disabled: bool,

    /// Change event handler
    pub on_change: EventHandler<String>,

    /// Test ID for E2E test selectors
    #[props(default)]
    pub testid: Option<&'static str>,
}

/// Basic select/dropdown component
#[component]
pub fn Select(props: SelectProps) -> Element {
    let class = select_legacy_classes(props.class);

    rsx! {
        met_widgets::NativeSelect {
            value: props.value,
            options: props.options,
            placeholder: props.placeholder.to_string(),
            disabled: props.is_disabled,
            class,
            testid: props.testid,
            on_change: Some(props.on_change),
        }
    }
}

fn select_legacy_classes(extra_class: &str) -> String {
    join_classes(&["select", extra_class])
}

fn join_classes(classes: &[&str]) -> String {
    classes
        .iter()
        .copied()
        .filter(|class| !class.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXTRA_CLASS: &str = "custom-select";

    #[test]
    fn select_classes_append_extra_class() {
        let classes = select_legacy_classes(EXTRA_CLASS);

        assert_eq!(classes, "select custom-select");
    }

    #[test]
    fn select_classes_omit_empty_extra_class() {
        let classes = select_legacy_classes("");

        assert_eq!(classes, "select");
    }
}
