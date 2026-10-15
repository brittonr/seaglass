#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        reason = "the compatibility adapter uses explicit owner aliases and established prop names to distinguish legacy and Rats dialog types"
    )
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "the adapter exhaustively translates the frozen compatibility enum and keeps one uniform non-const mapping boundary"
    )
)]
//! Legacy terminal dialog API backed by Meteorite overlays.

use dioxus::prelude::*;
use met_core::{Size as MeteoriteSize, Variant as MeteoriteVariant};
use met_overlay::dialog::{
    Dialog as MeteoriteDialog, DialogContent, DialogDescription, DialogTitle,
};
use met_widgets::Button as MeteoriteButton;

#[derive(PartialEq, Props, Clone)]
pub struct TerminalDialogProps {
    pub is_open: Signal<bool>,
    pub title: String,
    #[props(optional)]
    pub description: Option<String>,
    pub children: Element,
    #[props(optional)]
    pub footer: Option<Element>,
    #[props(optional)]
    pub scale: Option<DialogSize>,
    #[props(optional)]
    pub has_close_button: Option<bool>,
    #[props(optional)]
    pub on_close: Option<EventHandler>,
    #[props(default)]
    pub testid: Option<&'static str>,
    #[props(default = "")]
    pub overlay_class: &'static str,
    #[props(default = "")]
    pub content_class: &'static str,
    #[props(default = "")]
    pub header_class: &'static str,
    #[props(default = "")]
    pub title_class: &'static str,
    #[props(default = "")]
    pub close_class: &'static str,
    #[props(default = "")]
    pub body_class: &'static str,
    #[props(default = "")]
    pub footer_class: &'static str,
}

#[derive(Clone, Copy, PartialEq)]
pub enum DialogSize {
    Small,
    Medium,
    Large,
    ExtraLarge,
    Full,
}

impl DialogSize {
    fn class(self) -> &'static str {
        match self {
            Self::Small => "dialog--small",
            Self::Medium => "dialog--medium",
            Self::Large => "dialog--large",
            Self::ExtraLarge => "dialog--xl",
            Self::Full => "dialog--full",
        }
    }
}

#[component]
pub fn TerminalDialog(props: TerminalDialogProps) -> Element {
    let scale_class = props.scale.unwrap_or(DialogSize::Medium).class();
    let has_close_button = props.has_close_button.unwrap_or(true);
    let overlay_class = dialog_overlay_class(props.overlay_class);
    let content_class = dialog_content_class(scale_class, props.content_class);
    let header_class = dialog_section_class("dialog__header", props.header_class);
    let title_class = dialog_section_class("dialog__title", props.title_class);
    let close_class = dialog_section_class("dialog__close", props.close_class);
    let body_class = dialog_section_class("dialog__body", props.body_class);
    let footer_class = dialog_section_class("dialog__footer", props.footer_class);
    let open_for_projection = props.is_open;
    let mut open_for_root_callback = props.is_open;
    let mut open_for_overlay_callback = props.is_open;
    let mut open_for_close_callback = props.is_open;
    let open = use_memo(move || Some(*open_for_projection.read()));
    let root_on_close = props.on_close;
    let overlay_on_close = props.on_close;
    let close_on_close = props.on_close;

    rsx! {
        MeteoriteDialog {
            open,
            class: "dialog",
            on_open_change: move |value: bool| {
                open_for_root_callback.set(value);
                if !value {
                    if let Some(handler) = &root_on_close {
                        handler.call(());
                    }
                }
            },
            div {
                class: "{overlay_class}",
                onclick: move |_| {
                    open_for_overlay_callback.set(false);
                    if let Some(handler) = &overlay_on_close {
                        handler.call(());
                    }
                },
            }
            DialogContent {
                class: "{content_class}",
                "data-testid": props.testid.unwrap_or_default(),
                div { class: "{header_class}",
                    DialogTitle { class: "{title_class}", {props.title.clone()} }
                    if has_close_button {
                        MeteoriteButton {
                            variant: MeteoriteVariant::Ghost,
                            size: MeteoriteSize::Sm,
                            class: close_class.clone(),
                            aria_label: "Close dialog".to_string(),
                            onclick: move |_| {
                                open_for_close_callback.set(false);
                                if let Some(handler) = &close_on_close {
                                    handler.call(());
                                }
                            },
                            "×"
                        }
                    }
                }
                if let Some(description) = &props.description {
                    DialogDescription { class: "dialog__description", {description.clone()} }
                }
                div { class: "{body_class}", {props.children.clone()} }
                if let Some(footer) = &props.footer {
                    div { class: "{footer_class}", {footer.clone()} }
                }
            }
        }
    }
}

fn dialog_overlay_class(extra_class: &str) -> String {
    dialog_section_class("dialog__overlay", extra_class)
}

fn dialog_content_class(scale_class: &str, extra_class: &str) -> String {
    join_classes(&["dialog__content", scale_class, extra_class])
}

fn dialog_section_class(base_class: &str, extra_class: &str) -> String {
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

    const EXTRA_CLASS: &str = "modal-dialog";

    #[test]
    fn content_class_preserves_scale_and_extra_hook() {
        let class = dialog_content_class(DialogSize::Large.class(), EXTRA_CLASS);

        assert_eq!(class, "dialog__content dialog--large modal-dialog");
    }

    #[test]
    fn section_class_omits_empty_extra_hook() {
        let class = dialog_section_class("dialog__footer", "");

        assert_eq!(class, "dialog__footer");
    }
}
