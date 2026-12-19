//! Docking Service Trait
//!
//! Provides an abstraction over the flexible docking layout service,
//! enabling layout components to be decoupled from concrete implementations.

/// Error type for docking operations
#[derive(Debug, Clone, thiserror::Error)]
pub enum DockingError {
    /// Zone not found in layout
    #[error("Zone '{0}' not found")]
    ZoneNotFound(String),

    /// Panel not found in any zone
    #[error("Panel '{0}' not found")]
    PanelNotFound(String),

    /// Layout operation failed
    #[error("Layout operation failed: {0}")]
    OperationFailed(String),
}

/// Explicit panel activation target for a docking UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelSelection {
    /// Zone containing the panel.
    pub zone_id: String,
    /// Panel to activate.
    pub panel_id: String,
}

/// The two docking interactions required by generic Seaglass layout widgets.
///
/// Layout management, persistence, and drag completion remain operations of
/// the application service rather than requirements on every UI consumer.
pub trait DockingService: Clone + 'static {
    /// Begin dragging a panel from its current zone.
    fn start_drag(&mut self, state: docking_layout::gesture::DragState);

    /// Activate a panel in its zone.
    fn set_active_panel(&mut self, selection: PanelSelection) -> Result<(), DockingError>;
}


