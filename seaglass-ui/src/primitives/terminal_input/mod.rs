#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        reason = "the compatibility adapter distinguishes legacy and Rats input types at one boundary"
    )
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        tigerstyle::fragile_exhaustive_enum_match,
        tigerstyle::assertion_density,
        reason = "the adapter exhaustively translates frozen compatibility enums and its allocation-only class mapper has no runtime invariant to assert"
    )
)]
//! Legacy terminal input API backed by Meteorite widgets.

use dioxus::prelude::*;
use met_core::Size as MeteoriteSize;
use met_widgets::TextInput as MeteoriteTextInput;

#[derive(PartialEq, Props, Clone)]
pub struct TerminalInputProps {
    #[props(optional)]
    pub value: Option<String>,
    #[props(default = "text")]
    pub input_type: &'static str,
    #[props(optional)]
    pub placeholder: Option<String>,
    #[props(optional)]
    pub class: Option<String>,
    #[props(default = false)]
    pub is_disabled: bool,
    #[props(default = false)]
    pub is_readonly: bool,
    #[props(default = false)]
    pub is_required: bool,
    #[props(optional)]
    pub oninput: Option<EventHandler<String>>,
    #[props(optional)]
    pub onchange: Option<EventHandler<String>>,
    #[props(optional)]
    pub onfocus: Option<EventHandler<()>>,
    #[props(optional)]
    pub onblur: Option<EventHandler<()>>,
    #[props(optional)]
    pub onkeypress: Option<EventHandler<KeyboardEvent>>,
    #[props(optional)]
    pub scale: Option<InputSize>,
    #[props(optional)]
    pub variant: Option<InputVariant>,
    #[props(optional)]
    pub validation_state: Option<ValidationState>,
    #[props(default)]
    pub testid: Option<&'static str>,
}

/// Closed terminal input scales mapped to Meteorite sizes.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Clone, Copy, PartialEq)]
pub enum InputSize {
    Small,
    Medium,
    Large,
}

/// Closed terminal input skins used by the legacy class mapping.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Clone, Copy, PartialEq)]
pub enum InputVariant {
    Default,
    Ghost,
    Outline,
}

/// Closed validation states used by the legacy field class mapping.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Clone, Copy, PartialEq)]
pub enum ValidationState {
    Valid,
    Invalid,
    Warning,
}

#[component]
pub fn TerminalInput(props: TerminalInputProps) -> Element {
    let size = input_size_to_meteorite(props.scale.unwrap_or(InputSize::Medium));
    let class = terminal_input_classes(&props);

    rsx! {
        div { class: "input__container", "data-testid": props.testid.unwrap_or_default(),
            MeteoriteTextInput {
                value: props.value.unwrap_or_default(),
                placeholder: props.placeholder.unwrap_or_default(),
                input_type: props.input_type.to_string(),
                size,
                disabled: props.is_disabled,
                readonly: props.is_readonly,
                required: props.is_required,
                class,
                on_value_input: props.oninput,
                onchange: props.onchange,
                onfocus: props.onfocus,
                onblur: props.onblur,
                onkeypress: props.onkeypress,
            }
        }
    }
}

fn input_size_to_meteorite(size: InputSize) -> MeteoriteSize {
    match size {
        InputSize::Small => MeteoriteSize::Sm,
        InputSize::Medium => MeteoriteSize::Md,
        InputSize::Large => MeteoriteSize::Lg,
    }
}

fn terminal_input_classes(props: &TerminalInputProps) -> String {
    let size_class = match props.scale.unwrap_or(InputSize::Medium) {
        InputSize::Small => "input--small",
        InputSize::Medium => "input--medium",
        InputSize::Large => "input--large",
    };
    let variant_class = match props.variant.unwrap_or(InputVariant::Default) {
        InputVariant::Default => "input--default",
        InputVariant::Ghost => "input--ghost",
        InputVariant::Outline => "input--outline",
    };
    let validation_class = match props.validation_state {
        Some(ValidationState::Valid) => "input--valid",
        Some(ValidationState::Invalid) => "input--invalid",
        Some(ValidationState::Warning) => "input--warning",
        None => "",
    };

    join_classes(&[
        "input",
        size_class,
        variant_class,
        validation_class,
        if props.is_disabled {
            "input--disabled"
        } else {
            ""
        },
        if props.is_readonly {
            "input--readonly"
        } else {
            ""
        },
        if props.is_required {
            "input--required"
        } else {
            ""
        },
        props.class.as_deref().unwrap_or_default(),
    ])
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

    fn default_props() -> TerminalInputProps {
        TerminalInputProps {
            value: None,
            input_type: "text",
            placeholder: None,
            class: None,
            is_disabled: false,
            is_readonly: false,
            is_required: false,
            oninput: None,
            onchange: None,
            onfocus: None,
            onblur: None,
            onkeypress: None,
            scale: None,
            variant: None,
            validation_state: None,
            testid: None,
        }
    }

    #[test]
    fn default_classes_preserve_medium_input_contract() {
        assert_eq!(
            terminal_input_classes(&default_props()),
            "input input--medium input--default"
        );
    }

    #[test]
    fn invalid_readonly_input_preserves_both_states() {
        let props = TerminalInputProps {
            is_readonly: true,
            validation_state: Some(ValidationState::Invalid),
            ..default_props()
        };

        assert_eq!(
            terminal_input_classes(&props),
            "input input--medium input--default input--invalid input--readonly"
        );
    }
}
