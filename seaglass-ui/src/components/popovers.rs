//! Compatibility popover API backed by Meteorite widgets.

use dioxus::prelude::*;

const POPOVER_ARROW_CLASS: &str = "popover-arrow";
const POPOVER_CONTENT_CLASS: &str = "popover-content";
const POPOVER_TRIGGER_CLASS: &str = "relative";

/// Wrapper for popover content (used as a marker in some components)
#[component]
pub fn PopoverContent(children: Element) -> Element {
    rsx! { met_widgets::popover::PopoverContent { {children} } }
}

/// Closed placement choices mapped to Meteorite popover positions.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopoverPosition {
    Top,
    Bottom,
    Left,
    Right,
    TopStart,
    TopEnd,
    BottomStart,
    BottomEnd,
}

#[derive(Props, Clone, PartialEq)]
pub struct PopoverProps {
    /// The content to display in the popover
    pub content: Element,

    /// The trigger element
    pub children: Element,

    /// Whether the popover is open
    pub is_open: Signal<bool>,

    /// Position of the popover
    #[props(default = PopoverPosition::Bottom)]
    pub position: PopoverPosition,

    /// Whether to show an arrow pointing to the trigger
    #[props(default = true)]
    pub has_arrow: bool,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Popover(props: PopoverProps) -> Element {
    let position = popover_position_to_meteorite(props.position);
    let class = popover_container_classes(&props.class);

    rsx! {
        met_widgets::popover::Popover {
            content: props.content,
            open: props.is_open,
            position,
            arrow: props.has_arrow,
            class,
            arrow_class: POPOVER_ARROW_CLASS.to_string(),
            content_class: POPOVER_CONTENT_CLASS.to_string(),
            testid: props.testid,
            {props.children}
        }
    }
}

/// Simple popover trigger that handles open/close state
#[derive(Props, Clone, PartialEq)]
pub struct PopoverTriggerProps {
    /// The popover content
    pub content: Element,

    /// The trigger element
    pub children: Element,

    /// Position of the popover
    #[props(default = PopoverPosition::Bottom)]
    pub position: PopoverPosition,

    /// Whether to trigger on hover (true) or click (false)
    #[props(default = false)]
    pub is_hover_triggered: bool,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,
}

#[component]
pub fn PopoverTrigger(props: PopoverTriggerProps) -> Element {
    let position = popover_position_to_meteorite(props.position);

    rsx! {
        met_widgets::popover::PopoverTrigger {
            content: props.content,
            position,
            hover_triggered: props.is_hover_triggered,
            class: props.class,
            trigger_class: POPOVER_TRIGGER_CLASS.to_string(),
            {props.children}
        }
    }
}

const fn popover_position_to_meteorite(
    position: PopoverPosition,
) -> met_widgets::popover::PopoverPosition {
    match position {
        PopoverPosition::Top => met_widgets::popover::PopoverPosition::Top,
        PopoverPosition::Bottom => met_widgets::popover::PopoverPosition::Bottom,
        PopoverPosition::Left => met_widgets::popover::PopoverPosition::Left,
        PopoverPosition::Right => met_widgets::popover::PopoverPosition::Right,
        PopoverPosition::TopStart => met_widgets::popover::PopoverPosition::TopStart,
        PopoverPosition::TopEnd => met_widgets::popover::PopoverPosition::TopEnd,
        PopoverPosition::BottomStart => met_widgets::popover::PopoverPosition::BottomStart,
        PopoverPosition::BottomEnd => met_widgets::popover::PopoverPosition::BottomEnd,
    }
}

fn popover_container_classes(extra_class: &str) -> String {
    join_classes(&["popover-container", extra_class])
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

    const EXTRA_CLASS: &str = "custom-popover";

    #[test]
    fn popover_position_mapping_preserves_bottom_end() {
        assert_eq!(
            popover_position_to_meteorite(PopoverPosition::BottomEnd),
            met_widgets::popover::PopoverPosition::BottomEnd
        );
    }

    #[test]
    fn popover_container_classes_append_extra_class() {
        let classes = popover_container_classes(EXTRA_CLASS);

        assert_eq!(classes, "popover-container custom-popover");
    }

    #[test]
    fn popover_container_classes_omit_empty_extra_class() {
        let classes = popover_container_classes("");

        assert_eq!(classes, "popover-container");
    }
}
