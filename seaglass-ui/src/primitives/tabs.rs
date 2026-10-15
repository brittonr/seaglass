#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        reason = "the compatibility adapter imports concrete Rats tab parts and keeps established names required by the legacy composite API"
    )
)]
//! Legacy terminal tabs API backed by Meteorite widgets.

use dioxus::prelude::*;
use met_widgets::tabs::{TabContent, TabList, TabTrigger, Tabs as MeteoriteTabs};

#[derive(PartialEq, Props, Clone)]
pub struct TerminalTabsProps {
    pub tabs: Vec<TabItem>,
    pub active_tab: Signal<String>,
    #[props(optional)]
    pub is_vertical: Option<bool>,
    #[props(optional)]
    pub on_tab_change: Option<EventHandler<String>>,
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[derive(Clone, PartialEq)]
pub struct TabItem {
    pub id: String,
    pub label: String,
    pub icon: Option<String>,
    pub content: Element,
    pub is_disabled: Option<bool>,
}

#[component]
pub fn TerminalTabs(props: TerminalTabsProps) -> Element {
    let is_vertical = props.is_vertical.unwrap_or(false);
    let active_for_projection = props.active_tab;
    let mut active_for_callback = props.active_tab;
    let value = use_memo(move || Some(active_for_projection.read().clone()));
    let disabled = use_memo(|| false);

    rsx! {
        div { "data-testid": props.testid.unwrap_or_default(),
            MeteoriteTabs {
                value,
                disabled,
                class: if is_vertical { "tabs tabs--vertical" } else { "tabs tabs--horizontal" },
                on_value_change: move |value: String| {
                    active_for_callback.set(value.clone());
                    if let Some(handler) = &props.on_tab_change {
                        handler.call(value);
                    }
                },
                TabList {
                    class: "tabs__list",
                    for (index, tab) in props.tabs.iter().enumerate() {
                        TabTrigger {
                            value: tab.id.clone(),
                            index,
                            disabled: tab.is_disabled.unwrap_or(false),
                            class: "tabs__trigger",
                            div { class: "tabs__trigger-content",
                                if let Some(icon) = &tab.icon {
                                    span { class: "tabs__icon", {icon.clone()} }
                                }
                                span { class: "tabs__label", {tab.label.clone()} }
                            }
                        }
                    }
                }
                for (index, tab) in props.tabs.iter().enumerate() {
                    TabContent {
                        value: tab.id.clone(),
                        index,
                        class: "tabs__panel",
                        {tab.content.clone()}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_state_defaults_to_false() {
        let tab = TabItem {
            id: "overview".to_string(),
            label: "Overview".to_string(),
            icon: None,
            content: rsx! {},
            is_disabled: None,
        };

        assert!(!tab.is_disabled.unwrap_or(false));
    }
}
