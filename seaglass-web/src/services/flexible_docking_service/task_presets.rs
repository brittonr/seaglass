//! Functional core: deterministic task-focused docking layout presets.

use crate::services::panel::content::{
    CONFIG_PANEL, FLOW_VIEW_PANEL, MAIN_CONTENT_PANEL, MENU_BAR_PANEL, NICKEL_PREVIEW_PANEL,
    NODES_PANEL, TRANSFORMATIONS_PANEL, VALIDATION_RESULTS_PANEL, VALIDATION_RULES_PANEL,
};
use docking_layout::flexible_layout::{
    LayoutNode, LayoutTree, NodeId, SplitDirection, ZoneContent,
};

const BUILD_PRESET_NAME: &str = "build";
const INSPECT_PRESET_NAME: &str = "inspect";
const VALIDATE_PRESET_NAME: &str = "validate";
const SOURCE_REVIEW_PRESET_NAME: &str = "source-review";

const BUILD_PRESET_LABEL: &str = "Build Pipeline";
const INSPECT_PRESET_LABEL: &str = "Inspect Data";
const VALIDATE_PRESET_LABEL: &str = "Validate Quality";
const SOURCE_REVIEW_PRESET_LABEL: &str = "Review Source";

const BUILD_PRESET_DESCRIPTION: &str =
    "Focus the canvas with node and transformation controls nearby.";
const INSPECT_PRESET_DESCRIPTION: &str = "Prioritize the data table with source context secondary.";
const VALIDATE_PRESET_DESCRIPTION: &str = "Give validation results and rules more space.";
const SOURCE_REVIEW_PRESET_DESCRIPTION: &str = "Prioritize Nickel source and configuration review.";

const BUILD_PRESET_ICON: &str = "[B]";
const INSPECT_PRESET_ICON: &str = "[I]";
const VALIDATE_PRESET_ICON: &str = "[V]";
const SOURCE_REVIEW_PRESET_ICON: &str = "[S]";

const MENU_ZONE: &str = "menu_zone";
const LEFT_TOP_ZONE: &str = "left_top";
const LEFT_MIDDLE_ZONE: &str = "left_middle";
const CENTER_ZONE: &str = "center";
const RIGHT_TOP_ZONE: &str = "right_top";
const RIGHT_MIDDLE_ZONE: &str = "right_middle";

const ROOT_SPLIT_ID: &str = "task_layout_root_split";
const MAIN_SPLIT_ID: &str = "task_layout_main_split";
const CENTER_RIGHT_SPLIT_ID: &str = "task_layout_center_right_split";
const LEFT_SPLIT_ID: &str = "task_layout_left_split";
const RIGHT_SPLIT_ID: &str = "task_layout_right_split";

const LEGACY_NAME_METADATA_KEY: &str = "legacy_name";

const MENU_BAR_RATIO: f32 = 0.02;
const BALANCED_VERTICAL_SPLIT_RATIO: f32 = 0.5;
const BUILD_LEFT_SIDEBAR_RATIO: f32 = 0.18;
const BUILD_CENTER_RATIO: f32 = 0.78;
const INSPECT_LEFT_SIDEBAR_RATIO: f32 = 0.10;
const INSPECT_CENTER_RATIO: f32 = 0.90;
const VALIDATE_LEFT_SIDEBAR_RATIO: f32 = 0.12;
const VALIDATE_CENTER_RATIO: f32 = 0.58;
const SOURCE_REVIEW_LEFT_SIDEBAR_RATIO: f32 = 0.10;
const SOURCE_REVIEW_CENTER_RATIO: f32 = 0.55;

const TASK_PRESET_COUNT: usize = 4;
const PLAN_ZONE_COUNT: usize = 6;
const REQUIRED_PANEL_COUNT: usize = 9;

const TASK_PRESETS: [TaskLayoutPreset; TASK_PRESET_COUNT] = [
    TaskLayoutPreset::Build,
    TaskLayoutPreset::Inspect,
    TaskLayoutPreset::Validate,
    TaskLayoutPreset::SourceReview,
];

const REQUIRED_PANELS: [&str; REQUIRED_PANEL_COUNT] = [
    MENU_BAR_PANEL,
    NODES_PANEL,
    MAIN_CONTENT_PANEL,
    TRANSFORMATIONS_PANEL,
    FLOW_VIEW_PANEL,
    VALIDATION_RULES_PANEL,
    VALIDATION_RESULTS_PANEL,
    NICKEL_PREVIEW_PANEL,
    CONFIG_PANEL,
];

const MENU_ZONE_PLAN: TaskLayoutZonePlan = TaskLayoutZonePlan {
    legacy_name: MENU_ZONE,
    panels: &[MENU_BAR_PANEL],
    active_panel: MENU_BAR_PANEL,
};

const BUILD_ZONES: [TaskLayoutZonePlan; PLAN_ZONE_COUNT] = [
    MENU_ZONE_PLAN,
    TaskLayoutZonePlan {
        legacy_name: LEFT_TOP_ZONE,
        panels: &[NODES_PANEL],
        active_panel: NODES_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: LEFT_MIDDLE_ZONE,
        panels: &[VALIDATION_RESULTS_PANEL],
        active_panel: VALIDATION_RESULTS_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: CENTER_ZONE,
        panels: &[FLOW_VIEW_PANEL, MAIN_CONTENT_PANEL],
        active_panel: FLOW_VIEW_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: RIGHT_TOP_ZONE,
        panels: &[TRANSFORMATIONS_PANEL],
        active_panel: TRANSFORMATIONS_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: RIGHT_MIDDLE_ZONE,
        panels: &[VALIDATION_RULES_PANEL, NICKEL_PREVIEW_PANEL, CONFIG_PANEL],
        active_panel: VALIDATION_RULES_PANEL,
    },
];

const INSPECT_ZONES: [TaskLayoutZonePlan; PLAN_ZONE_COUNT] = [
    MENU_ZONE_PLAN,
    TaskLayoutZonePlan {
        legacy_name: LEFT_TOP_ZONE,
        panels: &[NODES_PANEL],
        active_panel: NODES_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: LEFT_MIDDLE_ZONE,
        panels: &[TRANSFORMATIONS_PANEL],
        active_panel: TRANSFORMATIONS_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: CENTER_ZONE,
        panels: &[MAIN_CONTENT_PANEL, FLOW_VIEW_PANEL],
        active_panel: MAIN_CONTENT_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: RIGHT_TOP_ZONE,
        panels: &[NICKEL_PREVIEW_PANEL, CONFIG_PANEL],
        active_panel: NICKEL_PREVIEW_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: RIGHT_MIDDLE_ZONE,
        panels: &[
            VALIDATION_RESULTS_PANEL,
            VALIDATION_RULES_PANEL,
            TRANSFORMATIONS_PANEL,
        ],
        active_panel: VALIDATION_RESULTS_PANEL,
    },
];

const VALIDATE_ZONES: [TaskLayoutZonePlan; PLAN_ZONE_COUNT] = [
    MENU_ZONE_PLAN,
    TaskLayoutZonePlan {
        legacy_name: LEFT_TOP_ZONE,
        panels: &[NODES_PANEL],
        active_panel: NODES_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: LEFT_MIDDLE_ZONE,
        panels: &[MAIN_CONTENT_PANEL],
        active_panel: MAIN_CONTENT_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: CENTER_ZONE,
        panels: &[
            VALIDATION_RESULTS_PANEL,
            MAIN_CONTENT_PANEL,
            FLOW_VIEW_PANEL,
        ],
        active_panel: VALIDATION_RESULTS_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: RIGHT_TOP_ZONE,
        panels: &[VALIDATION_RULES_PANEL],
        active_panel: VALIDATION_RULES_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: RIGHT_MIDDLE_ZONE,
        panels: &[TRANSFORMATIONS_PANEL, NICKEL_PREVIEW_PANEL, CONFIG_PANEL],
        active_panel: TRANSFORMATIONS_PANEL,
    },
];

const SOURCE_REVIEW_ZONES: [TaskLayoutZonePlan; PLAN_ZONE_COUNT] = [
    MENU_ZONE_PLAN,
    TaskLayoutZonePlan {
        legacy_name: LEFT_TOP_ZONE,
        panels: &[NODES_PANEL],
        active_panel: NODES_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: LEFT_MIDDLE_ZONE,
        panels: &[MAIN_CONTENT_PANEL],
        active_panel: MAIN_CONTENT_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: CENTER_ZONE,
        panels: &[NICKEL_PREVIEW_PANEL, CONFIG_PANEL],
        active_panel: NICKEL_PREVIEW_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: RIGHT_TOP_ZONE,
        panels: &[FLOW_VIEW_PANEL, MAIN_CONTENT_PANEL],
        active_panel: FLOW_VIEW_PANEL,
    },
    TaskLayoutZonePlan {
        legacy_name: RIGHT_MIDDLE_ZONE,
        panels: &[
            TRANSFORMATIONS_PANEL,
            VALIDATION_RULES_PANEL,
            VALIDATION_RESULTS_PANEL,
        ],
        active_panel: TRANSFORMATIONS_PANEL,
    },
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskLayoutPreset {
    Build,
    Inspect,
    Validate,
    SourceReview,
}

impl TaskLayoutPreset {
    pub const fn all() -> [Self; TASK_PRESET_COUNT] {
        TASK_PRESETS
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Build => BUILD_PRESET_NAME,
            Self::Inspect => INSPECT_PRESET_NAME,
            Self::Validate => VALIDATE_PRESET_NAME,
            Self::SourceReview => SOURCE_REVIEW_PRESET_NAME,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Build => BUILD_PRESET_LABEL,
            Self::Inspect => INSPECT_PRESET_LABEL,
            Self::Validate => VALIDATE_PRESET_LABEL,
            Self::SourceReview => SOURCE_REVIEW_PRESET_LABEL,
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Build => BUILD_PRESET_DESCRIPTION,
            Self::Inspect => INSPECT_PRESET_DESCRIPTION,
            Self::Validate => VALIDATE_PRESET_DESCRIPTION,
            Self::SourceReview => SOURCE_REVIEW_PRESET_DESCRIPTION,
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::Build => BUILD_PRESET_ICON,
            Self::Inspect => INSPECT_PRESET_ICON,
            Self::Validate => VALIDATE_PRESET_ICON,
            Self::SourceReview => SOURCE_REVIEW_PRESET_ICON,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskLayoutZonePlan {
    pub legacy_name: &'static str,
    pub panels: &'static [&'static str],
    pub active_panel: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TaskLayoutRatios {
    pub menu_bar: f32,
    pub left_sidebar: f32,
    pub center: f32,
    pub left_stack: f32,
    pub right_stack: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SidebarPreference {
    pub left: bool,
    pub right: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TaskLayoutPlan {
    pub preset: TaskLayoutPreset,
    pub label: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    pub zones: &'static [TaskLayoutZonePlan],
    pub ratios: TaskLayoutRatios,
    pub sidebars: SidebarPreference,
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum TaskLayoutError {
    #[error("Unknown task layout preset '{0}'")]
    UnknownPreset(String),
    #[error("Task layout preset '{preset}' references missing panel '{panel}'")]
    MissingPanel {
        preset: &'static str,
        panel: &'static str,
    },
    #[error("Task layout preset '{preset}' has invalid active panel '{panel}' in zone '{zone}'")]
    InvalidActivePanel {
        preset: &'static str,
        zone: &'static str,
        panel: &'static str,
    },
    #[error("Task layout preset '{preset}' is missing zone '{zone}'")]
    MissingZone {
        preset: &'static str,
        zone: &'static str,
    },
}

pub fn parse_task_layout_preset(name: &str) -> Result<TaskLayoutPreset, TaskLayoutError> {
    match name {
        BUILD_PRESET_NAME => Ok(TaskLayoutPreset::Build),
        INSPECT_PRESET_NAME => Ok(TaskLayoutPreset::Inspect),
        VALIDATE_PRESET_NAME => Ok(TaskLayoutPreset::Validate),
        SOURCE_REVIEW_PRESET_NAME => Ok(TaskLayoutPreset::SourceReview),
        other => Err(TaskLayoutError::UnknownPreset(other.to_string())),
    }
}

pub const fn required_task_panel_ids() -> [&'static str; REQUIRED_PANEL_COUNT] {
    REQUIRED_PANELS
}

pub fn task_layout_plan(preset: TaskLayoutPreset) -> TaskLayoutPlan {
    match preset {
        TaskLayoutPreset::Build => TaskLayoutPlan {
            preset,
            label: BUILD_PRESET_LABEL,
            description: BUILD_PRESET_DESCRIPTION,
            icon: BUILD_PRESET_ICON,
            zones: &BUILD_ZONES,
            ratios: TaskLayoutRatios {
                menu_bar: MENU_BAR_RATIO,
                left_sidebar: BUILD_LEFT_SIDEBAR_RATIO,
                center: BUILD_CENTER_RATIO,
                left_stack: BALANCED_VERTICAL_SPLIT_RATIO,
                right_stack: BALANCED_VERTICAL_SPLIT_RATIO,
            },
            sidebars: SidebarPreference {
                left: true,
                right: true,
            },
        },
        TaskLayoutPreset::Inspect => TaskLayoutPlan {
            preset,
            label: INSPECT_PRESET_LABEL,
            description: INSPECT_PRESET_DESCRIPTION,
            icon: INSPECT_PRESET_ICON,
            zones: &INSPECT_ZONES,
            ratios: TaskLayoutRatios {
                menu_bar: MENU_BAR_RATIO,
                left_sidebar: INSPECT_LEFT_SIDEBAR_RATIO,
                center: INSPECT_CENTER_RATIO,
                left_stack: BALANCED_VERTICAL_SPLIT_RATIO,
                right_stack: BALANCED_VERTICAL_SPLIT_RATIO,
            },
            sidebars: SidebarPreference {
                left: false,
                right: false,
            },
        },
        TaskLayoutPreset::Validate => TaskLayoutPlan {
            preset,
            label: VALIDATE_PRESET_LABEL,
            description: VALIDATE_PRESET_DESCRIPTION,
            icon: VALIDATE_PRESET_ICON,
            zones: &VALIDATE_ZONES,
            ratios: TaskLayoutRatios {
                menu_bar: MENU_BAR_RATIO,
                left_sidebar: VALIDATE_LEFT_SIDEBAR_RATIO,
                center: VALIDATE_CENTER_RATIO,
                left_stack: BALANCED_VERTICAL_SPLIT_RATIO,
                right_stack: BALANCED_VERTICAL_SPLIT_RATIO,
            },
            sidebars: SidebarPreference {
                left: false,
                right: true,
            },
        },
        TaskLayoutPreset::SourceReview => TaskLayoutPlan {
            preset,
            label: SOURCE_REVIEW_PRESET_LABEL,
            description: SOURCE_REVIEW_PRESET_DESCRIPTION,
            icon: SOURCE_REVIEW_PRESET_ICON,
            zones: &SOURCE_REVIEW_ZONES,
            ratios: TaskLayoutRatios {
                menu_bar: MENU_BAR_RATIO,
                left_sidebar: SOURCE_REVIEW_LEFT_SIDEBAR_RATIO,
                center: SOURCE_REVIEW_CENTER_RATIO,
                left_stack: BALANCED_VERTICAL_SPLIT_RATIO,
                right_stack: BALANCED_VERTICAL_SPLIT_RATIO,
            },
            sidebars: SidebarPreference {
                left: false,
                right: true,
            },
        },
    }
}

pub fn validated_task_layout_plan(
    preset: TaskLayoutPreset,
    available_panels: &[&str],
) -> Result<TaskLayoutPlan, TaskLayoutError> {
    let plan = task_layout_plan(preset);
    validate_task_layout_plan(&plan, available_panels)?;
    Ok(plan)
}

pub fn validate_task_layout_plan(
    plan: &TaskLayoutPlan,
    available_panels: &[&str],
) -> Result<(), TaskLayoutError> {
    debug_assert_ne!(available_panels.len(), 0);
    debug_assert_eq!(plan.zones.len(), PLAN_ZONE_COUNT);

    for zone in plan.zones {
        validate_zone_panels(plan, zone, available_panels)?;
        validate_active_panel(plan, zone)?;
    }

    Ok(())
}

pub fn build_task_layout_tree(plan: &TaskLayoutPlan) -> Result<LayoutTree, TaskLayoutError> {
    let menu = zone_node(required_zone(plan, MENU_ZONE)?);
    let left_top = zone_node(required_zone(plan, LEFT_TOP_ZONE)?);
    let left_middle = zone_node(required_zone(plan, LEFT_MIDDLE_ZONE)?);
    let center = zone_node(required_zone(plan, CENTER_ZONE)?);
    let right_top = zone_node(required_zone(plan, RIGHT_TOP_ZONE)?);
    let right_middle = zone_node(required_zone(plan, RIGHT_MIDDLE_ZONE)?);

    let left = split_node(
        LEFT_SPLIT_ID,
        SplitDirection::Vertical,
        plan.ratios.left_stack,
        left_top,
        left_middle,
    );
    let right = split_node(
        RIGHT_SPLIT_ID,
        SplitDirection::Vertical,
        plan.ratios.right_stack,
        right_top,
        right_middle,
    );
    let center_right = split_node(
        CENTER_RIGHT_SPLIT_ID,
        SplitDirection::Horizontal,
        plan.ratios.center,
        center,
        right,
    );
    let main = split_node(
        MAIN_SPLIT_ID,
        SplitDirection::Horizontal,
        plan.ratios.left_sidebar,
        left,
        center_right,
    );
    let root = split_node(
        ROOT_SPLIT_ID,
        SplitDirection::Vertical,
        plan.ratios.menu_bar,
        menu,
        main,
    );

    Ok(LayoutTree::from_root(root))
}

fn validate_zone_panels(
    plan: &TaskLayoutPlan,
    zone: &TaskLayoutZonePlan,
    available_panels: &[&str],
) -> Result<(), TaskLayoutError> {
    for panel in zone.panels {
        if !available_panels.contains(panel) {
            return Err(TaskLayoutError::MissingPanel {
                preset: plan.preset.name(),
                panel,
            });
        }
    }
    Ok(())
}

fn validate_active_panel(
    plan: &TaskLayoutPlan,
    zone: &TaskLayoutZonePlan,
) -> Result<(), TaskLayoutError> {
    if zone.panels.contains(&zone.active_panel) {
        return Ok(());
    }

    Err(TaskLayoutError::InvalidActivePanel {
        preset: plan.preset.name(),
        zone: zone.legacy_name,
        panel: zone.active_panel,
    })
}

fn required_zone(
    plan: &TaskLayoutPlan,
    legacy_name: &'static str,
) -> Result<&'static TaskLayoutZonePlan, TaskLayoutError> {
    plan.zones
        .iter()
        .find(|zone| zone.legacy_name == legacy_name)
        .ok_or(TaskLayoutError::MissingZone {
            preset: plan.preset.name(),
            zone: legacy_name,
        })
}

fn split_node(
    id: &'static str,
    direction: SplitDirection,
    ratio: f32,
    first: LayoutNode,
    second: LayoutNode,
) -> LayoutNode {
    debug_assert_ne!(id.len(), 0);
    debug_assert!(ratio.is_finite());

    LayoutNode::Split {
        id: NodeId::from_string(id),
        direction,
        ratio,
        first: Box::new(first),
        second: Box::new(second),
    }
}

fn zone_node(plan: &TaskLayoutZonePlan) -> LayoutNode {
    debug_assert_ne!(plan.legacy_name.len(), 0);
    debug_assert_ne!(plan.panels.len(), 0);
    debug_assert!(plan.panels.contains(&plan.active_panel));

    let mut content = ZoneContent::new();
    for panel in plan.panels {
        content.add_panel((*panel).to_string());
    }
    content.set_active_panel(Some(plan.active_panel.to_string()));
    content.metadata.insert(
        LEGACY_NAME_METADATA_KEY.to_string(),
        plan.legacy_name.to_string(),
    );

    LayoutNode::Zone {
        id: NodeId::from_string(plan.legacy_name),
        content,
        constraints: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INVALID_PRESET_NAME: &str = "invalid-layout";
    const EXPECTED_ZONE_COUNT: usize = PLAN_ZONE_COUNT;
    const FIRST_PANEL_INDEX: usize = 0;

    fn catalog_panel_ids() -> [&'static str; REQUIRED_PANEL_COUNT] {
        crate::services::panel::content::available_panel_ids()
    }

    #[test]
    fn task_layout_plans_are_deterministic_for_every_preset() {
        for preset in TaskLayoutPreset::all() {
            let left = task_layout_plan(preset);
            let right = task_layout_plan(preset);

            assert_eq!(left, right);
            assert_eq!(left.zones.len(), EXPECTED_ZONE_COUNT);
            assert!(left.zones.iter().all(|zone| !zone.legacy_name.is_empty()));
            assert!(left
                .zones
                .iter()
                .all(|zone| zone.panels.contains(&zone.active_panel)));
        }
    }

    #[test]
    fn every_task_layout_plan_validates_against_panel_catalog() {
        let available = catalog_panel_ids();

        for preset in TaskLayoutPreset::all() {
            let plan = validated_task_layout_plan(preset, &available)
                .expect("task preset should validate against the panel catalog");

            assert_eq!(plan.preset, preset);
        }
    }

    #[test]
    fn invalid_task_layout_name_is_rejected() {
        let error = parse_task_layout_preset(INVALID_PRESET_NAME)
            .expect_err("unknown task preset should fail closed");

        assert!(matches!(error, TaskLayoutError::UnknownPreset(_)));
    }

    #[test]
    fn missing_panel_catalog_entry_is_rejected() {
        let mut available = catalog_panel_ids().to_vec();
        available.remove(FIRST_PANEL_INDEX);
        let plan = task_layout_plan(TaskLayoutPreset::Build);

        let error = validate_task_layout_plan(&plan, &available)
            .expect_err("missing panel should fail closed");

        assert!(matches!(error, TaskLayoutError::MissingPanel { .. }));
    }

    #[test]
    fn built_task_layout_tree_preserves_active_panels_and_legacy_names() {
        let available = catalog_panel_ids();

        for preset in TaskLayoutPreset::all() {
            let plan = validated_task_layout_plan(preset, &available)
                .expect("task preset should validate against the panel catalog");
            let tree = build_task_layout_tree(&plan).expect("task tree should build");
            let adapter = docking_layout::flexible_layout::FlexibleLayoutAdapter::from_tree(tree);

            for zone in plan.zones {
                let content = adapter
                    .get_zone_content(zone.legacy_name)
                    .expect("task layout should expose legacy zone lookup");
                let planned_panels: Vec<String> = zone
                    .panels
                    .iter()
                    .map(|panel| (*panel).to_string())
                    .collect();
                assert_eq!(content.panels, planned_panels);
                assert_eq!(content.active_panel.as_deref(), Some(zone.active_panel));
            }
        }
    }
}
