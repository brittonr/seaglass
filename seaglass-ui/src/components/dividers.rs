//! Compatibility divider API backed by Meteorite widgets.

use dioxus::prelude::*;

const DIVIDER_TEXT_CLASS: &str = "divider-text";

/// Closed orientation domain for the horizontal/vertical Meteorite divider.
///
/// A new orientation requires reviewing every axis-dependent adapter mapping.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DividerOrientation {
    Horizontal,
    Vertical,
}

/// Closed line-style palette for the Meteorite divider adapter.
///
/// A new style requires reviewing every divider-style and CSS mapping.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DividerVariant {
    Solid,
    Dashed,
    Dotted,
}

#[derive(Props, Clone, PartialEq)]
pub struct DividerProps {
    /// Orientation of the divider
    #[props(default = DividerOrientation::Horizontal)]
    pub orientation: DividerOrientation,

    /// Visual style variant
    #[props(default = DividerVariant::Solid)]
    pub variant: DividerVariant,

    /// Optional text to display in the middle of the divider
    #[props(default = String::new())]
    pub text: String,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Divider(props: DividerProps) -> Element {
    let is_horizontal = divider_orientation_to_horizontal(props.orientation);
    let style = divider_variant_to_meteorite(props.variant);
    let text = divider_text(&props.text);
    let class = divider_legacy_classes(
        props.orientation,
        props.variant,
        text.is_some(),
        &props.class,
    );

    rsx! {
        met_widgets::divider::Divider {
            horizontal: is_horizontal,
            style,
            text,
            class,
            text_class: DIVIDER_TEXT_CLASS.to_string(),
            testid: props.testid,
        }
    }
}

const fn divider_orientation_to_horizontal(orientation: DividerOrientation) -> bool {
    matches!(orientation, DividerOrientation::Horizontal)
}

const fn divider_variant_to_meteorite(
    variant: DividerVariant,
) -> met_widgets::divider::DividerStyle {
    match variant {
        DividerVariant::Solid => met_widgets::divider::DividerStyle::Solid,
        DividerVariant::Dashed => met_widgets::divider::DividerStyle::Dashed,
        DividerVariant::Dotted => met_widgets::divider::DividerStyle::Dotted,
    }
}

fn divider_text(text: &str) -> Option<String> {
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

fn divider_legacy_classes(
    orientation: DividerOrientation,
    variant: DividerVariant,
    has_text: bool,
    extra_class: &str,
) -> String {
    let base_class = if has_text {
        "divider-with-text"
    } else {
        "divider"
    };

    join_classes(&[
        base_class,
        divider_orientation_class(orientation),
        divider_variant_class(variant),
        extra_class,
    ])
}

const fn divider_orientation_class(orientation: DividerOrientation) -> &'static str {
    match orientation {
        DividerOrientation::Horizontal => "divider-horizontal",
        DividerOrientation::Vertical => "divider-vertical",
    }
}

const fn divider_variant_class(variant: DividerVariant) -> &'static str {
    match variant {
        DividerVariant::Solid => "",
        DividerVariant::Dashed => "divider-dashed",
        DividerVariant::Dotted => "divider-dotted",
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

    const EXTRA_CLASS: &str = "custom-divider";

    #[test]
    fn divider_orientation_mapping_preserves_vertical() {
        assert!(!divider_orientation_to_horizontal(
            DividerOrientation::Vertical
        ));
    }

    #[test]
    fn divider_variant_mapping_preserves_dotted() {
        let style = divider_variant_to_meteorite(DividerVariant::Dotted);

        assert_eq!(style, met_widgets::divider::DividerStyle::Dotted);
    }

    #[test]
    fn divider_text_returns_none_for_empty_text() {
        assert_eq!(divider_text(""), None);
    }

    #[test]
    fn divider_text_wraps_non_empty_text() {
        assert_eq!(divider_text("Section"), Some("Section".to_string()));
    }

    #[test]
    fn legacy_classes_include_text_orientation_variant_and_extra_class() {
        let classes = divider_legacy_classes(
            DividerOrientation::Vertical,
            DividerVariant::Dashed,
            true,
            EXTRA_CLASS,
        );

        assert_eq!(
            classes,
            "divider-with-text divider-vertical divider-dashed custom-divider"
        );
    }

    #[test]
    fn legacy_classes_omit_empty_optional_classes() {
        let classes = divider_legacy_classes(
            DividerOrientation::Horizontal,
            DividerVariant::Solid,
            false,
            "",
        );

        assert_eq!(classes, "divider divider-horizontal");
    }
}
