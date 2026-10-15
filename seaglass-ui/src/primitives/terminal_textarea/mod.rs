#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        reason = "the compatibility adapter distinguishes legacy and Rats textarea types at one boundary"
    )
)]
//! Legacy terminal textarea API backed by Meteorite widgets.

use dioxus::prelude::*;
use met_core::Size as MeteoriteSize;
use met_widgets::Textarea as MeteoriteTextarea;

const DEFAULT_TEXTAREA_ROWS: u32 = 4;

#[derive(PartialEq, Props, Clone)]
pub struct TerminalTextareaProps {
    #[props(optional)]
    pub value: Option<String>,
    #[props(optional)]
    pub placeholder: Option<String>,
    #[props(optional)]
    pub class: Option<String>,
    #[props(default = false)]
    pub is_disabled: bool,
    #[props(default = false)]
    pub is_readonly: bool,
    #[props(default = false)]
    pub is_required: bool,
    #[props(default = DEFAULT_TEXTAREA_ROWS)]
    pub rows: u32,
    #[props(optional)]
    pub oninput: Option<EventHandler<String>>,
    #[props(optional)]
    pub onchange: Option<EventHandler<String>>,
    #[props(optional)]
    pub onfocus: Option<EventHandler<()>>,
    #[props(optional)]
    pub onblur: Option<EventHandler<()>>,
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn TerminalTextarea(props: TerminalTextareaProps) -> Element {
    let class = terminal_textarea_classes(&props);
    let oninput = props.oninput.unwrap_or_else(|| EventHandler::new(|_| {}));
    let onfocus = props.onfocus.unwrap_or_else(|| EventHandler::new(|_| {}));
    let onblur = props.onblur.unwrap_or_else(|| EventHandler::new(|_| {}));

    rsx! {
        div { class: "textarea__container", "data-testid": props.testid.unwrap_or_default(),
            MeteoriteTextarea {
                value: props.value.unwrap_or_default(),
                placeholder: props.placeholder.unwrap_or_default(),
                class,
                disabled: props.is_disabled,
                readonly: props.is_readonly,
                required: props.is_required,
                rows: props.rows,
                size: MeteoriteSize::Md,
                oninput,
                onchange: props.onchange,
                onfocus,
                onblur,
            }
        }
    }
}

fn terminal_textarea_classes(props: &TerminalTextareaProps) -> String {
    join_classes(&[
        "textarea",
        if props.is_disabled {
            "textarea--disabled"
        } else {
            ""
        },
        if props.is_readonly {
            "textarea--readonly"
        } else {
            ""
        },
        if props.is_required {
            "textarea--required"
        } else {
            ""
        },
        props.class.as_deref().unwrap_or_default(),
    ])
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
    fn default_row_count_is_positive() {
        assert!(DEFAULT_TEXTAREA_ROWS > 0);
    }
}
