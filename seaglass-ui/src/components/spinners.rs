//! Compatibility spinner API backed by Meteorite widgets.

use dioxus::prelude::*;

const DEFAULT_LOADING_MESSAGE: &str = "Loading...";

/// Closed spinner scales mapped to Meteorite widget sizes.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpinnerSize {
    Small,
    Medium,
    Large,
}

/// Closed spinner styles mapped to Meteorite widget variants.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpinnerVariant {
    Primary,
    Secondary,
    Light,
    Dark,
}

#[derive(Props, Clone, PartialEq)]
pub struct SpinnerProps {
    /// The spinner visual scale
    #[props(default = SpinnerSize::Medium)]
    pub scale: SpinnerSize,

    /// The spinner variant (color scheme)
    #[props(default = SpinnerVariant::Primary)]
    pub variant: SpinnerVariant,

    /// Optional label text
    pub label: Option<String>,

    /// Whether to center the spinner in its container
    #[props(default = false)]
    pub is_centered: bool,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Spinner(props: SpinnerProps) -> Element {
    let size = spinner_size_to_meteorite(props.scale);
    let variant = spinner_variant_to_meteorite(props.variant);
    let container_class = spinner_container_classes(props.is_centered, &props.class);
    let spinner_class = spinner_legacy_classes(props.scale, props.variant);

    rsx! {
        div {
            class: "{container_class}",
            "data-testid": props.testid.unwrap_or_default(),
            met_widgets::Spinner {
                size,
                variant,
                centered: false,
                class: spinner_class,
            }
            if let Some(label) = &props.label {
                span {
                    class: "spinner-label",
                    {label.clone()}
                }
            }
        }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct LoadingOverlayProps {
    /// Whether the overlay is visible
    pub is_visible: bool,

    /// Loading message
    #[props(default = DEFAULT_LOADING_MESSAGE.to_string())]
    pub message: String,

    /// Whether to blur the background
    #[props(default = true)]
    pub is_background_blurred: bool,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,
}

#[component]
pub fn LoadingOverlay(props: LoadingOverlayProps) -> Element {
    if !props.is_visible {
        return rsx! {};
    }

    let overlay_class = loading_overlay_classes(props.is_background_blurred, &props.class);

    rsx! {
        div {
            class: "{overlay_class}",
            div {
                class: "loading-overlay-content",
                Spinner {
                    scale: SpinnerSize::Large,
                    variant: SpinnerVariant::Light,
                    is_centered: true,
                    label: props.message,
                }
            }
        }
    }
}

const fn spinner_size_to_meteorite(size: SpinnerSize) -> met_core::Size {
    match size {
        SpinnerSize::Small => met_core::Size::Sm,
        SpinnerSize::Medium => met_core::Size::Md,
        SpinnerSize::Large => met_core::Size::Lg,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "light and dark variants allocate owned Meteorite labels through non-const string APIs"
    )
)]
fn spinner_variant_to_meteorite(variant: SpinnerVariant) -> met_core::Variant {
    match variant {
        SpinnerVariant::Primary => met_core::Variant::Primary,
        SpinnerVariant::Secondary => met_core::Variant::Secondary,
        SpinnerVariant::Light => met_core::Variant::Custom("light".to_string()),
        SpinnerVariant::Dark => met_core::Variant::Custom("dark".to_string()),
    }
}

fn spinner_container_classes(is_centered: bool, extra_class: &str) -> String {
    join_classes(&[
        "spinner-container",
        spinner_centered_class(is_centered),
        extra_class,
    ])
}

fn spinner_legacy_classes(size: SpinnerSize, variant: SpinnerVariant) -> String {
    join_classes(&[
        "spinner",
        spinner_size_class(size),
        spinner_variant_class(variant),
    ])
}

fn loading_overlay_classes(is_background_blurred: bool, extra_class: &str) -> String {
    join_classes(&[
        "loading-overlay",
        loading_overlay_blur_class(is_background_blurred),
        extra_class,
    ])
}

fn spinner_centered_class(is_centered: bool) -> &'static str {
    if is_centered { "spinner-centered" } else { "" }
}

const fn spinner_size_class(size: SpinnerSize) -> &'static str {
    match size {
        SpinnerSize::Small => "spinner-sm",
        SpinnerSize::Medium => "spinner-md",
        SpinnerSize::Large => "spinner-lg",
    }
}

const fn spinner_variant_class(variant: SpinnerVariant) -> &'static str {
    match variant {
        SpinnerVariant::Primary => "spinner-primary",
        SpinnerVariant::Secondary => "spinner-secondary",
        SpinnerVariant::Light => "spinner-light",
        SpinnerVariant::Dark => "spinner-dark",
    }
}

fn loading_overlay_blur_class(is_background_blurred: bool) -> &'static str {
    if is_background_blurred {
        "backdrop-blur-sm"
    } else {
        ""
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

    const EXTRA_CLASS: &str = "custom-spinner";

    #[test]
    fn spinner_size_mapping_preserves_large_size() {
        let size = spinner_size_to_meteorite(SpinnerSize::Large);

        assert_eq!(size, met_core::Size::Lg);
    }

    #[test]
    fn spinner_variant_mapping_preserves_light_as_custom_variant() {
        let variant = spinner_variant_to_meteorite(SpinnerVariant::Light);

        assert_eq!(variant, met_core::Variant::Custom("light".to_string()));
    }

    #[test]
    fn container_classes_include_centering_and_extra_class() {
        let classes = spinner_container_classes(true, EXTRA_CLASS);

        assert_eq!(classes, "spinner-container spinner-centered custom-spinner");
    }

    #[test]
    fn container_classes_omit_empty_optional_classes() {
        let classes = spinner_container_classes(false, "");

        assert_eq!(classes, "spinner-container");
    }

    #[test]
    fn spinner_classes_include_size_and_variant() {
        let classes = spinner_legacy_classes(SpinnerSize::Small, SpinnerVariant::Dark);

        assert_eq!(classes, "spinner spinner-sm spinner-dark");
    }

    #[test]
    fn overlay_classes_include_blur_and_extra_class() {
        let classes = loading_overlay_classes(true, EXTRA_CLASS);

        assert_eq!(classes, "loading-overlay backdrop-blur-sm custom-spinner");
    }

    #[test]
    fn overlay_classes_omit_empty_optional_classes() {
        let classes = loading_overlay_classes(false, "");

        assert_eq!(classes, "loading-overlay");
    }
}
