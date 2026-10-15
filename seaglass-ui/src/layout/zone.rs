//! Generic zone components for the docking layout
//!
//! These components work with any implementation of the `DockingService` and
//! `PanelContentFactory` traits, enabling reuse across different applications.

use dioxus::prelude::*;

use crate::traits::{DockingService, PanelContentFactory};

const DEFAULT_ZONE_SIZE_PERCENT: f32 = 30.0;
const PRIMARY_ZONE_Z_INDEX: i32 = 10;
const SECONDARY_ZONE_Z_INDEX: i32 = 1;

/// Properties for the zone component
#[derive(Props, Clone, PartialEq)]
pub struct ZoneProps<S, F>
where
    S: DockingService + PartialEq + Clone + 'static,
    F: PanelContentFactory + PartialEq + Clone + 'static,
{
    /// Zone node ID
    pub zone_id: docking_layout::flexible_layout::NodeId,

    /// Zone position and size
    pub rect: docking_layout::flexible_layout::Rect,

    /// Legacy zone name for compatibility
    pub legacy_name: String,

    /// Zone content (panels, active panel)
    pub zone_content: Option<docking_layout::flexible_layout::ZoneContent>,

    /// Panel configurations
    pub panel_configs: std::collections::HashMap<String, docking_layout::panels::PanelConfig>,

    /// Docking service for operations
    pub docking_service: S,

    /// Panel content factory
    pub panel_factory: F,

    /// Whether this zone is being hovered during drag
    #[props(default = false)]
    pub is_hovered: bool,

    /// Whether a resize operation is in progress
    #[props(default = false)]
    pub is_resizing: bool,

    /// Additional CSS class for the zone container
    #[props(default = String::new())]
    pub zone_class: String,

    /// Additional CSS class for the content area
    #[props(default = String::new())]
    pub content_class: String,

    /// Test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

/// Generic zone component
///
/// Renders a zone container with tabs header and panel content.
/// Wraps rendering in an error boundary to prevent crashes.
///
/// ## Type Parameters
///
/// - `S`: Any type implementing `DockingService`
/// - `F`: Any type implementing `PanelContentFactory`
#[component]
pub fn Zone<S, F>(props: ZoneProps<S, F>) -> Element
where
    S: DockingService + PartialEq + Clone + 'static,
    F: PanelContentFactory + PartialEq + Clone + 'static,
{
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        render_zone_content(props.clone())
    })) {
        Ok(element) => element,
        Err(_e) => {
            rsx! {
                div {
                    class: "zone__container flexible-zone-error stack--center border--error",
                    "data-zone-x": props.rect.x.to_string(),
                    "data-zone-y": props.rect.y.to_string(),
                    "data-zone-width": props.rect.width.to_string(),
                    "data-zone-height": props.rect.height.to_string(),
                    style: format!(
                        "left: {}px; top: {}px; width: {}px; height: {}px;",
                        props.rect.x, props.rect.y, props.rect.width, props.rect.height
                    ),
                    "Zone Error"
                }
            }
        }
    }
}

/// Internal function to render zone content
fn render_zone_content<S, F>(props: ZoneProps<S, F>) -> Element
where
    S: DockingService + PartialEq + Clone + 'static,
    F: PanelContentFactory + PartialEq + Clone + 'static,
{
    let ZoneProps {
        rect,
        legacy_name,
        zone_content,
        panel_configs,
        docking_service,
        panel_factory,
        is_hovered,
        is_resizing,
        zone_class,
        content_class,
        ..
    } = props;
    debug_assert!(rect.width >= 0.0);
    debug_assert!(rect.height >= 0.0);

    if let Some(zone_content_inner) = zone_content {
        // Create a docking_layout::DockZone for compatibility
        let zone = docking_layout::DockZone {
            panels: zone_content_inner.panels.clone(),
            active_panel: zone_content_inner
                .active_panel
                .clone()
                .or_else(|| zone_content_inner.panels.first().cloned()),
            position: docking_layout::DockPosition::Center,
            size: docking_layout::DockSize::new(
                DEFAULT_ZONE_SIZE_PERCENT,
                DEFAULT_ZONE_SIZE_PERCENT,
            ),
        };

        // Compute z-index based on zone name
        let z_index = if legacy_name.contains("center") || legacy_name.contains("main") {
            PRIMARY_ZONE_Z_INDEX
        } else {
            SECONDARY_ZONE_Z_INDEX
        };

        rsx! {
            div {
                class: format!(
                    "flexible-zone-container {}{}",
                    zone_class,
                    if is_resizing { " zone--resizing" } else { "" }
                ),
                style: crate::layout::zone_position_style(rect, z_index, is_resizing),

                div {
                    class: "full-size-flex-col",

                    ZoneWithContent {
                        zone_id: legacy_name,
                        zone: zone,
                        panel_configs: panel_configs,
                        docking_service: docking_service,
                        panel_factory: panel_factory,
                        is_hovered,
                        is_resizing,
                        content_class,
                    }
                }
            }
        }
    } else {
        render_empty(rect)
    }
}

fn render_empty(rect: docking_layout::flexible_layout::Rect) -> Element {
    rsx! {
        div {
            class: "flexible-zone-container empty-zone",
            style: format!(
                "position: absolute; left: {}px; top: {}px; width: {}px; height: {}px; background: var(--color-background); border: 1px solid var(--color-border-secondary); display: flex; align-items: center; justify-content: center; z-index: {};",
                rect.x, rect.y, rect.width, rect.height, SECONDARY_ZONE_Z_INDEX
            ),
            div {
                class: "text-tertiary",
                "Empty Zone"
            }
        }
    }
}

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
            if let Err(error) = docking_service.set_active_panel(zone_id.clone(), panel_id) {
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
            super::PanelTabs {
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

/// Builds the inline CSS style for a zone's absolute positioning.
///
/// Always uses `left`/`top`. Never uses `transform: translate()`.
/// Dioxus DOM diffing doesn't remove stale inline CSS properties when they
/// disappear from a new style string. Switching between `transform` and
/// `left/top` across renders leaves both applied, doubling the offset.
///
/// `_is_resizing` is accepted but ignored — the style must be identical
/// regardless, so the strategy-switching bug cannot recur.
pub fn zone_position_style(
    rect: docking_layout::flexible_layout::Rect,
    z_index: i32,
    _is_resizing: bool,
) -> String {
    format!(
        "position: absolute; left: {x}px; top: {y}px; width: {width}px; height: {height}px; z-index: {z_index};",
        x = rect.x,
        y = rect.y,
        width = rect.width,
        height = rect.height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_style_never_contains_transform() {
        let cases = [
            zone_position_style(
                docking_layout::flexible_layout::Rect::new(0.0, 0.0, 100.0, 200.0),
                1,
                false,
            ),
            zone_position_style(
                docking_layout::flexible_layout::Rect::new(150.5, 37.0, 500.0, 800.0),
                10,
                true,
            ),
            zone_position_style(
                docking_layout::flexible_layout::Rect::new(677.2, 215.0, 164.8, 157.9),
                1,
                false,
            ),
            zone_position_style(
                docking_layout::flexible_layout::Rect::new(677.2, 215.0, 164.8, 157.9),
                1,
                true,
            ),
        ];
        for (i, style) in cases.iter().enumerate() {
            assert!(!style.is_empty());
            assert!(style.starts_with("position: absolute;"));
            assert!(
                !style.contains("transform"),
                "case {i}: zone style must never contain 'transform' — \
                 Dioxus DOM diffing leaves stale transform properties, \
                 doubling the offset. Got: {style}"
            );
        }
    }

    #[test]
    fn zone_style_identical_regardless_of_is_resizing() {
        let a = zone_position_style(
            docking_layout::flexible_layout::Rect::new(300.0, 100.0, 500.0, 400.0),
            10,
            false,
        );
        let b = zone_position_style(
            docking_layout::flexible_layout::Rect::new(300.0, 100.0, 500.0, 400.0),
            10,
            true,
        );
        assert_eq!(
            a, b,
            "zone position style must be identical whether resizing or not"
        );
    }

    #[test]
    fn zone_style_contains_expected_properties() {
        let s = zone_position_style(
            docking_layout::flexible_layout::Rect::new(150.5, 37.0, 500.0, 800.0),
            10,
            false,
        );
        assert!(s.contains("left: 150.5px"));
        assert!(s.contains("top: 37px"));
        assert!(s.contains("width: 500px"));
        assert!(s.contains("height: 800px"));
        assert!(s.contains("z-index: 10"));
    }
}
