//! Service shell methods for construction, state, persistence, and panel placement.

use dioxus::prelude::{ReadableExt, WritableExt};

const DEFAULT_TASK_LAYOUT_PRESET: super::task_presets::TaskLayoutPreset =
    super::task_presets::TaskLayoutPreset::Build;

impl super::FlexibleDockingService {
    fn from_adapter(adapter: docking_layout::flexible_layout::FlexibleLayoutAdapter) -> Self {
        Self::from_adapter_with_sidebars(adapter, true, true)
    }

    fn from_adapter_with_sidebars(
        adapter: docking_layout::flexible_layout::FlexibleLayoutAdapter,
        left_sidebar_visible: bool,
        right_sidebar_visible: bool,
    ) -> Self {
        Self {
            adapter: dioxus::prelude::Signal::new(adapter),
            executor: dioxus::prelude::Signal::new(
                docking_layout::flexible_layout::LayoutOperationExecutor::new(),
            ),
            drag_state: dioxus::prelude::Signal::new(None),
            drag_ghost_position: dioxus::prelude::Signal::new(None),
            panel_configs: dioxus::prelude::Signal::new(std::collections::HashMap::new()),
            layout_generation: dioxus::prelude::Signal::new(0),
            rendered_layout: dioxus::prelude::Signal::new(None),
            left_sidebar_visible: dioxus::prelude::Signal::new(left_sidebar_visible),
            right_sidebar_visible: dioxus::prelude::Signal::new(right_sidebar_visible),
        }
    }

    /// Create a new flexible docking service with the first-run task layout.
    pub fn new() -> Result<Self, super::FlexibleDockingError> {
        let plan = default_task_layout_plan()?;
        let tree = super::task_presets::build_task_layout_tree(&plan)?;
        let adapter = docking_layout::flexible_layout::FlexibleLayoutAdapter::from_tree(tree);

        Ok(Self::from_adapter_with_sidebars(
            adapter,
            plan.sidebars.left,
            plan.sidebars.right,
        ))
    }

    /// Create a safe fallback service when persisted or derived layout state is invalid.
    pub fn fallback() -> Self {
        Self::from_adapter(
            docking_layout::flexible_layout::FlexibleLayoutAdapter::from_tree(
                docking_layout::flexible_layout::LayoutTree::new(),
            ),
        )
    }

    /// Create from legacy state for migration.
    pub fn from_legacy(
        legacy_state: &docking_layout::flexible_layout::LegacyZoneState,
    ) -> Result<Self, super::FlexibleDockingError> {
        let adapter = seaglass_ui_model::docking::adapter_from_legacy(legacy_state)
            .map_err(|error| super::FlexibleDockingError::IntegrationError(error.to_string()))?;
        Ok(Self::from_adapter(adapter))
    }

    /// Add a panel configuration.
    pub fn add_panel_config(&mut self, config: docking_layout::panels::PanelConfig) {
        self.panel_configs.write().insert(config.id.clone(), config);
    }

    pub(super) fn increment_layout_generation(&mut self) -> u32 {
        let new_generation = self.layout_generation.read().saturating_add(1);
        self.layout_generation.set(new_generation);
        new_generation
    }

    /// Float a panel.
    pub fn float_panel(
        &mut self,
        panel_id: &str,
        x: f32,
        y: f32,
    ) -> Result<(), super::FlexibleDockingError> {
        let mut adapter = self.adapter.write();
        adapter.float_panel(panel_id, x, y)?;
        Ok(())
    }

    /// Dock a floating panel.
    pub fn dock_floating_panel(
        &mut self,
        panel_id: &str,
        zone_id: &str,
    ) -> Result<(), super::FlexibleDockingError> {
        let mut adapter = self.adapter.write();
        adapter.move_panel(panel_id, zone_id, None)?;
        Ok(())
    }

    /// Update floating panel position.
    pub fn update_floating_panel_position(&mut self, panel_id: &str, x: f32, y: f32) {
        let mut adapter = self.adapter.write();
        if adapter.is_panel_floating(panel_id) {
            if let Err(error) = adapter.float_panel(panel_id, x, y) {
                tracing::warn!(
                    "Failed to update floating panel position for '{}': {}",
                    panel_id,
                    error
                );
            }
        }
    }

    /// Set active panel in a zone.
    pub fn set_active_panel(
        &mut self,
        zone_id: String,
        panel_id: String,
    ) -> Result<(), super::FlexibleDockingError> {
        let mut adapter = self.adapter.write();
        adapter.set_active_panel(&zone_id, Some(panel_id))?;
        drop(adapter);
        self.increment_layout_generation();

        Ok(())
    }

    /// Get all zone IDs as legacy names.
    pub fn get_zone_ids(&self) -> Vec<String> {
        self.adapter.read().get_legacy_zones()
    }

    /// Find which zone contains a panel.
    pub fn find_panel_zone(&self, panel_id: &str) -> Option<String> {
        self.adapter.read().find_panel_zone(panel_id)
    }

    /// Undo last operation.
    pub fn undo(&mut self) -> Result<(), super::FlexibleDockingError> {
        let mut adapter = self.adapter.write();
        let mut executor = self.executor.write();
        executor.undo(&mut adapter.tree)?;
        adapter.build_mappings();
        drop(executor);
        drop(adapter);
        self.increment_layout_generation();

        Ok(())
    }

    /// Redo last undone operation.
    pub fn redo(&mut self) -> Result<(), super::FlexibleDockingError> {
        let mut adapter = self.adapter.write();
        let mut executor = self.executor.write();
        executor.redo(&mut adapter.tree)?;
        adapter.build_mappings();
        drop(executor);
        drop(adapter);
        self.increment_layout_generation();

        Ok(())
    }

    /// Execute a layout operation directly.
    pub fn execute_operation(
        &mut self,
        operation: docking_layout::flexible_layout::LayoutOperation,
    ) -> Result<(), super::FlexibleDockingError> {
        tracing::debug!("execute_operation called with: {:?}", operation);

        let mut adapter = self.adapter.write();
        let mut executor = self.executor.write();
        executor.execute(operation, &mut adapter.tree)?;
        adapter.build_mappings();
        drop(executor);
        drop(adapter);

        let new_generation = self.increment_layout_generation();
        tracing::debug!("Layout generation incremented to: {}", new_generation);

        Ok(())
    }

    /// Check if undo is available.
    pub fn can_undo(&self) -> bool {
        self.executor.read().can_undo()
    }

    /// Check if redo is available.
    pub fn can_redo(&self) -> bool {
        self.executor.read().can_redo()
    }

    /// Save layout to JSON.
    pub fn save_layout(&self) -> Result<String, super::FlexibleDockingError> {
        let tree = &self.adapter.read().tree;
        serde_json::to_string(tree).map_err(|error| {
            super::FlexibleDockingError::Common(
                seaglass_types::service_errors::CommonServiceError::Serialization(
                    error.to_string(),
                ),
            )
        })
    }

    /// Load layout from JSON.
    pub fn load_layout(&mut self, json: &str) -> Result<(), super::FlexibleDockingError> {
        let tree: docking_layout::flexible_layout::LayoutTree = serde_json::from_str(json)
            .map_err(|error| {
                super::FlexibleDockingError::Common(
                    seaglass_types::service_errors::CommonServiceError::Serialization(
                        error.to_string(),
                    ),
                )
            })?;

        let mut adapter = self.adapter.write();
        adapter.tree = tree;
        adapter.build_mappings();
        self.executor.write().clear_history();

        Ok(())
    }

    /// Load a caller-built product preset layout.
    pub fn load_preset(
        &mut self,
        tree: docking_layout::flexible_layout::LayoutTree,
    ) -> Result<(), super::FlexibleDockingError> {
        let mut adapter = self.adapter.write();
        adapter.tree = tree;
        adapter.build_mappings();
        self.executor.write().clear_history();
        drop(adapter);
        self.increment_layout_generation();

        Ok(())
    }

    pub fn apply_task_layout_preset_name(
        &mut self,
        preset_name: &str,
    ) -> Result<(), super::FlexibleDockingError> {
        let preset = super::task_presets::parse_task_layout_preset(preset_name)?;
        self.apply_task_layout_preset(preset)
    }

    pub fn apply_task_layout_preset(
        &mut self,
        preset: super::task_presets::TaskLayoutPreset,
    ) -> Result<(), super::FlexibleDockingError> {
        let available_panels = crate::services::panel::content::available_panel_ids();
        let plan = super::task_presets::validated_task_layout_plan(preset, &available_panels)?;
        let tree = super::task_presets::build_task_layout_tree(&plan)?;

        let mut adapter = self.adapter.write();
        adapter.set_layout_tree(tree);
        self.executor.write().clear_history();
        drop(adapter);
        self.left_sidebar_visible.set(plan.sidebars.left);
        self.right_sidebar_visible.set(plan.sidebars.right);
        self.increment_layout_generation();

        Ok(())
    }
}

fn default_task_layout_plan(
) -> Result<super::task_presets::TaskLayoutPlan, super::task_presets::TaskLayoutError> {
    let available_panels = crate::services::panel::content::available_panel_ids();
    super::task_presets::validated_task_layout_plan(DEFAULT_TASK_LAYOUT_PRESET, &available_panels)
}
