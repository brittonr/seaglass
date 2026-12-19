//! Zone creation, splitting, and sidebar visibility.

use dioxus::prelude::{ReadableExt, WritableExt};

struct CreateZonePlan {
    zone_id: docking_layout::flexible_layout::NodeId,
    split_id: docking_layout::flexible_layout::NodeId,
    parent_id: docking_layout::flexible_layout::NodeId,
    direction: docking_layout::flexible_layout::SplitDirection,
    ratio: f32,
    new_zone_first: bool,
}

struct SplitZonePlan {
    zone_id: docking_layout::flexible_layout::NodeId,
    new_zone_id: docking_layout::flexible_layout::NodeId,
    split_id: docking_layout::flexible_layout::NodeId,
    direction: docking_layout::flexible_layout::SplitDirection,
    ratio: f32,
}

impl super::FlexibleDockingService {
    /// Toggle sidebar visibility.
    pub fn toggle_sidebar(&mut self, side: super::SidebarSide) {
        match side {
            super::SidebarSide::Left => {
                let is_left_visible = *self.left_sidebar_visible.read();
                self.left_sidebar_visible.set(!is_left_visible);
            }
            super::SidebarSide::Right => {
                let is_right_visible = *self.right_sidebar_visible.read();
                self.right_sidebar_visible.set(!is_right_visible);
            }
            super::SidebarSide::Both => {
                let visibility = SidebarVisibility {
                    left: *self.left_sidebar_visible.read(),
                    right: *self.right_sidebar_visible.read(),
                };
                let should_show_both = should_show_both_sidebars(visibility);
                self.left_sidebar_visible.set(should_show_both);
                self.right_sidebar_visible.set(should_show_both);
            }
        }

        self.increment_layout_generation();
    }

    /// Check if a zone should be visible based on sidebar visibility settings.
    pub fn is_zone_visible(&self, zone_name: &str) -> bool {
        zone_visibility(
            zone_name,
            SidebarVisibility {
                left: *self.left_sidebar_visible.read(),
                right: *self.right_sidebar_visible.read(),
            },
        )
    }

    /// Create a new empty zone.
    pub fn create_zone(
        &mut self,
        parent_zone_id: &str,
        direction: docking_layout::flexible_layout::SplitDirection,
        ratio: f32,
        new_zone_first: bool,
    ) -> Result<String, super::FlexibleDockingError> {
        let parent_id = self
            .adapter
            .read()
            .get_zone_id(parent_zone_id)
            .cloned()
            .ok_or_else(|| super::FlexibleDockingError::ZoneNotFound(parent_zone_id.to_string()))?;
        let (new_zone_id, split_id) = crate::ids::docking_zone_and_split_ids();
        let operation = create_zone_operation(CreateZonePlan {
            zone_id: new_zone_id.clone(),
            split_id,
            parent_id,
            direction,
            ratio,
            new_zone_first,
        });
        let mut adapter = self.adapter.write();
        let mut executor = self.executor.write();

        executor.execute(operation, &mut adapter.tree)?;
        let legacy_zone_name = register_legacy_lookup(&mut adapter, &new_zone_id)?;
        drop(executor);
        drop(adapter);
        self.increment_layout_generation();

        Ok(legacy_zone_name)
    }

    /// Split a zone. Unlike `create_zone`, returns the raw new `NodeId` and registers no
    /// `legacy_name`, so `get_zone_id` cannot find it by name; the only caller ignores the id.
    pub fn split_zone(
        &mut self,
        zone_id: &str,
        direction: docking_layout::flexible_layout::SplitDirection,
        ratio: f32,
    ) -> Result<String, super::FlexibleDockingError> {
        let zone_node_id = self
            .adapter
            .read()
            .get_zone_id(zone_id)
            .cloned()
            .ok_or_else(|| super::FlexibleDockingError::ZoneNotFound(zone_id.to_string()))?;
        let (new_zone_id, split_id) = crate::ids::docking_zone_and_split_ids();
        let operation = split_zone_operation(SplitZonePlan {
            zone_id: zone_node_id,
            new_zone_id: new_zone_id.clone(),
            split_id,
            direction,
            ratio,
        });
        let mut adapter = self.adapter.write();
        let mut executor = self.executor.write();

        executor.execute(operation, &mut adapter.tree)?;
        adapter.build_mappings();
        drop(executor);
        drop(adapter);
        self.increment_layout_generation();

        Ok(new_zone_id.0)
    }
}

fn create_zone_operation(plan: CreateZonePlan) -> docking_layout::flexible_layout::LayoutOperation {
    debug_assert!(!plan.zone_id.0.is_empty());
    debug_assert!(!plan.split_id.0.is_empty());
    debug_assert!(!plan.parent_id.0.is_empty());
    docking_layout::flexible_layout::LayoutOperation::CreateZone {
        zone_id: plan.zone_id,
        split_id: plan.split_id,
        parent_id: plan.parent_id,
        position: docking_layout::flexible_layout::operations::ZonePosition::AsSibling {
            direction: plan.direction,
            ratio: plan.ratio,
            new_zone_first: plan.new_zone_first,
        },
    }
}

fn split_zone_operation(plan: SplitZonePlan) -> docking_layout::flexible_layout::LayoutOperation {
    debug_assert!(!plan.zone_id.0.is_empty());
    debug_assert!(!plan.new_zone_id.0.is_empty());
    debug_assert!(!plan.split_id.0.is_empty());
    docking_layout::flexible_layout::LayoutOperation::SplitZone {
        zone_id: plan.zone_id,
        new_zone_id: plan.new_zone_id,
        split_id: plan.split_id,
        direction: plan.direction,
        ratio: plan.ratio,
        new_zone_first: false,
    }
}

fn register_legacy_lookup(
    adapter: &mut docking_layout::flexible_layout::FlexibleLayoutAdapter,
    zone_id: &docking_layout::flexible_layout::NodeId,
) -> Result<String, super::FlexibleDockingError> {
    debug_assert!(!zone_id.0.is_empty());
    debug_assert!(zone_id.0.len() <= zone_id.0.capacity());

    let zone = adapter
        .tree
        .find_zone_mut(zone_id)
        .ok_or_else(|| super::FlexibleDockingError::ZoneNotFound(zone_id.0.clone()))?;
    let content = zone.zone_content_mut().ok_or_else(|| {
        super::FlexibleDockingError::LayoutOperation(format!(
            "Zone {} is not a content zone",
            zone_id.0
        ))
    })?;
    let legacy_name = content
        .metadata
        .get("legacy_name")
        .cloned()
        .unwrap_or_else(|| zone_id.0.clone());
    content
        .metadata
        .insert("legacy_name".to_string(), legacy_name.clone());
    adapter.build_mappings();

    let mapped_zone_id = adapter
        .get_zone_id(&legacy_name)
        .cloned()
        .ok_or_else(|| super::FlexibleDockingError::ZoneNotFound(legacy_name.clone()))?;
    if mapped_zone_id != *zone_id {
        return Err(super::FlexibleDockingError::IntegrationError(format!(
            "Legacy name {legacy_name} mapped to {}, expected {}",
            mapped_zone_id.0, zone_id.0
        )));
    }

    Ok(legacy_name)
}

#[derive(Clone, Copy)]
struct SidebarVisibility {
    left: bool,
    right: bool,
}

fn should_show_both_sidebars(visibility: SidebarVisibility) -> bool {
    !(visibility.left || visibility.right)
}

fn zone_visibility(zone_name: &str, visibility: SidebarVisibility) -> bool {
    if zone_name.starts_with("left_") {
        return visibility.left;
    }
    if zone_name.starts_with("right_") {
        return visibility.right;
    }
    true
}

#[cfg(test)]
mod tests {
    const EQUAL_SPLIT_RATIO: f32 = 0.5;

    #[test]
    fn zone_visibility_keeps_center_visible_when_sidebars_are_hidden() {
        assert!(super::zone_visibility(
            "center",
            super::SidebarVisibility {
                left: false,
                right: false,
            }
        ));
    }

    #[test]
    fn zone_visibility_hides_left_zone_when_left_sidebar_is_hidden() {
        assert!(!super::zone_visibility(
            "left_top",
            super::SidebarVisibility {
                left: false,
                right: true,
            }
        ));
    }

    #[test]
    fn legacy_lookup_creates_lookup_for_new_zone() {
        let tree = seaglass_ui_model::docking::default_flexible_layout()
            .expect("product default should build");
        let mut adapter = docking_layout::flexible_layout::FlexibleLayoutAdapter::from_tree(tree);
        let parent_id = adapter
            .get_zone_id("center")
            .cloned()
            .expect("default layout should expose center zone");
        let new_zone_id = docking_layout::flexible_layout::NodeId::from_string("zone_test");
        let split_id = docking_layout::flexible_layout::NodeId::from_string("split_test");
        let mut executor = docking_layout::flexible_layout::LayoutOperationExecutor::new();

        executor
            .execute(
                docking_layout::flexible_layout::LayoutOperation::CreateZone {
                    zone_id: new_zone_id.clone(),
                    split_id,
                    parent_id,
                    position:
                        docking_layout::flexible_layout::operations::ZonePosition::AsSibling {
                            direction: docking_layout::flexible_layout::SplitDirection::Horizontal,
                            ratio: EQUAL_SPLIT_RATIO,
                            new_zone_first: false,
                        },
                },
                &mut adapter.tree,
            )
            .expect("create zone operation should succeed");

        let legacy_name = super::register_legacy_lookup(&mut adapter, &new_zone_id)
            .expect("new zone should get a legacy lookup name");

        assert_eq!(legacy_name, new_zone_id.0);
        assert_eq!(adapter.get_zone_id(&legacy_name), Some(&new_zone_id));
        assert!(adapter.get_zone_content(&legacy_name).is_some());
    }

    #[test]
    fn legacy_lookup_rejects_missing_zone() {
        let tree = seaglass_ui_model::docking::default_flexible_layout()
            .expect("product default should build");
        let mut adapter = docking_layout::flexible_layout::FlexibleLayoutAdapter::from_tree(tree);
        let missing_zone_id = docking_layout::flexible_layout::NodeId::from_string("zone_missing");

        let error = super::register_legacy_lookup(&mut adapter, &missing_zone_id)
            .expect_err("missing zone should be rejected");

        assert!(matches!(
            error,
            crate::services::flexible_docking_service::FlexibleDockingError::ZoneNotFound(_)
        ));
    }
}
