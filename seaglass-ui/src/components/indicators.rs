//! Compatibility status badge API backed by Meteorite widgets.

use dioxus::prelude::*;

const STATUS_ICON_CLASS: &str = "status-icon";
const STATUS_TEXT_CLASS: &str = "status-text";

/// Closed status palette with explicit icon and widget mappings.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusVariant {
    Idle,
    Processing,
    Success,
    Error,
    Warning,
    Cached,
}

#[derive(Props, Clone, PartialEq)]
pub struct StatusBadgeProps {
    /// The status variant
    pub variant: StatusVariant,

    /// Optional custom text (defaults to variant name)
    #[props(default = String::new())]
    pub text: String,

    /// Whether to show an animated indicator
    #[props(default = false)]
    pub is_animated: bool,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn StatusBadge(props: StatusBadgeProps) -> Element {
    let variant = variant_to_meteorite(props.variant);
    let class = legacy_classes(props.variant, props.is_animated, &props.class);

    rsx! {
        met_widgets::status_badge::StatusBadge {
            variant,
            text: props.text,
            animated: props.is_animated,
            class,
            icon_class: STATUS_ICON_CLASS.to_string(),
            text_class: STATUS_TEXT_CLASS.to_string(),
            testid: props.testid,
        }
    }
}

const fn variant_to_meteorite(
    variant: StatusVariant,
) -> met_widgets::status_badge::StatusVariant {
    match variant {
        StatusVariant::Idle => met_widgets::status_badge::StatusVariant::Idle,
        StatusVariant::Processing => met_widgets::status_badge::StatusVariant::Processing,
        StatusVariant::Success => met_widgets::status_badge::StatusVariant::Success,
        StatusVariant::Error => met_widgets::status_badge::StatusVariant::Error,
        StatusVariant::Warning => met_widgets::status_badge::StatusVariant::Warning,
        StatusVariant::Cached => met_widgets::status_badge::StatusVariant::Cached,
    }
}

fn legacy_classes(variant: StatusVariant, is_animated: bool, extra_class: &str) -> String {
    join_classes(&[
        "status-badge",
        variant_class(variant),
        animated_class(variant, is_animated),
        extra_class,
    ])
}

const fn variant_class(variant: StatusVariant) -> &'static str {
    match variant {
        StatusVariant::Idle => "status-idle",
        StatusVariant::Processing => "status-processing",
        StatusVariant::Success => "status-success",
        StatusVariant::Error => "status-error",
        StatusVariant::Warning => "status-warning",
        StatusVariant::Cached => "status-cached",
    }
}

const fn animated_class(variant: StatusVariant, is_animated: bool) -> &'static str {
    if !is_animated {
        return "";
    }

    match variant {
        StatusVariant::Processing => "status-animated",
        _ => "",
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

    const EXTRA_CLASS: &str = "custom-status";

    #[test]
    fn variant_mapping_preserves_cached() {
        let variant = variant_to_meteorite(StatusVariant::Cached);

        assert_eq!(variant, met_widgets::status_badge::StatusVariant::Cached);
    }

    #[test]
    fn legacy_classes_include_processing_animation_and_extra_class() {
        let classes = legacy_classes(StatusVariant::Processing, true, EXTRA_CLASS);

        assert_eq!(
            classes,
            "status-badge status-processing status-animated custom-status"
        );
    }

    #[test]
    fn legacy_classes_omit_animation_for_non_processing_status() {
        let classes = legacy_classes(StatusVariant::Success, true, "");

        assert_eq!(classes, "status-badge status-success");
    }
}
