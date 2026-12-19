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
        reason = "the adapter exhaustively translates the frozen compatibility enum and Dioxus state construction prevents a const boundary"
    )
)]
//! Legacy terminal checkbox API backed by Meteorite widgets.

use dioxus::prelude::*;
use met_widgets::{Checkbox as MeteoriteCheckbox, CheckboxState as MeteoriteCheckboxState};

#[derive(PartialEq, Props, Clone)]
pub struct TerminalCheckboxProps {
    pub checked: Signal<bool>,
    #[props(optional)]
    pub label: Option<String>,
    #[props(optional)]
    pub is_disabled: Option<bool>,
    #[props(optional)]
    pub on_change: Option<EventHandler<bool>>,
    #[props(optional)]
    pub scale: Option<CheckboxSize>,
    #[props(default)]
    pub testid: Option<&'static str>,
}

/// Closed checkbox scales used by the legacy class mapping.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Clone, Copy, PartialEq)]
pub enum CheckboxSize {
    Small,
    Medium,
    Large,
}

impl CheckboxSize {
    fn class(self) -> &'static str {
        match self {
            Self::Small => "checkbox--small",
            Self::Medium => "checkbox--medium",
            Self::Large => "checkbox--large",
        }
    }
}

#[component]
pub fn TerminalCheckbox(props: TerminalCheckboxProps) -> Element {
    let checked_for_projection = props.checked;
    let mut checked_for_callback = props.checked;
    let checked = use_memo(move || {
        Some(bool_to_meteorite_checkbox_state(
            *checked_for_projection.read(),
        ))
    });
    let is_disabled = props.is_disabled.unwrap_or(false);
    let disabled = use_memo(move || is_disabled);
    let class = format!(
        "checkbox {}",
        props.scale.unwrap_or(CheckboxSize::Medium).class()
    );

    rsx! {
        div { "data-testid": props.testid.unwrap_or_default(),
            MeteoriteCheckbox {
                checked,
                label: props.label.unwrap_or_default(),
                disabled,
                class,
                on_checked_change: move |state| {
                    let is_checked = meteorite_checkbox_state_to_bool(state);
                    checked_for_callback.set(is_checked);
                    if let Some(handler) = &props.on_change {
                        handler.call(is_checked);
                    }
                },
            }
        }
    }
}

fn bool_to_meteorite_checkbox_state(is_checked: bool) -> MeteoriteCheckboxState {
    if is_checked {
        MeteoriteCheckboxState::Checked
    } else {
        MeteoriteCheckboxState::Unchecked
    }
}

fn meteorite_checkbox_state_to_bool(state: MeteoriteCheckboxState) -> bool {
    matches!(state, MeteoriteCheckboxState::Checked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_state_roundtrip_preserves_true() {
        let state = bool_to_meteorite_checkbox_state(true);

        assert!(meteorite_checkbox_state_to_bool(state));
    }

    #[test]
    fn unchecked_state_roundtrip_preserves_false() {
        let state = bool_to_meteorite_checkbox_state(false);

        assert!(!meteorite_checkbox_state_to_bool(state));
    }
}
