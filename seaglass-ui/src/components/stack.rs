//! Compatibility stack API backed by Meteorite layout primitives.

use dioxus::prelude::*;

const DEFAULT_STACK_GAP: &str = "";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackDirection {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackSpacing {
    None,
    Small,
    Medium,
    Large,
    Between,
}

#[derive(Props, Clone, PartialEq)]
pub struct StackProps {
    /// Stack content
    pub children: Element,

    /// Stack direction
    #[props(default = StackDirection::Vertical)]
    pub direction: StackDirection,

    /// Spacing between items
    #[props(default = StackSpacing::Medium)]
    pub spacing: StackSpacing,

    /// Whether to center items
    #[props(default = false)]
    pub is_centered: bool,

    /// Align items (start, center, end, stretch)
    #[props(default = String::new())]
    pub align_items: String,

    /// Whether to wrap items
    #[props(default = false)]
    pub should_wrap: bool,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Stack(props: StackProps) -> Element {
    let class = stack_legacy_classes(
        props.direction,
        props.spacing,
        props.is_centered,
        &props.align_items,
        props.should_wrap,
        &props.class,
    );

    match props.direction {
        StackDirection::Vertical => rsx! {
            met_layout::VStack {
                gap: DEFAULT_STACK_GAP.to_string(),
                class,
                testid: props.testid,
                {props.children}
            }
        },
        StackDirection::Horizontal => rsx! {
            met_layout::HStack {
                gap: DEFAULT_STACK_GAP.to_string(),
                class,
                testid: props.testid,
                {props.children}
            }
        },
    }
}

fn stack_legacy_classes(
    direction: StackDirection,
    spacing: StackSpacing,
    is_centered: bool,
    align_items: &str,
    should_wrap: bool,
    extra_class: &str,
) -> String {
    let align_class = stack_align_class(align_items);
    join_classes(&[
        "flex",
        stack_direction_class(direction),
        stack_spacing_class(spacing),
        stack_center_class(direction, is_centered),
        &align_class,
        stack_wrap_class(should_wrap),
        extra_class,
    ])
}

const fn stack_direction_class(direction: StackDirection) -> &'static str {
    match direction {
        StackDirection::Vertical => "flex-column",
        StackDirection::Horizontal => "flex-row",
    }
}

const fn stack_spacing_class(spacing: StackSpacing) -> &'static str {
    match spacing {
        StackSpacing::None => "",
        StackSpacing::Small => "gap-sm",
        StackSpacing::Medium => "gap-md",
        StackSpacing::Large => "gap-lg",
        StackSpacing::Between => "justify-between",
    }
}

const fn stack_center_class(direction: StackDirection, is_centered: bool) -> &'static str {
    if !is_centered {
        return "";
    }

    match direction {
        StackDirection::Vertical => "align-center",
        StackDirection::Horizontal => "justify-center",
    }
}

fn stack_align_class(align_items: &str) -> String {
    if align_items.is_empty() {
        String::new()
    } else {
        format!("items-{align_items}")
    }
}

fn stack_wrap_class(should_wrap: bool) -> &'static str {
    if should_wrap { "flex-wrap" } else { "" }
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

    const EXTRA_CLASS: &str = "custom-stack";

    #[test]
    fn stack_classes_include_horizontal_spacing_alignment_wrap_and_extra_class() {
        let classes = stack_legacy_classes(
            StackDirection::Horizontal,
            StackSpacing::Small,
            true,
            "start",
            true,
            EXTRA_CLASS,
        );

        assert_eq!(
            classes,
            "flex flex-row gap-sm justify-center items-start flex-wrap custom-stack"
        );
    }

    #[test]
    fn stack_classes_omit_empty_optional_classes() {
        let classes = stack_legacy_classes(
            StackDirection::Vertical,
            StackSpacing::None,
            false,
            "",
            false,
            "",
        );

        assert_eq!(classes, "flex flex-column");
    }
}
