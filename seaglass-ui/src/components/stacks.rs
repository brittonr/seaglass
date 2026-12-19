//! Compatibility stack API backed by Meteorite layout primitives.

use dioxus::prelude::*;

const DEFAULT_STACK_GAP: &str = "";

/// Closed vertical/horizontal stack axes; adding an axis requires layout mapping review.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackDirection {
    Vertical,
    Horizontal,
}

/// Closed stack spacing palette; adding a value requires CSS mapping review.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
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
    let class = legacy_classes(&props);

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

fn legacy_classes(props: &StackProps) -> String {
    let align_css_class = align_class(&props.align_items);
    join_classes(&[
        "flex",
        direction_class(props.direction),
        spacing_class(props.spacing),
        center_class(props.direction, props.is_centered),
        &align_css_class,
        wrap_class(props.should_wrap),
        &props.class,
    ])
}

const fn direction_class(direction: StackDirection) -> &'static str {
    match direction {
        StackDirection::Vertical => "flex-column",
        StackDirection::Horizontal => "flex-row",
    }
}

const fn spacing_class(spacing: StackSpacing) -> &'static str {
    match spacing {
        StackSpacing::None => "",
        StackSpacing::Small => "gap-sm",
        StackSpacing::Medium => "gap-md",
        StackSpacing::Large => "gap-lg",
        StackSpacing::Between => "justify-between",
    }
}

const fn center_class(direction: StackDirection, is_centered: bool) -> &'static str {
    if !is_centered {
        return "";
    }

    match direction {
        StackDirection::Vertical => "align-center",
        StackDirection::Horizontal => "justify-center",
    }
}

fn align_class(align_items: &str) -> String {
    if align_items.is_empty() {
        String::new()
    } else {
        format!("items-{align_items}")
    }
}

fn wrap_class(should_wrap: bool) -> &'static str {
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
    fn classes_include_horizontal_spacing_alignment_wrap_and_extra_class() {
        let props = StackProps {
            children: rsx! {},
            direction: StackDirection::Horizontal,
            spacing: StackSpacing::Small,
            is_centered: true,
            align_items: "start".to_string(),
            should_wrap: true,
            class: EXTRA_CLASS.to_string(),
            testid: None,
        };
        let classes = legacy_classes(&props);

        assert_eq!(
            classes,
            "flex flex-row gap-sm justify-center items-start flex-wrap custom-stack"
        );
    }

    #[test]
    fn classes_omit_empty_optional_classes() {
        let props = StackProps {
            children: rsx! {},
            direction: StackDirection::Vertical,
            spacing: StackSpacing::None,
            is_centered: false,
            align_items: String::new(),
            should_wrap: false,
            class: String::new(),
            testid: None,
        };
        let classes = legacy_classes(&props);

        assert_eq!(classes, "flex flex-column");
    }
}
