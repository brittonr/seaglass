#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use docking_layout::{DockPosition, DockSize, DockZone, PanelConfig};

fn explicit_zone_size() -> DockSize {
    DockSize {
        width: 0.0,
        height: 0.0,
        min_width: 0.0,
        min_height: 0.0,
        max_width: None,
        max_height: None,
    }
}
use insta::assert_debug_snapshot;
use seaglass_viewmodel::display::docking_display::*;

const DOCK_POSITION_CASES: usize = 8;

// ---------- get_tab_style ----------

#[test]
fn tab_styles() {
    let active = get_tab_style(TabStyleState {
        is_active: true,
        is_hovered: false,
    });
    let inactive = get_tab_style(TabStyleState {
        is_active: false,
        is_hovered: false,
    });
    let hovered = get_tab_style(TabStyleState {
        is_active: false,
        is_hovered: true,
    });
    let active_hovered = get_tab_style(TabStyleState {
        is_active: true,
        is_hovered: true,
    });

    debug_assert!(!active.is_empty(), "active tab style should render");
    debug_assert_ne!(active, inactive, "active and inactive styles should differ");

    assert_debug_snapshot!("tab_active", active);
    assert_debug_snapshot!("tab_inactive", inactive);
    assert_debug_snapshot!("tab_hovered_inactive", hovered);
    assert_debug_snapshot!("tab_active_hovered", active_hovered);
}

// ---------- get_default_icon ----------

#[test]
fn default_icons() {
    let panels = [
        "nodes_panel",
        "data_table",
        "transformations_panel",
        "flow_view",
        "unknown_panel",
    ];
    let icons: Vec<_> = panels.iter().map(|p| get_default_icon(p)).collect();
    assert_debug_snapshot!(icons);
}

// ---------- get_panel_icon ----------

#[test]
fn panel_icon_with_config() {
    let mut layout = seaglass_ui_model::docking::default_docking_layout();
    layout.panel_configs.insert(
        "nodes_panel".to_string(),
        PanelConfig {
            id: "nodes_panel".to_string(),
            title: "Nodes".to_string(),
            icon: Some("🎯".to_string()),
            can_close: true,
            can_float: false,
            default_position: DockPosition::Left,
        },
    );
    assert_debug_snapshot!("icon_configured", get_panel_icon("nodes_panel", &layout));
    assert_debug_snapshot!("icon_fallback", get_panel_icon("data_table", &layout));
}

// ---------- get_drop_zone_style ----------

#[test]
fn drop_zone_styles() {
    let valid = get_drop_zone_style(true);
    let invalid = get_drop_zone_style(false);
    assert_debug_snapshot!("drop_valid", valid);
    assert_debug_snapshot!("drop_invalid", invalid);
}

// ---------- get_base_zone_style ----------

#[test]
fn zone_styles_by_position() {
    let positions = [
        ("left", DockPosition::Left),
        ("right", DockPosition::Right),
        ("top", DockPosition::Top),
        ("bottom", DockPosition::Bottom),
        ("center", DockPosition::Center),
        ("left_bottom", DockPosition::LeftBottom),
        ("bottom_left", DockPosition::BottomLeft),
        ("bottom_right", DockPosition::BottomRight),
    ];

    debug_assert!(
        !positions.is_empty(),
        "position table should cover dock zones"
    );
    debug_assert_eq!(
        positions.len(),
        DOCK_POSITION_CASES,
        "all dock positions under test are listed"
    );

    for (name, position) in &positions {
        let zone = DockZone {
            position: position.clone(),
            panels: vec![],
            active_panel: None,
            size: explicit_zone_size(),
        };
        let style = get_base_zone_style(&zone);
        assert_debug_snapshot!(format!("zone_style_{name}"), style);
    }
}
