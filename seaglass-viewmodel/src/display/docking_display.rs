//! Functional core: pure docking display helpers.
//!
//! Pure functions for generating CSS styles and managing panel configuration display.
//! No framework or I/O dependencies.

use docking_layout::{DockPosition, DockZone, DockingLayout};

pub struct TabStyleState {
    pub is_active: bool,
    pub is_hovered: bool,
}

/// Generate tab style based on state.
/// Pure function: no I/O, no side effects.
pub fn get_tab_style(state: TabStyleState) -> String {
    let base_classes = if state.is_active {
        "panel-tab panel-tab-active flex items-center gap-sm cursor-pointer px-sm py-xs font-bold"
    } else {
        "panel-tab flex items-center gap-sm cursor-pointer px-sm py-xs"
    };

    if state.is_hovered && !state.is_active {
        format!("{base_classes} panel-tab-hovered")
    } else if !state.is_active {
        format!("{base_classes} panel-tab-inactive")
    } else {
        base_classes.to_string()
    }
}

/// Get panel icon with fallback.
/// Pure function: no I/O, no side effects.
pub fn get_panel_icon(panel_id: &str, layout: &DockingLayout) -> String {
    layout
        .panel_configs
        .get(panel_id)
        .and_then(|config| config.icon.clone())
        .unwrap_or_else(|| get_default_icon(panel_id))
}

/// Get default icon based on panel ID.
/// Pure function: no I/O, no side effects.
pub fn get_default_icon(panel_id: &str) -> String {
    match panel_id {
        "nodes_panel" => "🗂️".to_string(),
        "data_table" => "📊".to_string(),
        "transformations_panel" => "🔧".to_string(),
        "flow_view" => "🌊".to_string(),
        _ => "📦".to_string(),
    }
}

/// Get base styling for a zone.
/// Pure function: no I/O, no side effects.
pub fn get_base_zone_style(zone: &DockZone) -> String {
    debug_assert!(zone.size.width.is_finite(), "zone width must be finite");
    debug_assert!(zone.size.height.is_finite(), "zone height must be finite");

    let base = "width: 100%; height: 100%; display: flex; flex-direction: column; background: var(--color-background-elevated); border: 1px solid var(--color-border); position: relative; transition: all 0.2s ease; box-sizing: border-box;";

    match zone.position {
        DockPosition::Left => format!("{base} border-right: 2px solid var(--color-border);"),
        DockPosition::LeftBottom => format!(
            "{base} border-left: 2px solid var(--color-border); border-top: 1px solid var(--color-border);"
        ),
        DockPosition::Right => format!("{base} border-left: 2px solid var(--color-border);"),
        DockPosition::Top => format!("{base} border-bottom: 2px solid var(--color-border);"),
        DockPosition::Bottom => format!("{base} border-top: 2px solid var(--color-border);"),
        DockPosition::BottomLeft => format!(
            "{base} border-top: 2px solid var(--color-border); border-right: 1px solid var(--color-border);"
        ),
        DockPosition::BottomRight => format!(
            "{base} border-top: 2px solid var(--color-border); border-left: 1px solid var(--color-border);"
        ),
        DockPosition::Center => base.to_string(),
        DockPosition::Float { .. } => {
            format!("{base} box-shadow: 0 4px 20px rgba(0, 0, 0, 0.15); border-radius: 8px;")
        }
    }
}

/// Get drop zone indicator styling.
/// Pure function: no I/O, no side effects.
pub fn get_drop_zone_style(is_valid_drop: bool) -> String {
    if is_valid_drop {
        "position: absolute; top: 0; left: 0; right: 0; bottom: 0; background: var(--color-success-bg); border: 2px dashed var(--color-success); z-index: 1000; display: flex; align-items: center; justify-content: center; color: var(--color-success); font-weight: bold; font-size: 18px;".to_string()
    } else {
        "position: absolute; top: 0; left: 0; right: 0; bottom: 0; background: var(--color-error-bg); border: 2px dashed var(--color-error); z-index: 1000; display: flex; align-items: center; justify-content: center; color: var(--color-error); font-weight: bold; font-size: 18px;".to_string()
    }
}
