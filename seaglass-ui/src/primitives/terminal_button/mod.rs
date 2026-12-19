#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        reason = "the compatibility adapter distinguishes legacy and Rats button types at one translation boundary"
    )
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "the adapter exhaustively translates frozen compatibility enums and keeps one uniform mapping boundary for allocated variants"
    )
)]
//! Legacy terminal button API backed by Meteorite widgets.

use dioxus::prelude::*;
use met_core::{Size as MeteoriteSize, Variant as MeteoriteVariant};
use met_widgets::Button as MeteoriteButton;

/// Closed terminal button palette mapped to Meteorite variants.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Success,
    Error,
    Warning,
    Default,
    Icon,
    Ghost,
    Link,
}

/// Closed terminal button scales mapped to Meteorite sizes.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Small,
    Medium,
    Large,
}

#[derive(Props, Clone, PartialEq)]
pub struct TerminalButtonProps {
    #[props(default = ButtonVariant::Secondary)]
    pub variant: ButtonVariant,
    #[props(default = ButtonSize::Medium)]
    pub scale: ButtonSize,
    #[props(default = false)]
    pub is_disabled: bool,
    #[props(default = false)]
    pub is_loading: bool,
    #[props(default = false)]
    pub is_full_width: bool,
    pub icon_left: Option<&'static str>,
    pub icon_right: Option<&'static str>,
    pub onclick: Option<EventHandler<MouseEvent>>,
    pub children: Element,
    #[props(default = String::new())]
    pub class: String,
    #[props(default = String::new())]
    pub aria_label: String,
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn TerminalButton(props: TerminalButtonProps) -> Element {
    use crate::components::spinners::Spinner;

    let variant = button_variant_to_meteorite(props.variant);
    let size = button_size_to_meteorite(props.scale);
    let class = terminal_button_classes(
        props.variant,
        props.scale,
        props.is_full_width,
        &props.class,
    );
    let aria_label = non_empty_label(&props.aria_label).map(str::to_string);
    let spinner_size = spinner_size(props.scale);
    let spinner_variant = spinner_variant(props.variant);

    rsx! {
        MeteoriteButton {
            variant,
            size,
            disabled: props.is_disabled || props.is_loading,
            loading: false,
            full_width: props.is_full_width,
            class,
            testid: props.testid,
            aria_label,
            onclick: props.onclick,
            div { class: "btn__content",
                if props.is_loading {
                    Spinner {
                        scale: spinner_size,
                        variant: spinner_variant,
                        class: "btn__spinner"
                    }
                }
                if let Some(icon) = &props.icon_left {
                    if !props.is_loading {
                        span { class: "btn__icon-left", "aria-hidden": "true", {*icon} }
                    }
                }
                span { class: "btn__text", {props.children} }
                if let Some(icon) = &props.icon_right {
                    if !props.is_loading {
                        span { class: "btn__icon-right", "aria-hidden": "true", {*icon} }
                    }
                }
            }
        }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct TerminalButtonGroupProps {
    pub children: Element,
    #[props(default = String::new())]
    pub class: String,
}

#[component]
pub fn TerminalButtonGroup(props: TerminalButtonGroupProps) -> Element {
    rsx! {
        div { class: "btn-group {props.class}", role: "group", {props.children} }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct TerminalIconButtonProps {
    pub icon: &'static str,
    #[props(default = ButtonVariant::Secondary)]
    pub variant: ButtonVariant,
    #[props(default = ButtonSize::Medium)]
    pub scale: ButtonSize,
    #[props(default = false)]
    pub is_disabled: bool,
    #[props(default = String::new())]
    pub tooltip: String,
    pub onclick: Option<EventHandler<MouseEvent>>,
    #[props(default = String::new())]
    pub class: String,
}

#[component]
pub fn TerminalIconButton(props: TerminalIconButtonProps) -> Element {
    let aria_label = if props.tooltip.is_empty() {
        "Icon button".to_string()
    } else {
        props.tooltip
    };
    let class = join_classes(&["btn--icon", &props.class]);

    rsx! {
        TerminalButton {
            variant: ButtonVariant::Icon,
            scale: props.scale,
            is_disabled: props.is_disabled,
            onclick: props.onclick,
            class,
            aria_label,
            span { class: "btn__icon", "aria-hidden": "true", {props.icon} }
        }
    }
}

fn button_variant_to_meteorite(variant: ButtonVariant) -> MeteoriteVariant {
    match variant {
        ButtonVariant::Primary => MeteoriteVariant::Primary,
        ButtonVariant::Secondary => MeteoriteVariant::Secondary,
        ButtonVariant::Success => MeteoriteVariant::Success,
        ButtonVariant::Error => MeteoriteVariant::Danger,
        ButtonVariant::Warning => MeteoriteVariant::Warning,
        ButtonVariant::Default => MeteoriteVariant::Default,
        ButtonVariant::Icon => MeteoriteVariant::Custom("icon".to_string()),
        ButtonVariant::Ghost => MeteoriteVariant::Ghost,
        ButtonVariant::Link => MeteoriteVariant::Custom("link".to_string()),
    }
}

fn button_size_to_meteorite(size: ButtonSize) -> MeteoriteSize {
    match size {
        ButtonSize::Small => MeteoriteSize::Sm,
        ButtonSize::Medium => MeteoriteSize::Md,
        ButtonSize::Large => MeteoriteSize::Lg,
    }
}

fn terminal_button_classes(
    variant: ButtonVariant,
    size: ButtonSize,
    is_full_width: bool,
    extra_class: &str,
) -> String {
    join_classes(&[
        "btn",
        button_variant_class(variant),
        button_size_class(size),
        if is_full_width { "btn--full-width" } else { "" },
        extra_class,
    ])
}

fn button_variant_class(variant: ButtonVariant) -> &'static str {
    match variant {
        ButtonVariant::Primary => "btn-primary",
        ButtonVariant::Secondary => "btn-secondary",
        ButtonVariant::Success => "btn-success",
        ButtonVariant::Error => "btn-error",
        ButtonVariant::Warning => "btn-warning",
        ButtonVariant::Default => "btn-default",
        ButtonVariant::Icon => "btn-icon",
        ButtonVariant::Ghost => "btn-ghost",
        ButtonVariant::Link => "btn-text",
    }
}

fn button_size_class(size: ButtonSize) -> &'static str {
    match size {
        ButtonSize::Small => "btn-sm",
        ButtonSize::Medium => "",
        ButtonSize::Large => "btn-lg",
    }
}

fn spinner_size(size: ButtonSize) -> crate::components::spinners::SpinnerSize {
    match size {
        ButtonSize::Small | ButtonSize::Medium => crate::components::spinners::SpinnerSize::Small,
        ButtonSize::Large => crate::components::spinners::SpinnerSize::Medium,
    }
}

fn spinner_variant(variant: ButtonVariant) -> crate::components::spinners::SpinnerVariant {
    if variant == ButtonVariant::Primary {
        crate::components::spinners::SpinnerVariant::Light
    } else {
        crate::components::spinners::SpinnerVariant::Primary
    }
}

fn non_empty_label(label: &str) -> Option<&str> {
    if label.is_empty() { None } else { Some(label) }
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

    #[test]
    fn ghost_variant_maps_to_meteorite_and_legacy_class() {
        assert_eq!(
            button_variant_to_meteorite(ButtonVariant::Ghost),
            MeteoriteVariant::Ghost
        );
        assert_eq!(button_variant_class(ButtonVariant::Ghost), "btn-ghost");
    }

    #[test]
    fn empty_accessible_label_remains_absent() {
        assert_eq!(non_empty_label(""), None);
    }

    #[test]
    fn full_width_classes_preserve_consumer_class() {
        assert_eq!(
            terminal_button_classes(ButtonVariant::Primary, ButtonSize::Large, true, "consumer"),
            "btn btn-primary btn-lg btn--full-width consumer"
        );
    }
}
