#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        reason = "the compatibility adapter keeps the established terminal API while it maps values through explicit Rats owner aliases"
    )
)]
//! Legacy terminal accordion API backed by Meteorite widgets.

use dioxus::prelude::*;
use met_widgets::{Accordion as MeteoriteAccordion, AccordionSection};

#[derive(PartialEq, Props, Clone)]
pub struct TerminalAccordionProps {
    pub items: Vec<AccordionItemData>,
    #[props(optional)]
    pub is_multi_open_allowed: Option<bool>,
    #[props(optional)]
    pub default_open: Option<Vec<String>>,
    #[props(optional)]
    pub is_collapsible: Option<bool>,
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[derive(Clone, PartialEq)]
pub struct AccordionItemData {
    pub id: String,
    pub title: String,
    pub content: Element,
    pub icon: Option<String>,
    pub disabled: Option<bool>,
}

#[component]
pub fn TerminalAccordion(props: TerminalAccordionProps) -> Element {
    let items = props
        .items
        .into_iter()
        .map(accordion_item_to_meteorite)
        .collect();

    rsx! {
        div {
            "data-testid": props.testid.unwrap_or_default(),
            MeteoriteAccordion {
                items,
                allow_multiple: props.is_multi_open_allowed.unwrap_or(false),
                default_open: props.default_open.unwrap_or_default(),
                collapsible: props.is_collapsible.unwrap_or(true),
                class: "accordion",
            }
        }
    }
}

fn accordion_item_to_meteorite(item: AccordionItemData) -> AccordionSection {
    let mut section = AccordionSection::new(item.id, item.title, item.content);
    if let Some(icon) = item.icon {
        section = section.icon(icon);
    }
    if item.disabled.unwrap_or(false) {
        section = section.disabled();
    }
    section
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_mapping_preserves_identity_and_disabled_state() {
        let mapped = accordion_item_to_meteorite(AccordionItemData {
            id: "source".to_string(),
            title: "Source".to_string(),
            content: rsx! { span { "Content" } },
            icon: Some("S".to_string()),
            disabled: Some(true),
        });

        assert_eq!(mapped.id, "source");
        assert_eq!(mapped.title, "Source");
        assert_eq!(mapped.icon, Some("S".to_string()));
        assert!(mapped.disabled);
    }

    #[test]
    fn item_mapping_defaults_optional_state() {
        let mapped = accordion_item_to_meteorite(AccordionItemData {
            id: "empty".to_string(),
            title: "Empty".to_string(),
            content: rsx! {},
            icon: None,
            disabled: None,
        });

        assert_eq!(mapped.icon, None);
        assert!(!mapped.disabled);
    }
}
