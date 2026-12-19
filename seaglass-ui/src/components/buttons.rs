//! Compatibility button API backed by Meteorite widgets.

use dioxus::prelude::*;

/// Fixed compatibility color palette for the Meteorite button adapter.
///
/// A new color requires reviewing every variant and legacy CSS mapping.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Success,
    Error,
    Warning,
}

/// Fixed compatibility scale palette for the Meteorite button adapter.
///
/// A new scale requires reviewing every size and legacy CSS mapping.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Small,
    Medium,
    Large,
}

#[derive(Props, Clone, PartialEq)]
pub struct ButtonProps {
    /// The button variant (color scheme)
    #[props(default = ButtonVariant::Secondary)]
    pub variant: ButtonVariant,

    /// The button visual scale
    #[props(default = ButtonSize::Medium)]
    pub scale: ButtonSize,

    /// Whether the button is disabled
    #[props(default = false)]
    pub is_disabled: bool,

    /// Whether the button is in loading state
    #[props(default = false)]
    pub is_loading: bool,

    /// Whether the button should take full width
    #[props(default = false)]
    pub is_full_width: bool,

    /// Icon to show before text
    pub icon_left: Option<&'static str>,

    /// Icon to show after text
    pub icon_right: Option<&'static str>,

    /// Click handler
    pub onclick: Option<EventHandler<MouseEvent>>,

    /// Button content
    pub children: Element,

    /// Additional CSS classes
    #[props(default = "")]
    pub class: &'static str,

    /// Test ID for E2E test selectors
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Button(props: ButtonProps) -> Element {
    let variant = button_variant_to_meteorite(props.variant);
    let size = button_size_to_meteorite(props.scale);
    let state = ButtonState {
        is_disabled: props.is_disabled,
        is_loading: props.is_loading,
        is_full_width: props.is_full_width,
    };
    let is_disabled = button_disabled(state);
    let class = button_legacy_classes(props.variant, props.scale, state, props.class);

    rsx! {
        met_widgets::Button {
            variant,
            size,
            disabled: is_disabled,
            loading: false,
            full_width: props.is_full_width,
            onclick: props.onclick,
            class,
            testid: props.testid,
            div {
                class: "flex stack--items-center stack--justify-center stack--spacing-sm",
                if props.is_loading {
                    div { class: "spinner" }
                }
                if let Some(icon) = &props.icon_left {
                    if !props.is_loading {
                        span { class: "text--primary", {*icon} }
                    }
                }
                span { class: "text--primary", {props.children} }
                if let Some(icon) = &props.icon_right {
                    if !props.is_loading {
                        span { class: "text--primary", {*icon} }
                    }
                }
            }
        }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct ButtonGroupProps {
    /// The buttons in the group
    pub children: Element,

    /// Additional CSS classes
    #[props(default = "")]
    pub class: &'static str,
}

#[component]
pub fn ButtonGroup(props: ButtonGroupProps) -> Element {
    let class = join_classes(&["btn-group", props.class]);

    rsx! {
        div {
            class: "{class}",
            {props.children}
        }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct IconButtonProps {
    /// The icon to display
    pub icon: &'static str,

    /// The button variant (color scheme)
    #[props(default = ButtonVariant::Secondary)]
    pub variant: ButtonVariant,

    /// The button visual scale
    #[props(default = ButtonSize::Medium)]
    pub scale: ButtonSize,

    /// Whether the button is disabled
    #[props(default = false)]
    pub is_disabled: bool,

    /// Tooltip text
    pub tooltip: Option<&'static str>,

    /// Click handler
    pub onclick: Option<EventHandler<MouseEvent>>,

    /// Additional CSS classes
    #[props(default = "")]
    pub class: &'static str,

    /// Test ID for E2E test selectors
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn IconButton(props: IconButtonProps) -> Element {
    let button_content = rsx! {
        Button {
            variant: props.variant,
            scale: props.scale,
            is_disabled: props.is_disabled,
            onclick: props.onclick,
            class: "cursor--pointer",
            testid: props.testid,
            span {
                class: "text--primary",
                {props.icon}
            }
        }
    };

    if let Some(tooltip) = &props.tooltip {
        rsx! {
            div {
                class: "tooltip",
                {button_content}
                span {
                    class: "text--primary",
                    {*tooltip}
                }
            }
        }
    } else {
        button_content
    }
}

const fn button_variant_to_meteorite(variant: ButtonVariant) -> met_core::Variant {
    match variant {
        ButtonVariant::Primary => met_core::Variant::Primary,
        ButtonVariant::Secondary => met_core::Variant::Secondary,
        ButtonVariant::Success => met_core::Variant::Success,
        ButtonVariant::Error => met_core::Variant::Danger,
        ButtonVariant::Warning => met_core::Variant::Warning,
    }
}

const fn button_size_to_meteorite(size: ButtonSize) -> met_core::Size {
    match size {
        ButtonSize::Small => met_core::Size::Sm,
        ButtonSize::Medium => met_core::Size::Md,
        ButtonSize::Large => met_core::Size::Lg,
    }
}

#[derive(Clone, Copy)]
struct ButtonState {
    is_disabled: bool,
    is_loading: bool,
    is_full_width: bool,
}

fn button_disabled(state: ButtonState) -> bool {
    state.is_disabled || state.is_loading
}

fn button_legacy_classes(
    variant: ButtonVariant,
    size: ButtonSize,
    state: ButtonState,
    extra_class: &str,
) -> String {
    join_classes(&[
        "btn",
        button_variant_class(variant),
        button_size_class(size),
        button_width_class(state.is_full_width),
        button_loading_class(state.is_loading),
        extra_class,
    ])
}

const fn button_variant_class(variant: ButtonVariant) -> &'static str {
    match variant {
        ButtonVariant::Primary => "btn-primary",
        ButtonVariant::Secondary => "btn-secondary",
        ButtonVariant::Success => "btn-success",
        ButtonVariant::Error => "btn-error",
        ButtonVariant::Warning => "btn-warning",
    }
}

const fn button_size_class(size: ButtonSize) -> &'static str {
    match size {
        ButtonSize::Small => "btn-sm",
        ButtonSize::Medium => "",
        ButtonSize::Large => "btn-lg",
    }
}

fn button_width_class(is_full_width: bool) -> &'static str {
    if is_full_width { "btn--full-width" } else { "" }
}

fn button_loading_class(is_loading: bool) -> &'static str {
    if is_loading { "cursor--wait" } else { "" }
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
mod tests;
