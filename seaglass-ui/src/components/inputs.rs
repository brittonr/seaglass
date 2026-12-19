//! Compatibility input API backed by Meteorite widgets.

use dioxus::prelude::*;

/// Props for the Input component
#[derive(Props, Clone, PartialEq)]
pub struct InputProps {
    /// Input value
    #[props(!optional)]
    pub value: String,

    /// Input type
    #[props(default = "text")]
    pub r#type: &'static str,

    /// Placeholder text
    #[props(default = "")]
    pub placeholder: &'static str,

    /// Additional CSS classes
    #[props(default = "")]
    pub class: &'static str,

    /// Whether the input is disabled
    #[props(default = false)]
    pub is_disabled: bool,

    /// Input event handler
    #[props(!optional)]
    pub oninput: EventHandler<String>,

    /// Test ID for E2E test selectors
    #[props(default)]
    pub testid: Option<&'static str>,
}

/// Basic input component
#[component]
pub fn Input(props: InputProps) -> Element {
    let class = input_legacy_classes(props.class);

    rsx! {
        met_widgets::TextInput {
            value: props.value,
            placeholder: props.placeholder.to_string(),
            input_type: props.r#type.to_string(),
            size: met_core::Size::Md,
            disabled: props.is_disabled,
            class,
            testid: props.testid,
            on_value_input: Some(props.oninput),
        }
    }
}

fn input_legacy_classes(extra_class: &str) -> String {
    join_classes(&["input", extra_class])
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

    const EXTRA_CLASS: &str = "custom-input";

    #[test]
    fn input_classes_append_extra_class() {
        let classes = input_legacy_classes(EXTRA_CLASS);

        assert_eq!(classes, "input custom-input");
    }

    #[test]
    fn input_classes_omit_empty_extra_class() {
        let classes = input_legacy_classes("");

        assert_eq!(classes, "input");
    }
}
