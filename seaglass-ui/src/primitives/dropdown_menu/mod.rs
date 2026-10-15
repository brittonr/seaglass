#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        reason = "the compatibility adapter distinguishes legacy and Rats popover types at one boundary"
    )
)]
//! Legacy terminal dropdown API backed by the Meteorite popover contract.

use dioxus::prelude::*;
use met_widgets::popover::{
    PopoverPosition as MeteoritePopoverPosition, PopoverTrigger as MeteoritePopoverTrigger,
};

#[derive(PartialEq, Props, Clone)]
pub struct TerminalDropdownMenuProps {
    pub items: Vec<String>,
    pub trigger: Element,
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn TerminalDropdownMenu(props: TerminalDropdownMenuProps) -> Element {
    let content = dropdown_content(&props.items);

    rsx! {
        MeteoritePopoverTrigger {
            content,
            position: MeteoritePopoverPosition::BottomStart,
            class: "dropdown-menu__wrapper",
            trigger_class: "dropdown-menu__trigger",
            testid: props.testid,
            {props.trigger}
        }
    }
}

fn dropdown_content(items: &[String]) -> Element {
    rsx! {
        ul { class: "dropdown-menu__items", role: "menu",
            for item in items {
                li { class: "dropdown-menu__item", role: "menuitem", {item.clone()} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_items_render_without_panicking() {
        let content = dropdown_content(&[]);

        assert!(content.is_ok());
    }
}
