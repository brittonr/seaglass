//! Compatibility card API backed by Meteorite widgets.

use dioxus::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardVariant {
    Default,
    Primary,
    Secondary,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardPadding {
    None,
    Small,
    Medium,
    Large,
}

#[derive(Props, Clone, PartialEq)]
pub struct CardProps {
    /// Card content
    pub children: Element,

    /// Card variant for different styling
    #[props(default = CardVariant::Default)]
    pub variant: CardVariant,

    /// Whether to show a shadow
    #[props(default = true)]
    pub has_shadow: bool,

    /// Padding size
    #[props(default = CardPadding::Medium)]
    pub padding: CardPadding,

    /// Whether the card is hoverable (shows hover effects)
    #[props(default = false)]
    pub is_hoverable: bool,

    /// Whether the card is clickable
    #[props(default = false)]
    pub is_clickable: bool,

    /// Click handler
    pub onclick: Option<EventHandler<MouseEvent>>,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Test ID for E2E test selectors
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Card(props: CardProps) -> Element {
    let variant = card_variant_to_meteorite(props.variant);
    let padding = card_padding_to_meteorite(props.padding);
    let hoverable = props.is_hoverable || props.is_clickable;
    let class = card_legacy_classes(props.variant, props.padding, hoverable, &props.class);
    let _has_shadow = props.has_shadow;

    rsx! {
        met_widgets::Card {
            variant,
            padding,
            hoverable,
            onclick: props.onclick,
            class,
            testid: props.testid,
            {props.children}
        }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct CardHeaderProps {
    /// Header content
    pub children: Element,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,
}

#[component]
pub fn CardHeader(props: CardHeaderProps) -> Element {
    let class = card_section_classes("card__header", &props.class);

    rsx! {
        met_widgets::CardHeader { class, {props.children} }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct CardBodyProps {
    /// Body content
    pub children: Element,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,
}

#[component]
pub fn CardBody(props: CardBodyProps) -> Element {
    let class = card_section_classes("card__body", &props.class);

    rsx! {
        met_widgets::CardBody { class, {props.children} }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct CardFooterProps {
    /// Footer content
    pub children: Element,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,
}

#[component]
pub fn CardFooter(props: CardFooterProps) -> Element {
    let class = card_section_classes("card__footer", &props.class);

    rsx! {
        met_widgets::CardFooter { class, {props.children} }
    }
}

const fn card_variant_to_meteorite(variant: CardVariant) -> met_core::Variant {
    match variant {
        CardVariant::Default => met_core::Variant::Default,
        CardVariant::Primary => met_core::Variant::Primary,
        CardVariant::Secondary => met_core::Variant::Secondary,
        CardVariant::Success => met_core::Variant::Success,
        CardVariant::Warning => met_core::Variant::Warning,
        CardVariant::Error => met_core::Variant::Danger,
    }
}

const fn card_padding_to_meteorite(padding: CardPadding) -> met_core::Size {
    match padding {
        CardPadding::None => met_core::Size::Xs,
        CardPadding::Small => met_core::Size::Sm,
        CardPadding::Medium => met_core::Size::Md,
        CardPadding::Large => met_core::Size::Lg,
    }
}

fn card_legacy_classes(
    variant: CardVariant,
    padding: CardPadding,
    hoverable: bool,
    extra_class: &str,
) -> String {
    join_classes(&[
        "card",
        card_variant_class(variant),
        card_padding_class(padding),
        card_hover_class(hoverable),
        extra_class,
    ])
}

fn card_section_classes(base_class: &'static str, extra_class: &str) -> String {
    join_classes(&[base_class, extra_class])
}

const fn card_variant_class(variant: CardVariant) -> &'static str {
    match variant {
        CardVariant::Default => "",
        CardVariant::Primary => "border--primary",
        CardVariant::Secondary => "border--secondary",
        CardVariant::Success => "border--success",
        CardVariant::Warning => "border--warning",
        CardVariant::Error => "border--error",
    }
}

const fn card_padding_class(padding: CardPadding) -> &'static str {
    match padding {
        CardPadding::None => "",
        CardPadding::Small => "card--padding-sm",
        CardPadding::Medium => "card--padding-md",
        CardPadding::Large => "card--padding-lg",
    }
}

fn card_hover_class(hoverable: bool) -> &'static str {
    if hoverable { "cursor--pointer" } else { "" }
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

    const EXTRA_CLASS: &str = "custom-card";

    #[test]
    fn card_variant_mapping_preserves_error_as_danger() {
        let variant = card_variant_to_meteorite(CardVariant::Error);

        assert_eq!(variant, met_core::Variant::Danger);
    }

    #[test]
    fn card_padding_mapping_preserves_large_size() {
        let padding = card_padding_to_meteorite(CardPadding::Large);

        assert_eq!(padding, met_core::Size::Lg);
    }

    #[test]
    fn legacy_classes_include_variant_padding_hover_and_extra_class() {
        let classes =
            card_legacy_classes(CardVariant::Primary, CardPadding::Large, true, EXTRA_CLASS);

        assert_eq!(
            classes,
            "card border--primary card--padding-lg cursor--pointer custom-card"
        );
    }

    #[test]
    fn legacy_classes_omit_empty_optional_classes() {
        let classes = card_legacy_classes(CardVariant::Default, CardPadding::None, false, "");

        assert_eq!(classes, "card");
    }

    #[test]
    fn section_classes_append_extra_class() {
        let classes = card_section_classes("card__header", EXTRA_CLASS);

        assert_eq!(classes, "card__header custom-card");
    }

    #[test]
    fn section_classes_omit_empty_extra_class() {
        let classes = card_section_classes("card__body", "");

        assert_eq!(classes, "card__body");
    }
}
