#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        reason = "the compatibility adapter distinguishes legacy and Rats switch types at one boundary"
    )
)]
//! Legacy terminal switch API backed by Meteorite widgets.

use dioxus::prelude::*;
use met_widgets::Switch as MeteoriteSwitch;

#[derive(PartialEq, Props, Clone)]
pub struct TerminalSwitchProps {
    pub checked: Signal<bool>,
    #[props(optional)]
    pub label: Option<String>,
    #[props(optional)]
    pub is_disabled: Option<bool>,
    #[props(optional)]
    pub on_change: Option<EventHandler<bool>>,
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn TerminalSwitch(props: TerminalSwitchProps) -> Element {
    let checked_for_projection = props.checked;
    let mut checked_for_callback = props.checked;
    let checked = use_memo(move || Some(*checked_for_projection.read()));
    let is_disabled = props.is_disabled.unwrap_or(false);
    let disabled = use_memo(move || is_disabled);

    rsx! {
        div { "data-testid": props.testid.unwrap_or_default(),
            MeteoriteSwitch {
                checked,
                label: props.label.unwrap_or_default(),
                disabled,
                class: "switch",
                on_checked_change: move |is_checked| {
                    checked_for_callback.set(is_checked);
                    if let Some(handler) = &props.on_change {
                        handler.call(is_checked);
                    }
                },
            }
        }
    }
}
