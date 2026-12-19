#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        reason = "the compatibility adapter keeps the established terminal API while it maps values through explicit Rats owner aliases"
    )
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "the adapter exhaustively translates frozen compatibility enums and builder use prevents one uniform const boundary"
    )
)]
//! Legacy terminal radio API backed by Meteorite widgets.

use dioxus::prelude::*;
use met_core::Size as MeteoriteSize;
use met_widgets::{
    RadioGroup as MeteoriteRadioGroup, RadioOption as MeteoriteRadioOption,
    RadioOrientation as MeteoriteRadioOrientation,
};

#[derive(PartialEq, Props, Clone)]
pub struct TerminalRadioGroupProps {
    pub value: Signal<String>,
    pub options: Vec<RadioOption>,
    #[props(optional)]
    pub orientation: Option<RadioOrientation>,
    #[props(optional)]
    pub is_disabled: Option<bool>,
    #[props(optional)]
    pub on_change: Option<EventHandler<String>>,
    #[props(optional)]
    pub scale: Option<RadioSize>,
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[derive(Clone, PartialEq)]
pub struct RadioOption {
    pub value: String,
    pub label: String,
    pub is_disabled: Option<bool>,
}

/// Closed radio axes mapped to Meteorite orientation.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Clone, Copy, PartialEq)]
pub enum RadioOrientation {
    Horizontal,
    Vertical,
}

/// Closed radio scales mapped to Meteorite control sizes.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Clone, Copy, PartialEq)]
pub enum RadioSize {
    Small,
    Medium,
    Large,
}

#[component]
pub fn TerminalRadioGroup(props: TerminalRadioGroupProps) -> Element {
    let orientation =
        radio_orientation_to_meteorite(props.orientation.unwrap_or(RadioOrientation::Vertical));
    let size = radio_size_to_meteorite(props.scale.unwrap_or(RadioSize::Medium));
    let options = props
        .options
        .into_iter()
        .map(radio_option_to_meteorite)
        .collect();

    rsx! {
        div { "data-testid": props.testid.unwrap_or_default(),
            MeteoriteRadioGroup {
                value: props.value,
                options,
                orientation,
                size,
                disabled: props.is_disabled.unwrap_or(false),
                class: "radio",
                on_change: move |value| {
                    if let Some(handler) = &props.on_change {
                        handler.call(value);
                    }
                },
            }
        }
    }
}

fn radio_option_to_meteorite(option: RadioOption) -> MeteoriteRadioOption {
    let mapped = MeteoriteRadioOption::new(option.value, option.label);
    if option.is_disabled.unwrap_or(false) {
        mapped.disabled()
    } else {
        mapped
    }
}

fn radio_orientation_to_meteorite(orientation: RadioOrientation) -> MeteoriteRadioOrientation {
    match orientation {
        RadioOrientation::Horizontal => MeteoriteRadioOrientation::Horizontal,
        RadioOrientation::Vertical => MeteoriteRadioOrientation::Vertical,
    }
}

fn radio_size_to_meteorite(size: RadioSize) -> MeteoriteSize {
    match size {
        RadioSize::Small => MeteoriteSize::Sm,
        RadioSize::Medium => MeteoriteSize::Md,
        RadioSize::Large => MeteoriteSize::Lg,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_mapping_preserves_disabled_state() {
        let option = radio_option_to_meteorite(RadioOption {
            value: "safe".to_string(),
            label: "Safe".to_string(),
            is_disabled: Some(true),
        });

        assert_eq!(option.value, "safe");
        assert_eq!(option.label, "Safe");
        assert!(option.disabled);
    }

    #[test]
    fn size_mapping_preserves_large_size() {
        assert_eq!(radio_size_to_meteorite(RadioSize::Large), MeteoriteSize::Lg);
    }
}
