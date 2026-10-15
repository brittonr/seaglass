//! Generic panel header components for the docking layout
//!
//! These components work with any implementation of the `DockingService` trait,
//! enabling reuse across different applications.

use dioxus::prelude::*;

use crate::traits::DockingService;

/// Properties for the panel tabs component
#[derive(Props, Clone, PartialEq)]
pub struct PanelTabsProps<S: DockingService + PartialEq + Clone + 'static> {
    /// ID of the zone containing these panels
    pub zone_id: String,

    /// List of panel IDs in this zone
    pub panels: Vec<String>,

    /// Currently active panel ID
    pub active_panel: Option<String>,

    /// Panel configurations (titles, icons, etc.)
    pub panel_configs: std::collections::HashMap<String, docking_layout::panels::PanelConfig>,

    /// Docking service for drag operations
    pub docking_service: S,

    /// Callback when a tab is clicked
    pub on_tab_click: EventHandler<String>,

    /// When true, a split resize is in progress — block drag initiation.
    #[props(default = false)]
    pub is_resizing: bool,
}

/// Multi-panel tab bar component
///
/// Renders a tab bar for zones with multiple panels. Each tab is draggable
/// and can be dropped into other zones.
///
/// ## Type Parameter
///
/// - `S`: Any type implementing `DockingService`
#[component]
pub fn PanelTabs<S: DockingService + PartialEq + Clone + 'static>(
    props: PanelTabsProps<S>,
) -> Element {
    if props.panels.is_empty() {
        return rsx! {
            div {
                class: "dock-tabs dock-tabs--empty",
                style: "height: 20px; display: flex; align-items: center; justify-content: center; \
                        color: var(--color-text-muted); font-style: italic; font-size: var(--font-size-xs); \
                        background: var(--color-bg-secondary); border-bottom: 1px solid var(--color-border);",
                "Drop panel here"
            }
        };
    }

    let total_panels = props.panels.len();

    rsx! {
        div {
            class: "dock-tabs",

            for panel_id in props.panels.iter() {
                {render_tab(TabRenderArgs {
                    panel_id,
                    zone_id: &props.zone_id,
                    active_panel: &props.active_panel,
                    panel_configs: &props.panel_configs,
                    docking_service: props.docking_service.clone(),
                    on_tab_click: props.on_tab_click.clone(),
                    total_panels,
                    is_resizing: props.is_resizing,
                })}
            }
        }
    }
}

struct TabRenderArgs<'a, S>
where
    S: DockingService + Clone + 'static,
{
    panel_id: &'a str,
    zone_id: &'a str,
    active_panel: &'a Option<String>,
    panel_configs: &'a std::collections::HashMap<String, docking_layout::panels::PanelConfig>,
    docking_service: S,
    on_tab_click: EventHandler<String>,
    total_panels: usize,
    is_resizing: bool,
}

/// Render individual tab
fn render_tab<S: DockingService + Clone + 'static>(args: TabRenderArgs<'_, S>) -> Element {
    let TabRenderArgs {
        panel_id,
        zone_id,
        active_panel,
        panel_configs,
        docking_service,
        on_tab_click,
        total_panels,
        is_resizing,
    } = args;
    debug_assert!(!panel_id.is_empty());
    debug_assert!(!zone_id.is_empty());

    let is_active = is_tab_active(total_panels, active_panel, panel_id);
    let config = panel_configs.get(panel_id);
    let tab_class = tab_class(is_active);

    let panel_id_owned = panel_id.to_string();
    let zone_id_owned = zone_id.to_string();

    // Generate a test ID from the panel_id (e.g. "data_table" -> "data-table-tab")
    let test_id = format!("{}-tab", panel_id.replace('_', "-"));

    rsx! {
        div {
            key: "{panel_id}",
            class: "{tab_class}",
            "data-testid": "{test_id}",

            onclick: {
                let panel_id = panel_id_owned.clone();
                move |_| on_tab_click.call(panel_id.clone())
            },

            onmousedown: {
                let mut service = docking_service.clone();
                let panel_id = panel_id_owned.clone();
                let zone_id = zone_id_owned.clone();
                move |e: MouseEvent| {
                    // Don't start drag if a split resize is in progress
                    if is_resizing {
                        return;
                    }
                    e.stop_propagation();
                    e.prevent_default();

                    let page_coords = e.data().page_coordinates();
                    let element_coords = e.data().element_coordinates();

                    let drag_state = docking_layout::gesture::DragState::new(
                        panel_id.clone(),
                        page_coords.x as f32,
                        page_coords.y as f32,
                        (page_coords.x - element_coords.x) as f32,
                        (page_coords.y - element_coords.y) as f32,
                    ).with_original_zone(zone_id.clone());

                    service.start_drag(drag_state);
                }
            },

            // Tab content
            if let Some(config) = config {
                if let Some(icon) = &config.icon {
                    span { class: "dock-tab-icon", {icon.clone()} }
                }
                span { class: "dock-tab-title", {config.title.clone()} }
            } else {
                span { class: "dock-tab-icon", "📦" }
                span { class: "dock-tab-title", {panel_id_owned.clone()} }
            }
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "tab identity uses stable string equality and Option helpers that are not const-compatible"
    )
)]
fn is_tab_active(total_panels: usize, active_panel: &Option<String>, panel_id: &str) -> bool {
    if total_panels == 0 || panel_id.is_empty() {
        return false;
    }

    if total_panels == 1 {
        return true;
    }

    active_panel
        .as_ref()
        .is_some_and(|active| active == panel_id)
}

fn tab_class(is_active: bool) -> &'static str {
    if is_active {
        "dock-tab active"
    } else {
        "dock-tab"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SINGLE_PANEL_COUNT: usize = 1;
    const MULTI_PANEL_COUNT: usize = 2;
    const TARGET_PANEL: &str = "data_table";
    const OTHER_PANEL: &str = "flow_view";
    const ACTIVE_TAB_CLASS: &str = "dock-tab active";
    const INACTIVE_TAB_CLASS: &str = "dock-tab";

    #[test]
    fn single_panel_tab_is_active_without_explicit_selection() {
        assert!(is_tab_active(SINGLE_PANEL_COUNT, &None, TARGET_PANEL));
    }

    #[test]
    fn multi_panel_tab_activity_follows_active_panel_id() {
        let active_panel = Some(TARGET_PANEL.to_string());

        assert!(is_tab_active(
            MULTI_PANEL_COUNT,
            &active_panel,
            TARGET_PANEL
        ));
        assert!(!is_tab_active(
            MULTI_PANEL_COUNT,
            &active_panel,
            OTHER_PANEL
        ));
    }

    #[test]
    fn tab_class_matches_active_state_contract() {
        assert_eq!(tab_class(true), ACTIVE_TAB_CLASS);
        assert_eq!(tab_class(false), INACTIVE_TAB_CLASS);
    }

    #[test]
    fn zero_panel_tab_count_uses_inactive_safe_fallback() {
        assert!(!is_tab_active(0, &None, TARGET_PANEL));
    }

    #[test]
    fn empty_panel_id_uses_inactive_safe_fallback() {
        assert!(!is_tab_active(SINGLE_PANEL_COUNT, &None, ""));
    }
}

/// Properties for a single panel header
#[derive(Props, Clone, PartialEq)]
pub struct PanelHeaderProps<S: DockingService + PartialEq + Clone + 'static> {
    /// Panel ID
    pub panel_id: String,

    /// Zone ID containing this panel
    pub zone_id: String,

    /// Panel configuration (optional)
    pub config: Option<docking_layout::panels::PanelConfig>,

    /// Docking service for drag operations
    pub docking_service: S,

    /// When true, a split resize is in progress — block drag initiation.
    #[props(default = false)]
    pub is_resizing: bool,
}

/// Single panel header component
///
/// Renders a draggable header for a single panel. Used when a zone
/// contains only one panel.
#[component]
pub fn PanelHeader<S: DockingService + PartialEq + Clone + 'static>(
    props: PanelHeaderProps<S>,
) -> Element {
    let config = props.config.as_ref();

    rsx! {
        div {
            class: "dock-panel-header",

            onmousedown: {
                let mut service = props.docking_service.clone();
                let panel_id = props.panel_id.clone();
                let zone_id = props.zone_id.clone();
                let is_resizing = props.is_resizing;
                move |e: MouseEvent| {
                    // Don't start drag if a split resize is in progress
                    if is_resizing {
                        return;
                    }
                    e.stop_propagation();
                    e.prevent_default();

                    let page_coords = e.data().page_coordinates();
                    let element_coords = e.data().element_coordinates();

                    let drag_state = docking_layout::gesture::DragState::new(
                        panel_id.clone(),
                        page_coords.x as f32,
                        page_coords.y as f32,
                        (page_coords.x - element_coords.x) as f32,
                        (page_coords.y - element_coords.y) as f32,
                    ).with_original_zone(zone_id.clone());

                    service.start_drag(drag_state);
                }
            },

            // Panel icon
            if let Some(config) = config {
                if let Some(icon) = &config.icon {
                    span { class: "panel-icon", {icon.clone()} }
                }
            } else {
                span { class: "panel-icon", "📦" }
            }

            // Panel title
            span {
                class: "panel-title",
                if let Some(config) = config {
                    {config.title.clone()}
                } else {
                    {props.panel_id.clone()}
                }
            }
        }
    }
}
