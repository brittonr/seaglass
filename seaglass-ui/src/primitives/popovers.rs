//! Legacy terminal popover API backed by Meteorite widgets.

use dioxus::prelude::*;
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        reason = "the compatibility adapter distinguishes the legacy popover API from the concrete Rats types"
    )
)]
use met_widgets::popover::{
    PopoverPosition as MeteoritePopoverPosition, PopoverTrigger as MeteoritePopoverTrigger,
};

#[derive(PartialEq, Props, Clone)]
pub struct TerminalPopoverProps {
    pub content: Element,
    pub children: Element,
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn TerminalPopover(props: TerminalPopoverProps) -> Element {
    rsx! {
        MeteoritePopoverTrigger {
            content: props.content,
            position: MeteoritePopoverPosition::Bottom,
            class: "popover__wrapper",
            trigger_class: "popover__trigger",
            testid: props.testid,
            {props.children}
        }
    }
}
