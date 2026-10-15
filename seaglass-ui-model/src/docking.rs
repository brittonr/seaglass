//! Seaglass-owned docking recipes, panel vocabulary, storage keys, and migration.

use docking_layout::flexible_layout::{
    BuilderError, FlexibleLayoutAdapter, IntegrationError, LayoutBuilder, LayoutTree,
    LegacyZoneState,
};
use docking_layout::{
    DockPosition, DockSize, DockSizeConstraints, DockZone, DockingLayout, PanelConfig,
};

pub const PRESET_STORAGE_KEY_PREFIX: &str = "seaglass_layout_preset_";

const MENU_SHARE: f32 = 0.02;
const LEFT_SIDEBAR_SHARE: f32 = 0.2;
const CENTER_SHARE: f32 = 0.7;
const LEFT_TOP_SHARE: f32 = 0.4;
const EQUAL_SHARE: f32 = 0.5;
const FOCUS_MAIN_SHARE: f32 = 0.9;
const FOCUS_TOP_SHARE: f32 = 0.85;
const SPLIT_TOP_SHARE: f32 = 0.7;
const DEBUG_LEFT_SHARE: f32 = 0.25;
const DEBUG_TOP_SHARE: f32 = 0.33;
const DEBUG_CENTER_SHARE: f32 = 0.66;
const DEBUG_FLOW_SHARE: f32 = 0.6;
const FULL_EXTENT: f32 = 100.0;
const LEFT_WIDTH: f32 = 20.0;
const RIGHT_WIDTH: f32 = 25.0;
const CENTER_WIDTH: f32 = 55.0;
const TOP_HEIGHT: f32 = 60.0;
const LEFT_BOTTOM_HEIGHT: f32 = 40.0;
const CENTER_HEIGHT: f32 = 70.0;
const BOTTOM_HEIGHT: f32 = 30.0;
const LEFT_MIN_WIDTH: f32 = 10.0;
const RIGHT_MIN_WIDTH: f32 = 15.0;
const CENTER_MIN_WIDTH: f32 = 30.0;
const BOTTOM_MIN_WIDTH: f32 = 25.0;
const TOP_MIN_HEIGHT: f32 = 30.0;
const LEFT_BOTTOM_MIN_HEIGHT: f32 = 20.0;
const BOTTOM_MIN_HEIGHT: f32 = 15.0;
#[cfg(test)]
const EXPECTED_DEFAULT_FLEXIBLE_ZONE_COUNT: usize = 6;

#[derive(Debug, thiserror::Error)]
pub enum DockingPolicyError {
    #[error("unknown Seaglass layout preset: {0}")]
    UnknownPreset(String),
    #[error("layout builder failed: {0}")]
    Build(#[from] BuilderError),
    #[error("layout migration failed: {0}")]
    Migration(String),
    #[error("layout serialization failed: {0}")]
    Serialization(String),
}

struct ZoneSpec {
    id: &'static str,
    position: DockPosition,
    width: f32,
    height: f32,
    minimum_width: f32,
    minimum_height: f32,
    panel: &'static str,
}

struct PanelSpec {
    id: &'static str,
    title: &'static str,
    icon: &'static str,
    position: DockPosition,
    can_float: bool,
}

const ZONES: &[ZoneSpec] = &[
    ZoneSpec {
        id: "left",
        position: DockPosition::Left,
        width: LEFT_WIDTH,
        height: TOP_HEIGHT,
        minimum_width: LEFT_MIN_WIDTH,
        minimum_height: TOP_MIN_HEIGHT,
        panel: "nodes_panel",
    },
    ZoneSpec {
        id: "left_bottom",
        position: DockPosition::LeftBottom,
        width: LEFT_WIDTH,
        height: LEFT_BOTTOM_HEIGHT,
        minimum_width: LEFT_MIN_WIDTH,
        minimum_height: LEFT_BOTTOM_MIN_HEIGHT,
        panel: "validation_results_panel",
    },
    ZoneSpec {
        id: "right",
        position: DockPosition::Right,
        width: RIGHT_WIDTH,
        height: FULL_EXTENT,
        minimum_width: RIGHT_MIN_WIDTH,
        minimum_height: FULL_EXTENT,
        panel: "transformations_panel",
    },
    ZoneSpec {
        id: "center",
        position: DockPosition::Center,
        width: CENTER_WIDTH,
        height: CENTER_HEIGHT,
        minimum_width: CENTER_MIN_WIDTH,
        minimum_height: TOP_MIN_HEIGHT,
        panel: "main_content",
    },
    ZoneSpec {
        id: "bottom_left",
        position: DockPosition::BottomLeft,
        width: EQUAL_SHARE * FULL_EXTENT,
        height: BOTTOM_HEIGHT,
        minimum_width: BOTTOM_MIN_WIDTH,
        minimum_height: BOTTOM_MIN_HEIGHT,
        panel: "flow_view",
    },
    ZoneSpec {
        id: "bottom_right",
        position: DockPosition::BottomRight,
        width: EQUAL_SHARE * FULL_EXTENT,
        height: BOTTOM_HEIGHT,
        minimum_width: BOTTOM_MIN_WIDTH,
        minimum_height: BOTTOM_MIN_HEIGHT,
        panel: "validation_rules_panel",
    },
];

const PANELS: &[PanelSpec] = &[
    PanelSpec {
        id: "nodes_panel",
        title: "Nodes",
        icon: "📦",
        position: DockPosition::Left,
        can_float: true,
    },
    PanelSpec {
        id: "transformations_panel",
        title: "Transformations",
        icon: "🔧",
        position: DockPosition::Right,
        can_float: true,
    },
    PanelSpec {
        id: "main_content",
        title: "Data",
        icon: "📊",
        position: DockPosition::Center,
        can_float: false,
    },
    PanelSpec {
        id: "flow_view",
        title: "Flow",
        icon: "🔄",
        position: DockPosition::BottomLeft,
        can_float: true,
    },
    PanelSpec {
        id: "validation_rules_panel",
        title: "Validation Rules",
        icon: "📋",
        position: DockPosition::BottomRight,
        can_float: true,
    },
    PanelSpec {
        id: "validation_results_panel",
        title: "Validation Results",
        icon: "⚠️",
        position: DockPosition::LeftBottom,
        can_float: true,
    },
];

#[must_use]
pub fn preset_storage_key(name: &str) -> String {
    format!("{PRESET_STORAGE_KEY_PREFIX}{name}")
}

#[must_use]
pub fn default_docking_layout() -> DockingLayout {
    let mut layout = DockingLayout::new();
    for spec in ZONES {
        let mut zone = DockZone::new(
            spec.position,
            DockSize::with_constraints(DockSizeConstraints {
                width: spec.width,
                height: spec.height,
                min_width: spec.minimum_width,
                min_height: spec.minimum_height,
                max_width: None,
                max_height: None,
            }),
        );
        zone.add_panel(spec.panel.to_string());
        layout.zones.insert(spec.id.to_string(), zone);
    }

    for spec in PANELS {
        let mut panel = PanelConfig::new(spec.id, spec.title)
            .with_icon(spec.icon)
            .with_close_button(false)
            .with_default_position(spec.position);
        if !spec.can_float {
            panel = panel.with_float_capability(false);
        }
        layout.panel_configs.insert(spec.id.to_string(), panel);
    }
    layout
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "layout fallback constructs a runtime docking builder through a non-const dependency API"
    )
)]
fn complete_split(result: Result<LayoutBuilder, BuilderError>) -> LayoutBuilder {
    match result {
        Ok(builder) => builder,
        Err(_) => LayoutBuilder::new(),
    }
}

fn build_menu_zone(builder: LayoutBuilder) -> LayoutBuilder {
    builder
        .zone("menu_zone")
        .add_panel("menu_bar")
        .with_metadata("legacy_name", "menu_zone")
        .build()
}

fn build_left_sidebar(left: LayoutBuilder) -> LayoutBuilder {
    complete_split(
        left.split_vertical_with_id("seaglass_left_sidebar_split")
            .ratio(LEFT_TOP_SHARE)
            .first(|top| {
                top.zone("left_top")
                    .add_panel("nodes_panel")
                    .with_metadata("legacy_name", "left_top")
                    .build()
            })
            .second(|middle| {
                middle
                    .zone("left_middle")
                    .add_panel("validation_results_panel")
                    .with_metadata("legacy_name", "left_middle")
                    .build()
            })
            .build(),
    )
}

fn build_right_sidebar(right: LayoutBuilder) -> LayoutBuilder {
    complete_split(
        right
            .split_vertical_with_id("seaglass_right_sidebar_split")
            .ratio(EQUAL_SHARE)
            .first(|top| {
                top.zone("right_top")
                    .add_panel("transformations_panel")
                    .with_metadata("legacy_name", "right_top")
                    .build()
            })
            .second(|middle| {
                middle
                    .zone("right_middle")
                    .add_panel("validation_rules_panel")
                    .with_metadata("legacy_name", "right_middle")
                    .build()
            })
            .build(),
    )
}

fn build_center_right(center_right: LayoutBuilder) -> LayoutBuilder {
    complete_split(
        center_right
            .split_horizontal_with_id("seaglass_center_right_split")
            .ratio(CENTER_SHARE)
            .first(|center| {
                center
                    .zone("center")
                    .add_panel("main_content")
                    .add_panel("flow_view")
                    .with_metadata("legacy_name", "center")
                    .build()
            })
            .second(build_right_sidebar)
            .build(),
    )
}

fn build_main_content(builder: LayoutBuilder) -> LayoutBuilder {
    complete_split(
        builder
            .split_horizontal_with_id("seaglass_main_content_split")
            .ratio(LEFT_SIDEBAR_SHARE)
            .first(build_left_sidebar)
            .second(build_center_right)
            .build(),
    )
}

pub fn default_flexible_layout() -> Result<LayoutTree, BuilderError> {
    LayoutBuilder::new()
        .split_vertical_with_id("seaglass_root_split")
        .ratio(MENU_SHARE)
        .first(build_menu_zone)
        .second(build_main_content)
        .build()?
        .build()
}

fn focus_layout() -> Result<LayoutTree, BuilderError> {
    LayoutBuilder::new()
        .split_horizontal()
        .ratio(FOCUS_MAIN_SHARE)
        .first(|builder| {
            complete_split(
                builder
                    .split_vertical()
                    .ratio(FOCUS_TOP_SHARE)
                    .first(|main| main.zone("main").add_panel("flow_panel").build())
                    .second(|bottom| bottom.zone("bottom").add_panel("table_tabs_panel").build())
                    .build(),
            )
        })
        .second(|sidebar| {
            sidebar
                .zone("sidebar")
                .add_panel("validation_results_panel")
                .build()
        })
        .build()?
        .build()
}

fn split_layout() -> Result<LayoutTree, BuilderError> {
    LayoutBuilder::new()
        .split_horizontal()
        .ratio(EQUAL_SHARE)
        .first(|left| {
            complete_split(
                left.split_vertical()
                    .ratio(SPLIT_TOP_SHARE)
                    .first(|top| top.zone("left_main").add_panel("flow_panel").build())
                    .second(|bottom| {
                        bottom
                            .zone("left_bottom")
                            .add_panel("table_tabs_panel")
                            .build()
                    })
                    .build(),
            )
        })
        .second(|right| {
            complete_split(
                right
                    .split_vertical()
                    .ratio(SPLIT_TOP_SHARE)
                    .first(|top| {
                        top.zone("right_main")
                            .add_panel("flow_panel_secondary")
                            .build()
                    })
                    .second(|bottom| {
                        bottom
                            .zone("right_bottom")
                            .add_panel("table_tabs_panel_secondary")
                            .build()
                    })
                    .build(),
            )
        })
        .build()?
        .build()
}

fn debug_layout() -> Result<LayoutTree, BuilderError> {
    LayoutBuilder::new()
        .split_horizontal()
        .ratio(DEBUG_LEFT_SHARE)
        .first(|left| {
            complete_split(
                left.split_vertical()
                    .ratio(DEBUG_TOP_SHARE)
                    .first(|top| top.zone("debug_nodes").add_panel("nodes_panel").build())
                    .second(|bottom| {
                        complete_split(
                            bottom
                                .split_vertical()
                                .ratio(EQUAL_SHARE)
                                .first(|validation| {
                                    validation
                                        .zone("debug_validation")
                                        .add_panel("validation_results_panel")
                                        .build()
                                })
                                .second(|errors| {
                                    errors.zone("debug_errors").add_panel("error_panel").build()
                                })
                                .build(),
                        )
                    })
                    .build(),
            )
        })
        .second(|content| {
            complete_split(
                content
                    .split_horizontal()
                    .ratio(DEBUG_CENTER_SHARE)
                    .first(|center| {
                        complete_split(
                            center
                                .split_vertical()
                                .ratio(DEBUG_FLOW_SHARE)
                                .first(|flow| {
                                    flow.zone("debug_flow").add_panel("flow_panel").build()
                                })
                                .second(|data| {
                                    data.zone("debug_data")
                                        .add_panel("table_tabs_panel")
                                        .build()
                                })
                                .build(),
                        )
                    })
                    .second(|inspector| {
                        inspector
                            .zone("debug_inspector")
                            .add_panel("node_configuration_panel")
                            .with_metadata("debug_mode", "true")
                            .build()
                    })
                    .build(),
            )
        })
        .build()?
        .build()
}

pub fn builtin_flexible_layout(name: &str) -> Result<LayoutTree, DockingPolicyError> {
    match name {
        "default" => default_flexible_layout().map_err(DockingPolicyError::from),
        "focus" => focus_layout().map_err(DockingPolicyError::from),
        "split" => split_layout().map_err(DockingPolicyError::from),
        "debug" => debug_layout().map_err(DockingPolicyError::from),
        other => Err(DockingPolicyError::UnknownPreset(other.to_string())),
    }
}

pub fn adapter_from_legacy(
    legacy: &LegacyZoneState,
) -> Result<FlexibleLayoutAdapter, DockingPolicyError> {
    let base = default_flexible_layout()?;
    FlexibleLayoutAdapter::from_legacy_with_tree(legacy, base)
        .map_err(|error: IntegrationError| DockingPolicyError::Migration(error.to_string()))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "legacy zone matching uses stable string pattern operations that are not const"
    )
)]
fn flexible_zone_name(fixed_zone_name: &str) -> Option<&'static str> {
    match fixed_zone_name {
        "left" => Some("left_top"),
        "left_bottom" => Some("left_middle"),
        "right" => Some("right_top"),
        "center" | "bottom_left" => Some("center"),
        "bottom_right" => Some("right_middle"),
        _ => None,
    }
}

pub fn migrate_serialized_docking_layout(json: &str) -> Result<String, DockingPolicyError> {
    let fixed: DockingLayout = serde_json::from_str(json)
        .map_err(|error| DockingPolicyError::Serialization(error.to_string()))?;
    let mut tree = default_flexible_layout()?;
    let zone_ids = tree.get_all_zone_ids();
    for zone_id in zone_ids {
        if let Some(content) = tree
            .find_zone_mut(&zone_id)
            .and_then(docking_layout::flexible_layout::LayoutNode::zone_content_mut)
        {
            content.panels.clear();
            content.active_panel = None;
        }
    }

    let mut fixed_zones: Vec<_> = fixed.zones.iter().collect();
    fixed_zones.sort_by(|left, right| left.0.cmp(right.0));
    for (fixed_name, fixed_zone) in fixed_zones {
        let flexible_name = flexible_zone_name(fixed_name)
            .ok_or_else(|| DockingPolicyError::Migration(fixed_name.clone()))?;
        let zone_id = tree
            .get_all_zone_ids()
            .into_iter()
            .find(|candidate| {
                tree.find_zone(candidate)
                    .and_then(docking_layout::flexible_layout::LayoutNode::zone_content)
                    .and_then(|content| content.metadata.get("legacy_name"))
                    .is_some_and(|name| name == flexible_name)
            })
            .ok_or_else(|| DockingPolicyError::Migration(flexible_name.to_string()))?;
        for panel in &fixed_zone.panels {
            tree.add_panel_to_zone(&zone_id, panel.clone())
                .map_err(|error| DockingPolicyError::Migration(error.to_string()))?;
        }
        if let Some(active) = &fixed_zone.active_panel {
            tree.set_active_panel(&zone_id, Some(active.clone()))
                .map_err(|error| DockingPolicyError::Migration(error.to_string()))?;
        }
    }

    serde_json::to_string(&tree)
        .map_err(|error| DockingPolicyError::Serialization(error.to_string()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn product_default_keeps_legacy_zone_and_panel_names() {
        let layout = super::default_docking_layout();
        assert_eq!(layout.zones.len(), super::ZONES.len());
        assert_eq!(layout.panel_configs.len(), super::PANELS.len());
        assert!(layout.panel_configs.contains_key("main_content"));
    }

    #[test]
    fn unknown_builtin_preset_fails_closed() {
        let error = super::builtin_flexible_layout("missing")
            .expect_err("unknown product preset must be rejected");
        assert!(matches!(error, super::DockingPolicyError::UnknownPreset(_)));
    }

    #[test]
    fn legacy_serialization_migrates_under_product_policy() {
        let fixed = super::default_docking_layout();
        let json = serde_json::to_string(&fixed).expect("product fixture should serialize");
        let migrated =
            super::migrate_serialized_docking_layout(&json).expect("legacy fixture should migrate");
        let tree: docking_layout::flexible_layout::LayoutTree =
            serde_json::from_str(&migrated).expect("migrated tree should deserialize");

        assert_eq!(
            tree.get_all_zone_ids().len(),
            super::EXPECTED_DEFAULT_FLEXIBLE_ZONE_COUNT
        );
        assert!(tree.find_panel_zone("main_content").is_some());
        assert!(tree.find_panel_zone("flow_view").is_some());
    }
}
