//! Tabbed and standalone docking zone content widgets.

use dioxus::prelude::*;
use crate::traits::{DockingService, PanelContentFactory, PanelContentFactoryExt};

/// Properties for zone with content component
#[derive(Props, Clone, PartialEq)]
pub struct ZoneWithContentProps<S, F>
where
    S: DockingService + PartialEq + Clone + 'static,
    F: PanelContentFactory + PartialEq + Clone + 'static,
{
    /// Zone ID
    pub zone_id: String,

    /// Zone data
    pub zone: docking_layout::DockZone,

    /// Panel configurations
    pub panel_configs: std::collections::HashMap<String, docking_layout::panels::PanelConfig>,

    /// Docking service
    pub docking_service: S,

    /// Panel content factory
    pub panel_factory: F,

    /// Whether this zone is being hovered
    #[props(default = false)]
    pub is_hovered: bool,

    /// Whether a split resize is in progress (blocks panel drag initiation)
    #[props(default = false)]
    pub is_resizing: bool,

    /// Additional CSS class for content
    #[props(default = String::new())]
    pub content_class: String,
}

/// Zone component that renders content directly
///
/// Includes tabs header and panel content area.
#[component]
pub fn ZoneWithContent<S, F>(props: ZoneWithContentProps<S, F>) -> Element
where
    S: DockingService + PartialEq + Clone + 'static,
    F: PanelContentFactory + PartialEq + Clone + 'static,
{
    let zone_id = props.zone_id.clone();
    let zone = &props.zone;
    let panel_factory = props.panel_factory.clone();

    // Handle active panel switching
    let handle_tab_click = {
        let zone_id = zone_id.clone();
        let mut docking_service = props.docking_service.clone();
        move |panel_id: String| {
            if let Err(error) = docking_service.set_active_panel(crate::traits::PanelSelection {
                zone_id: zone_id.clone(),
                panel_id,
            }) {
                tracing::warn!("failed to set active panel: {error}");
            }
        }
    };

    // Check for menu zone for special styling
    let is_menu_zone =
        zone_id == "menu_zone" || zone.active_panel.as_ref().is_some_and(|p| p == "menu_bar");

    rsx! {
        div {
            class: format!(
                "zone__container dock-zone{}{}",
                if props.is_hovered { " zone--hovered zone-hovered" } else { "" },
                if is_menu_zone { " overflow-visible" } else { "" }
            ),
            "data-zone-id": zone_id.clone(),

            // Tabs header
            crate::layout::PanelTabs {
                zone_id: zone_id.clone(),
                panels: zone.panels.clone(),
                active_panel: zone.active_panel.clone(),
                panel_configs: props.panel_configs.clone(),
                docking_service: props.docking_service.clone(),
                on_tab_click: handle_tab_click,
                is_resizing: props.is_resizing,
            }

            // Zone content
            div {
                class: format!("dock-zone-content {}", props.content_class),
                style: if is_menu_zone {
                    "flex: 1; overflow: visible; display: flex; flex-direction: column;"
                } else {
                    "flex: 1; overflow: auto; display: flex; flex-direction: column;"
                },

                // Render active panel content
                if zone.panels.is_empty() {
                    div {
                        class: "empty-zone empty-state",
                        "Drop panels here"
                    }
                } else if let Some(active_panel_id) = &zone.active_panel {
                    if zone.panels.contains(active_panel_id) {
                        {
                            match panel_factory.render_panel_content(active_panel_id) {
                                crate::traits::PanelContentRenderOutcome::Rendered(content) => content,
                                crate::traits::PanelContentRenderOutcome::MissingPanel { .. }
                                | crate::traits::PanelContentRenderOutcome::InvalidCatalog(_)
                                | crate::traits::PanelContentRenderOutcome::ContentUnavailable { .. } => rsx! {
                                    div {
                                        class: "panel-placeholder empty-state-bg",
                                        "Panel content not available"
                                    }
                                },
                            }
                        }
                    } else {
                        div {
                            class: "full-size",
                            "Panel not found in zone"
                        }
                    }
                } else {
                    div {
                        class: "empty-zone empty-state",
                        "No active panel"
                    }
                }
            }
        }
    }
}

/// Properties for zone content component
#[derive(Props, Clone, PartialEq)]
pub struct ZoneContentProps<F>
where
    F: PanelContentFactory + PartialEq + Clone + 'static,
{
    /// Zone ID
    pub zone_id: String,

    /// Zone data
    pub zone: docking_layout::DockZone,

    /// Panel content factory
    pub panel_factory: F,

    /// Additional CSS class for content
    #[props(default = String::new())]
    pub content_class: String,
}

/// Zone content component
///
/// Renders only the panel content area without tabs header.
/// Useful when tabs are rendered separately.
#[component]
pub fn ZoneContent<F>(props: ZoneContentProps<F>) -> Element
where
    F: PanelContentFactory + PartialEq + Clone + 'static,
{
    let zone = &props.zone;
    let panel_factory = props.panel_factory.clone();

    // Determine if there's a header above this content
    let has_header = !zone.panels.is_empty();
    let content_class = if has_header {
        "with-header"
    } else {
        "no-header"
    };

    rsx! {
        div {
            class: format!("stack--vertical dock-zone-content {} {}", content_class, props.content_class),

            // Render active panel content
            if let Some(active_panel_id) = &zone.active_panel {
                if zone.panels.contains(active_panel_id) {
                    match panel_factory.render_panel_content(active_panel_id) {
                        crate::traits::PanelContentRenderOutcome::Rendered(content) => {content},
                        crate::traits::PanelContentRenderOutcome::MissingPanel { .. }
                        | crate::traits::PanelContentRenderOutcome::InvalidCatalog(_)
                        | crate::traits::PanelContentRenderOutcome::ContentUnavailable { .. } => rsx! {
                            div {
                                class: "empty-state panel-placeholder",
                                "Panel content not available"
                            }
                        },
                    }
                }
            } else {
                div {
                    class: "empty-state empty-zone",
                    "No active panel"
                }
            }
        }
    }
}

