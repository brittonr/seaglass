//! Legacy terminal tooltip API backed by Meteorite widgets.

use dioxus::prelude::*;
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        reason = "the compatibility adapter distinguishes the legacy tooltip API from the concrete Rats types"
    )
)]
use met_widgets::tooltip::{
    Tooltip as MeteoriteTooltip, TooltipPosition as MeteoriteTooltipPosition,
};

#[derive(PartialEq, Props, Clone)]
pub struct TerminalTooltipProps {
    pub content: String,
    pub children: Element,
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn TerminalTooltip(props: TerminalTooltipProps) -> Element {
    rsx! {
        MeteoriteTooltip {
            tooltip: props.content,
            position: MeteoriteTooltipPosition::Top,
            class: "tooltip__wrapper",
            content_class: "tooltip__content",
            testid: props.testid,
            {props.children}
        }
    }
}
