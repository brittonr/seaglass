//! Compatibility tooltip API backed by Meteorite widgets.

use dioxus::prelude::*;

const TOOLTIP_CONTENT_CLASS: &str = "tooltip-content";

/// Closed tooltip placements mapped to Meteorite widget positions.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TooltipPosition {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Props, Clone, PartialEq)]
pub struct TooltipProps {
    /// The content to display in the tooltip
    pub tooltip: String,

    /// The element that triggers the tooltip
    pub children: Element,

    /// Position of the tooltip relative to the trigger
    #[props(default = TooltipPosition::Top)]
    pub position: TooltipPosition,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Whether to show the tooltip on hover (true) or click (false)
    #[props(default = true)]
    pub is_hover_triggered: bool,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Tooltip(props: TooltipProps) -> Element {
    let position = position_to_meteorite(props.position);
    let class = legacy_classes(props.position, &props.class);

    rsx! {
        met_widgets::tooltip::Tooltip {
            tooltip: props.tooltip,
            position,
            class,
            content_class: TOOLTIP_CONTENT_CLASS.to_string(),
            hover_triggered: props.is_hover_triggered,
            testid: props.testid,
            {props.children}
        }
    }
}

const fn position_to_meteorite(
    position: TooltipPosition,
) -> met_widgets::tooltip::TooltipPosition {
    match position {
        TooltipPosition::Top => met_widgets::tooltip::TooltipPosition::Top,
        TooltipPosition::Bottom => met_widgets::tooltip::TooltipPosition::Bottom,
        TooltipPosition::Left => met_widgets::tooltip::TooltipPosition::Left,
        TooltipPosition::Right => met_widgets::tooltip::TooltipPosition::Right,
    }
}

fn legacy_classes(position: TooltipPosition, extra_class: &str) -> String {
    join_classes(&["tooltip", position_class(position), extra_class])
}

const fn position_class(position: TooltipPosition) -> &'static str {
    match position {
        TooltipPosition::Top => "tooltip-top",
        TooltipPosition::Bottom => "tooltip-bottom",
        TooltipPosition::Left => "tooltip-left",
        TooltipPosition::Right => "tooltip-right",
    }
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

    const EXTRA_CLASS: &str = "custom-tooltip";

    #[test]
    fn position_mapping_preserves_right() {
        assert_eq!(
            position_to_meteorite(TooltipPosition::Right),
            met_widgets::tooltip::TooltipPosition::Right
        );
    }

    #[test]
    fn classes_include_position_and_extra_class() {
        let classes = legacy_classes(TooltipPosition::Bottom, EXTRA_CLASS);

        assert_eq!(classes, "tooltip tooltip-bottom custom-tooltip");
    }

    #[test]
    fn classes_omit_empty_extra_class() {
        let classes = legacy_classes(TooltipPosition::Top, "");

        assert_eq!(classes, "tooltip tooltip-top");
    }
}
