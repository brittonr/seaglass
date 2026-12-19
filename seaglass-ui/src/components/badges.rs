//! Compatibility badge API backed by Meteorite widgets.

use dioxus::prelude::*;

/// Closed badge palette; new variants require Meteorite and CSS mapping review.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeVariant {
    Default,
    Primary,
    Secondary,
    Success,
    Error,
    Warning,
    Info,
}

/// Closed badge scales; new sizes require Meteorite mapping review.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeSize {
    Small,
    Medium,
    Large,
}

#[derive(Props, Clone, PartialEq)]
pub struct BadgeProps {
    /// Badge content
    #[props(default)]
    pub children: Element,

    /// Badge variant
    #[props(default = BadgeVariant::Default)]
    pub variant: BadgeVariant,

    /// Badge visual scale
    #[props(default = BadgeSize::Medium)]
    pub scale: BadgeSize,

    /// Whether badge is rounded (pill shape)
    #[props(default = false)]
    pub is_rounded: bool,

    /// Additional CSS classes
    #[props(default = "")]
    pub class: &'static str,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Badge(props: BadgeProps) -> Element {
    let variant = variant_to_meteorite(props.variant);
    let size = size_to_meteorite(props.scale);
    let class = legacy_classes(props.variant, props.scale, props.is_rounded, props.class);

    rsx! {
        met_widgets::Badge {
            variant,
            size,
            rounded: props.is_rounded,
            class,
            testid: props.testid,
            {props.children}
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "custom badge variants allocate owned Meteorite labels through non-const string APIs"
    )
)]
fn variant_to_meteorite(variant: BadgeVariant) -> met_core::Variant {
    match variant {
        BadgeVariant::Default => met_core::Variant::Default,
        BadgeVariant::Primary => met_core::Variant::Primary,
        BadgeVariant::Secondary => met_core::Variant::Secondary,
        BadgeVariant::Success => met_core::Variant::Success,
        BadgeVariant::Error => met_core::Variant::Danger,
        BadgeVariant::Warning => met_core::Variant::Warning,
        BadgeVariant::Info => met_core::Variant::Custom("info".to_string()),
    }
}

const fn size_to_meteorite(size: BadgeSize) -> met_core::Size {
    match size {
        BadgeSize::Small => met_core::Size::Sm,
        BadgeSize::Medium => met_core::Size::Md,
        BadgeSize::Large => met_core::Size::Lg,
    }
}

fn legacy_classes(
    variant: BadgeVariant,
    size: BadgeSize,
    is_rounded: bool,
    extra_class: &str,
) -> String {
    join_classes(&[
        "badge",
        variant_class(variant),
        size_class(size),
        rounded_class(is_rounded),
        extra_class,
    ])
}

const fn variant_class(variant: BadgeVariant) -> &'static str {
    match variant {
        BadgeVariant::Default => "",
        BadgeVariant::Primary => "badge-primary",
        BadgeVariant::Secondary => "badge-secondary",
        BadgeVariant::Success => "badge-success",
        BadgeVariant::Error => "badge-error",
        BadgeVariant::Warning => "badge-warning",
        BadgeVariant::Info => "badge-info",
    }
}

const fn size_class(size: BadgeSize) -> &'static str {
    match size {
        BadgeSize::Small => "badge-sm",
        BadgeSize::Medium => "",
        BadgeSize::Large => "badge-lg",
    }
}

fn rounded_class(is_rounded: bool) -> &'static str {
    if is_rounded { "badge-pill" } else { "" }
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

    const EXTRA_CLASS: &str = "custom-badge";

    #[test]
    fn variant_mapping_preserves_error_as_danger() {
        let variant = variant_to_meteorite(BadgeVariant::Error);

        assert_eq!(variant, met_core::Variant::Danger);
    }

    #[test]
    fn variant_mapping_preserves_info_as_custom_variant() {
        let variant = variant_to_meteorite(BadgeVariant::Info);

        assert_eq!(variant, met_core::Variant::Custom("info".to_string()));
    }

    #[test]
    fn size_mapping_preserves_large_size() {
        let size = size_to_meteorite(BadgeSize::Large);

        assert_eq!(size, met_core::Size::Lg);
    }

    #[test]
    fn legacy_classes_include_variant_size_rounded_and_extra_class() {
        let classes =
            legacy_classes(BadgeVariant::Primary, BadgeSize::Large, true, EXTRA_CLASS);

        assert_eq!(
            classes,
            "badge badge-primary badge-lg badge-pill custom-badge"
        );
    }

    #[test]
    fn legacy_classes_omit_empty_optional_classes() {
        let classes = legacy_classes(BadgeVariant::Default, BadgeSize::Medium, false, "");

        assert_eq!(classes, "badge");
    }
}
