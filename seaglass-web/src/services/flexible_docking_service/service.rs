//! DockingService trait implementation for FlexibleDockingService.
//! Mechanical delegation layer maps trait methods to inherent methods.

use dioxus::prelude::ReadableExt;

impl seaglass_ui::traits::DockingService for super::FlexibleDockingService {
    fn start_drag(&mut self, state: docking_layout::gesture::DragState) {
        super::FlexibleDockingService::start_drag(self, state);
    }

    fn update_drag_position(&mut self, x: f32, y: f32) {
        super::FlexibleDockingService::update_drag_position(self, x, y);
    }

    fn end_drag(&mut self) {
        super::FlexibleDockingService::end_drag(self);
    }

    fn handle_drop(
        &mut self,
        target: docking_layout::gesture::DropTarget,
    ) -> Result<(), seaglass_ui::traits::DockingError> {
        super::FlexibleDockingService::handle_drop(self, target).map_err(operation_failed)
    }

    fn drag_state(&self) -> Option<docking_layout::gesture::DragState> {
        self.drag_state.read().clone()
    }

    fn drag_ghost_position(&self) -> Option<(f32, f32)> {
        *self.drag_ghost_position.read()
    }

    fn set_active_panel(
        &mut self,
        zone_id: String,
        panel_id: String,
    ) -> Result<(), seaglass_ui::traits::DockingError> {
        super::FlexibleDockingService::set_active_panel(self, zone_id, panel_id)
            .map_err(operation_failed)
    }

    fn float_panel(
        &mut self,
        panel_id: &str,
        x: f32,
        y: f32,
    ) -> Result<(), seaglass_ui::traits::DockingError> {
        super::FlexibleDockingService::float_panel(self, panel_id, x, y).map_err(operation_failed)
    }

    fn dock_floating_panel(
        &mut self,
        panel_id: &str,
        zone_id: &str,
    ) -> Result<(), seaglass_ui::traits::DockingError> {
        super::FlexibleDockingService::dock_floating_panel(self, panel_id, zone_id)
            .map_err(operation_failed)
    }

    fn find_panel_zone(&self, panel_id: &str) -> Option<String> {
        super::FlexibleDockingService::find_panel_zone(self, panel_id)
    }

    fn add_panel_config(&mut self, config: docking_layout::panels::PanelConfig) {
        super::FlexibleDockingService::add_panel_config(self, config);
    }

    fn get_panel_configs(
        &self,
    ) -> std::collections::HashMap<String, docking_layout::panels::PanelConfig> {
        self.panel_configs.read().clone()
    }

    fn get_panel_config(&self, panel_id: &str) -> Option<docking_layout::panels::PanelConfig> {
        self.panel_configs.read().get(panel_id).cloned()
    }

    fn get_zone_ids(&self) -> Vec<String> {
        super::FlexibleDockingService::get_zone_ids(self)
    }

    fn get_zone_content(
        &self,
        zone_id: &str,
    ) -> Option<docking_layout::flexible_layout::ZoneContent> {
        self.adapter.read().get_zone_content(zone_id).cloned()
    }

    fn is_zone_visible(&self, zone_name: &str) -> bool {
        super::FlexibleDockingService::is_zone_visible(self, zone_name)
    }

    fn get_zone_node_id(&self, zone_name: &str) -> Option<docking_layout::flexible_layout::NodeId> {
        self.adapter.read().get_zone_id(zone_name).cloned()
    }

    fn execute_operation(
        &mut self,
        operation: docking_layout::flexible_layout::LayoutOperation,
    ) -> Result<(), seaglass_ui::traits::DockingError> {
        super::FlexibleDockingService::execute_operation(self, operation).map_err(operation_failed)
    }

    fn create_zone(
        &mut self,
        parent_zone_id: &str,
        direction: docking_layout::flexible_layout::SplitDirection,
        ratio: f32,
        new_zone_first: bool,
    ) -> Result<String, seaglass_ui::traits::DockingError> {
        super::FlexibleDockingService::create_zone(
            self,
            parent_zone_id,
            direction,
            ratio,
            new_zone_first,
        )
        .map_err(operation_failed)
    }

    fn split_zone(
        &mut self,
        zone_id: &str,
        direction: docking_layout::flexible_layout::SplitDirection,
        ratio: f32,
    ) -> Result<String, seaglass_ui::traits::DockingError> {
        super::FlexibleDockingService::split_zone(self, zone_id, direction, ratio)
            .map_err(operation_failed)
    }

    fn toggle_sidebar(&mut self, side: seaglass_ui::traits::SidebarSide) {
        let local_side = match side {
            seaglass_ui::traits::SidebarSide::Left => super::SidebarSide::Left,
            seaglass_ui::traits::SidebarSide::Right => super::SidebarSide::Right,
            seaglass_ui::traits::SidebarSide::Both => super::SidebarSide::Both,
        };
        super::FlexibleDockingService::toggle_sidebar(self, local_side);
    }

    fn is_left_sidebar_visible(&self) -> bool {
        *self.left_sidebar_visible.read()
    }

    fn is_right_sidebar_visible(&self) -> bool {
        *self.right_sidebar_visible.read()
    }

    fn undo(&mut self) -> Result<(), seaglass_ui::traits::DockingError> {
        super::FlexibleDockingService::undo(self).map_err(operation_failed)
    }

    fn redo(&mut self) -> Result<(), seaglass_ui::traits::DockingError> {
        super::FlexibleDockingService::redo(self).map_err(operation_failed)
    }

    fn can_undo(&self) -> bool {
        super::FlexibleDockingService::can_undo(self)
    }

    fn can_redo(&self) -> bool {
        super::FlexibleDockingService::can_redo(self)
    }

    fn get_rendered_layout(&self) -> Option<docking_layout::flexible_layout::RenderedLayout> {
        self.rendered_layout.read().clone()
    }

    fn update_rendered_layout(&mut self, viewport_width: f32, viewport_height: f32) {
        super::FlexibleDockingService::update_rendered_layout(
            self,
            viewport_width,
            viewport_height,
        );
    }

    fn layout_generation(&self) -> u32 {
        *self.layout_generation.read()
    }

    fn save_layout(&self) -> Result<String, seaglass_ui::traits::DockingError> {
        super::FlexibleDockingService::save_layout(self).map_err(operation_failed)
    }

    fn load_layout(&mut self, json: &str) -> Result<(), seaglass_ui::traits::DockingError> {
        super::FlexibleDockingService::load_layout(self, json).map_err(operation_failed)
    }
}

fn operation_failed(error: super::FlexibleDockingError) -> seaglass_ui::traits::DockingError {
    seaglass_ui::traits::DockingError::OperationFailed(error.to_string())
}
