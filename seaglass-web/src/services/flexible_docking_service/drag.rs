//! Drag/drop operation shell for flexible docking.

use dioxus::prelude::{ReadableExt, WritableExt};

impl super::FlexibleDockingService {
    /// Start dragging a panel.
    pub fn start_drag(&mut self, state: docking_layout::gesture::DragState) {
        tracing::debug!(
            "Starting drag for panel: {:?} from zone: {:?}",
            state.panel_id,
            state.original_zone
        );

        let adapter = self.adapter.read();
        if let Some(actual_zone) = adapter.find_panel_zone(&state.panel_id) {
            tracing::debug!(
                "  Panel {} is actually in zone: {}",
                state.panel_id,
                actual_zone
            );

            if let Some(zone_content) = adapter.get_zone_content(&actual_zone) {
                tracing::debug!("  Zone {} panels: {:?}", actual_zone, zone_content.panels);
            }
        } else {
            tracing::warn!("Panel {} not found in any zone!", state.panel_id);
        }

        self.drag_state.set(Some(state));
    }

    /// Update drag position.
    pub fn update_drag_position(&mut self, x: f32, y: f32) {
        if let Some(drag) = self.drag_state.peek().as_ref() {
            let ghost_x = x - drag.offset_x;
            let ghost_y = y - drag.offset_y;
            self.drag_ghost_position.set(Some((ghost_x, ghost_y)));
        }
    }

    /// End drag operation. Idempotent and safe to call multiple times.
    pub fn end_drag(&mut self) {
        if let Some(drag) = self.drag_state.peek().as_ref() {
            tracing::debug!("end_drag: clearing drag for panel: {:?}", drag.panel_id);
        }
        self.drag_state.set(None);
        self.drag_ghost_position.set(None);
    }

    /// Handle drop operation.
    pub fn handle_drop(
        &mut self,
        target: docking_layout::gesture::DropTarget,
    ) -> Result<(), super::FlexibleDockingError> {
        tracing::debug!(
            "Handling drop: target_zone={:?}, position={:?}, insert_index={:?}",
            target.zone_id,
            target.position,
            target.insert_index
        );

        self.drag_ghost_position.set(None);
        let Some(drag) = self.drag_state.take() else {
            tracing::debug!("No drag state found during drop");
            return Ok(());
        };

        tracing::debug!(
            "  Panel {:?} being moved from {:?} to {:?}",
            drag.panel_id,
            drag.original_zone,
            target.zone_id
        );

        if is_same_zone_drop(&drag, &target) {
            tracing::debug!("Source and target zones are the same, skipping move");
            return Ok(());
        }

        self.log_target_zone_before_move(&target.zone_id);
        let target_zone_id = self.resolve_target_zone_id(&target)?;
        tracing::debug!("  Resolved target zone ID: {:?}", target_zone_id);
        self.execute_panel_move(drag.panel_id.clone(), target_zone_id, target.insert_index)?;
        self.increment_layout_generation();
        self.log_drop_result(&target);

        Ok(())
    }

    fn log_target_zone_before_move(&self, target_zone: &str) {
        let adapter_read = self.adapter.read();
        if let Some(target_zone_content) = adapter_read.get_zone_content(target_zone) {
            tracing::debug!(
                "  Target zone {} has panels before move: {:?}",
                target_zone,
                target_zone_content.panels
            );
        }
    }

    fn resolve_target_zone_id(
        &self,
        target: &docking_layout::gesture::DropTarget,
    ) -> Result<docking_layout::flexible_layout::NodeId, super::FlexibleDockingError> {
        self.adapter
            .read()
            .get_zone_id(&target.zone_id)
            .cloned()
            .ok_or_else(|| {
                tracing::error!("Target zone '{}' not found in adapter", target.zone_id);
                super::FlexibleDockingError::ZoneNotFound(target.zone_id.clone())
            })
    }

    fn execute_panel_move(
        &mut self,
        panel_id: String,
        target_zone_id: docking_layout::flexible_layout::NodeId,
        insert_index: Option<u32>,
    ) -> Result<(), super::FlexibleDockingError> {
        let operation = docking_layout::flexible_layout::LayoutOperation::MovePanel {
            panel_id,
            target_zone_id,
            insert_index,
        };
        let mut adapter = self.adapter.write();
        let mut executor = self.executor.write();

        tracing::debug!("  Executing operation: {:?}", operation);
        executor.execute(operation, &mut adapter.tree)?;
        adapter.build_mappings();
        tracing::debug!("Adapter mappings rebuilt after panel move");

        Ok(())
    }

    fn log_drop_result(&self, target: &docking_layout::gesture::DropTarget) {
        tracing::debug!("Panel move successful!");
        let adapter = self.adapter.read();

        if let Some(target_zone_content) = adapter.get_zone_content(&target.zone_id) {
            tracing::debug!(
                "Target zone {} after move: panels={:?}, active={:?}",
                target.zone_id,
                target_zone_content.panels,
                target_zone_content.active_panel
            );
        }

        tracing::debug!("All zones after move:");
        for zone_name in adapter.get_legacy_zones() {
            if let Some(zone_content) = adapter.get_zone_content(&zone_name) {
                tracing::debug!(
                    "  Zone {}: panels={:?}, active={:?}",
                    zone_name,
                    zone_content.panels,
                    zone_content.active_panel
                );
            }
        }
    }
}

fn is_same_zone_drop(
    drag: &docking_layout::gesture::DragState,
    target: &docking_layout::gesture::DropTarget,
) -> bool {
    drag.original_zone.as_ref() == Some(&target.zone_id)
}
