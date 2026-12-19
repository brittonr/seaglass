//! Compatibility alert API backed by Meteorite widgets.

use dioxus::prelude::*;

const ALERT_ICON_CLASS: &str = "alert-icon";
const ALERT_CONTENT_CLASS: &str = "alert-content";
const ALERT_TITLE_CLASS: &str = "alert-title";
const ALERT_BODY_CLASS: &str = "alert-description";
const ALERT_DISMISS_CLASS: &str = "alert-dismiss";

/// Fixed alert severity palette for the Meteorite alert adapter.
///
/// A new severity requires reviewing both widget and legacy CSS mappings.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertVariant {
    Success,
    Error,
    Warning,
    Info,
}

#[derive(Props, Clone, PartialEq)]
pub struct AlertProps {
    /// Alert content
    pub children: Element,

    /// Alert variant
    pub variant: AlertVariant,

    /// Alert title
    pub title: Option<String>,

    /// Whether the alert can be dismissed
    #[props(default = false)]
    pub is_dismissible: bool,

    /// Dismiss handler
    pub ondismiss: Option<EventHandler<()>>,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Test ID for E2E test selectors
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Alert(props: AlertProps) -> Element {
    let variant = to_meteorite(props.variant);
    let class = legacy_classes(props.variant, &props.class);

    rsx! {
        met_widgets::Alert {
            variant,
            title: props.title,
            dismissible: props.is_dismissible,
            ondismiss: props.ondismiss,
            class,
            icon_class: ALERT_ICON_CLASS.to_string(),
            content_class: ALERT_CONTENT_CLASS.to_string(),
            title_class: ALERT_TITLE_CLASS.to_string(),
            body_class: ALERT_BODY_CLASS.to_string(),
            dismiss_class: ALERT_DISMISS_CLASS.to_string(),
            testid: props.testid,
            {props.children}
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "custom alert variants allocate owned Meteorite labels through non-const string APIs"
    )
)]
fn to_meteorite(variant: AlertVariant) -> met_core::Variant {
    match variant {
        AlertVariant::Success => met_core::Variant::Success,
        AlertVariant::Error => met_core::Variant::Danger,
        AlertVariant::Warning => met_core::Variant::Warning,
        AlertVariant::Info => met_core::Variant::Custom("info".to_string()),
    }
}

fn legacy_classes(variant: AlertVariant, extra_class: &str) -> String {
    join_classes(&["alert", variant_class(variant), extra_class])
}

const fn variant_class(variant: AlertVariant) -> &'static str {
    match variant {
        AlertVariant::Success => "alert-success",
        AlertVariant::Error => "alert-error",
        AlertVariant::Warning => "alert-warning",
        AlertVariant::Info => "alert-info",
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

    const EXTRA_CLASS: &str = "custom-alert";

    #[test]
    fn variant_mapping_preserves_error_as_danger() {
        let variant = to_meteorite(AlertVariant::Error);

        assert_eq!(variant, met_core::Variant::Danger);
    }

    #[test]
    fn variant_mapping_preserves_info_as_custom_variant() {
        let variant = to_meteorite(AlertVariant::Info);

        assert_eq!(variant, met_core::Variant::Custom("info".to_string()));
    }

    #[test]
    fn legacy_classes_include_variant_and_extra_class() {
        let classes = legacy_classes(AlertVariant::Warning, EXTRA_CLASS);

        assert_eq!(classes, "alert alert-warning custom-alert");
    }

    #[test]
    fn legacy_classes_preserve_variant_without_extra_class() {
        let classes = legacy_classes(AlertVariant::Success, "");

        assert_eq!(classes, "alert alert-success");
    }
}
