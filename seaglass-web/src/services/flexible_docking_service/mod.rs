//! Imperative shell: flexible docking layout management and drag-drop handling.
//!
//! This consumer shell verifies the independent docking-layout cutover boundary.
// r[impl ui-components.independent-docking-layout]
// r[verify ui-components.independent-docking-layout.cutover]
// r[verify ui-components.independent-docking-layout.cutover.scenario.consumers]
// r[verify ui-components.independent-docking-layout.cutover.scenario.fail-closed]
// r[verify ui-components.independent-docking-layout.cutover.scenario.rollback]
// r[verify ui-components.independent-docking-layout.publication]
// r[verify ui-components.independent-docking-layout.publication.scenario.accepted]
// r[verify ui-components.independent-docking-layout.publication.scenario.rejected]
// r[verify ui-components.independent-docking-layout.scenario.explicit-facts]
// r[verify ui-components.independent-docking-layout.scenario.inventory]
// r[verify ui-components.independent-docking-layout.scenario.product-split]

#![allow(dead_code)]

#[derive(thiserror::Error, Debug)]
#[allow(dead_code)]
pub enum FlexibleDockingError {
    #[error(transparent)]
    Common(#[from] seaglass_types::service_errors::CommonServiceError),
    #[error("Zone '{0}' not found")]
    ZoneNotFound(String),
    #[error("Panel '{0}' not found")]
    PanelNotFound(String),
    #[error("Invalid drop target: {0}")]
    InvalidDropTarget(String),
    #[error("Layout operation failed: {0}")]
    LayoutOperation(String),
    #[error("Integration error: {0}")]
    IntegrationError(String),
    #[error("Operation error: {0}")]
    OperationError(String),
    #[error(transparent)]
    TaskLayout(#[from] task_presets::TaskLayoutError),
}

impl From<docking_layout::flexible_layout::IntegrationError> for FlexibleDockingError {
    fn from(error: docking_layout::flexible_layout::IntegrationError) -> Self {
        FlexibleDockingError::IntegrationError(error.to_string())
    }
}

impl From<docking_layout::flexible_layout::OperationError> for FlexibleDockingError {
    fn from(error: docking_layout::flexible_layout::OperationError) -> Self {
        FlexibleDockingError::OperationError(error.to_string())
    }
}

/// Which sidebar to toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarSide {
    Left,
    Right,
    Both,
}

/// Flexible docking service using the tree-based layout system.
#[derive(Clone, Copy)]
pub struct FlexibleDockingService {
    pub adapter: dioxus::prelude::Signal<docking_layout::flexible_layout::FlexibleLayoutAdapter>,
    pub executor: dioxus::prelude::Signal<docking_layout::flexible_layout::LayoutOperationExecutor>,
    pub drag_state: dioxus::prelude::Signal<Option<docking_layout::gesture::DragState>>,
    pub drag_ghost_position: dioxus::prelude::Signal<Option<(f32, f32)>>,
    pub panel_configs: dioxus::prelude::Signal<
        std::collections::HashMap<String, docking_layout::panels::PanelConfig>,
    >,
    pub layout_generation: dioxus::prelude::Signal<u32>,
    pub rendered_layout:
        dioxus::prelude::Signal<Option<docking_layout::flexible_layout::RenderedLayout>>,
    pub left_sidebar_visible: dioxus::prelude::Signal<bool>,
    pub right_sidebar_visible: dioxus::prelude::Signal<bool>,
}

impl PartialEq for FlexibleDockingService {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

mod drag;
mod provider;
mod render;
mod service;
mod shell;
mod task_presets;
mod zones;

pub use provider::FlexibleDockingProvider;
pub use task_presets::{TaskLayoutError, TaskLayoutPreset};
