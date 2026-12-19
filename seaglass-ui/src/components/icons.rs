use dioxus::prelude::*;

const ICON_SVG_CLASS: &str = "icon icon-svg";
const ICON_EMOJI_CLASS: &str = "icon icon-emoji";

mod names;
pub use names::IconName;

/// Closed icon scales mapped to explicit CSS sizes.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconSize {
    Small,
    Medium,
    Large,
    ExtraLarge,
}

#[derive(Props, Clone, PartialEq)]
pub struct IconProps {
    /// The icon to display
    pub icon: IconName,

    /// Icon rendered dimension in pixels
    #[props(default = IconSize::Medium)]
    pub dimension_px: IconSize,

    /// Icon color (CSS color value)
    #[props(default = "currentColor".to_string())]
    pub color: String,

    /// Whether to use emoji fallback instead of SVG
    #[props(default = false)]
    pub is_emoji_fallback: bool,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Icon(props: IconProps) -> Element {
    let size = icon_size_to_meteorite(props.dimension_px);
    let class = icon_classes(props.is_emoji_fallback, &props.class);

    rsx! {
        met_widgets::Icon {
            icon: met_widgets::IconName::Info,
            size,
            color: props.color,
            class,
            testid: props.testid,
            emoji_fallback: props.is_emoji_fallback,
            svg_path: Some(props.icon.svg_path()),
            emoji: Some(props.icon.emoji()),
        }
    }
}

const fn icon_size_to_meteorite(size: IconSize) -> met_core::Size {
    match size {
        IconSize::Small => met_core::Size::Sm,
        IconSize::Medium => met_core::Size::Md,
        IconSize::Large => met_core::Size::Lg,
        IconSize::ExtraLarge => met_core::Size::Xl,
    }
}

fn icon_classes(is_emoji_fallback: bool, extra_class: &str) -> String {
    let base_class = if is_emoji_fallback {
        ICON_EMOJI_CLASS
    } else {
        ICON_SVG_CLASS
    };

    join_classes(&[base_class, extra_class])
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

    const EXTRA_CLASS: &str = "custom-icon";

    #[test]
    fn icon_size_mapping_preserves_extra_large_size() {
        let size = icon_size_to_meteorite(IconSize::ExtraLarge);

        assert_eq!(size, met_core::Size::Xl);
    }

    #[test]
    fn icon_classes_include_svg_base_and_extra_class() {
        let classes = icon_classes(false, EXTRA_CLASS);

        assert_eq!(classes, "icon icon-svg custom-icon");
    }

    #[test]
    fn icon_classes_include_emoji_base_and_omit_empty_extra_class() {
        let classes = icon_classes(true, "");

        assert_eq!(classes, "icon icon-emoji");
    }

    #[test]
    fn icon_catalog_still_provides_seaglass_specific_paths() {
        assert_eq!(IconName::Pipeline.emoji(), "🚰");
        assert!(!IconName::Pipeline.svg_path().is_empty());
    }
}
