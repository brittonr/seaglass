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

    /// Invalid drop target
    #[error("Invalid drop target: {0}")]
    InvalidDropTarget(String),

    /// Layout operation failed
    #[error("Layout operation failed: {0}")]
    OperationFailed(String),
}

/// Sidebar side for toggle operations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarSide {
    /// Left sidebar
    Left,
    /// Right sidebar
    Right,
    /// Both sidebars
    Both,
}

/// Trait for docking service implementations
///
/// This trait abstracts the docking layout service, allowing layout components
/// to work with any implementation that provides these operations.
///
/// ## Implementation Notes
///
/// - Implementations must be `Clone` to work with Dioxus component props
/// - All operations that modify state should increment a layout generation counter
/// - Signal-based implementations should wrap internal signals
///
/// ## Example Implementation
///
/// ```ignore
/// #[derive(Clone)]
/// pub struct MyDockingService {
///     adapter: Signal<FlexibleLayoutAdapter>,
///     drag_state: Signal<Option<docking_layout::gesture::DragState>>,
///     // ...
/// }
///
/// impl DockingService for MyDockingService {
///     fn start_drag(&mut self, state: docking_layout::gesture::DragState) {
///         self.drag_state.set(Some(state));
///     }
///     // ...
/// }
/// ```
pub trait DockingService: Clone + 'static {
    // =========================================================================
    // Drag & Drop Operations
    // =========================================================================

    /// Start a drag operation for a panel
    fn start_drag(&mut self, state: docking_layout::gesture::DragState);

    /// Update the drag ghost position during a drag operation
    fn update_drag_position(&mut self, x: f32, y: f32);

    /// End the current drag operation (idempotent - safe to call multiple times)
    fn end_drag(&mut self);

    /// Handle a drop operation at the specified target
    fn handle_drop(
        &mut self,
        target: docking_layout::gesture::DropTarget,
    ) -> Result<(), DockingError>;

    /// Get the current drag state (if any)
    fn drag_state(&self) -> Option<docking_layout::gesture::DragState>;

    /// Get the current drag ghost position (if any)
    fn drag_ghost_position(&self) -> Option<(f32, f32)>;

    // =========================================================================
    // Panel Operations
    // =========================================================================

    /// Set the active panel in a zone
    fn set_active_panel(&mut self, zone_id: String, panel_id: String) -> Result<(), DockingError>;

    /// Float a panel at the specified position
    fn float_panel(&mut self, panel_id: &str, x: f32, y: f32) -> Result<(), DockingError>;

    /// Dock a floating panel to a zone
    fn dock_floating_panel(&mut self, panel_id: &str, zone_id: &str) -> Result<(), DockingError>;

    /// Find which zone contains a panel
    fn find_panel_zone(&self, panel_id: &str) -> Option<String>;

    // =========================================================================
    // Panel Configuration
    // =========================================================================

    /// Add a panel configuration
    fn add_panel_config(&mut self, config: docking_layout::panels::PanelConfig);

    /// Get all panel configurations
    fn get_panel_configs(
        &self,
    ) -> std::collections::HashMap<String, docking_layout::panels::PanelConfig>;

    /// Get a specific panel configuration
    fn get_panel_config(&self, panel_id: &str) -> Option<docking_layout::panels::PanelConfig>;

    // =========================================================================
    // Zone Operations
    // =========================================================================

    /// Get all zone IDs (legacy names)
    fn get_zone_ids(&self) -> Vec<String>;

    /// Get content for a specific zone
    fn get_zone_content(
        &self,
        zone_id: &str,
    ) -> Option<docking_layout::flexible_layout::ZoneContent>;

    /// Check if a zone should be visible based on sidebar visibility
    fn is_zone_visible(&self, zone_name: &str) -> bool;

    /// Get the zone ID (docking_layout::flexible_layout::NodeId) for a legacy zone name
    fn get_zone_node_id(&self, zone_name: &str) -> Option<docking_layout::flexible_layout::NodeId>;

    // =========================================================================
    // Layout Operations
    // =========================================================================

    /// Execute a layout operation (split, create zone, etc.)
    fn execute_operation(
        &mut self,
        operation: docking_layout::flexible_layout::LayoutOperation,
    ) -> Result<(), DockingError>;

    /// Create a new zone as a sibling of an existing zone
    fn create_zone(
        &mut self,
        parent_zone_id: &str,
        direction: docking_layout::flexible_layout::SplitDirection,
        ratio: f32,
        new_zone_first: bool,
    ) -> Result<String, DockingError>;

    /// Split an existing zone
    fn split_zone(
        &mut self,
        zone_id: &str,
        direction: docking_layout::flexible_layout::SplitDirection,
        ratio: f32,
    ) -> Result<String, DockingError>;

    // =========================================================================
    // Sidebar Visibility
    // =========================================================================

    /// Toggle sidebar visibility
    fn toggle_sidebar(&mut self, side: SidebarSide);

    /// Check if left sidebar is visible
    fn is_left_sidebar_visible(&self) -> bool;

    /// Check if right sidebar is visible
    fn is_right_sidebar_visible(&self) -> bool;

    // =========================================================================
    // Undo/Redo
    // =========================================================================

    /// Undo the last layout operation
    fn undo(&mut self) -> Result<(), DockingError>;

    /// Redo the last undone operation
    fn redo(&mut self) -> Result<(), DockingError>;

    /// Check if undo is available
    fn can_undo(&self) -> bool;

    /// Check if redo is available
    fn can_redo(&self) -> bool;

    // =========================================================================
    // Layout Rendering
    // =========================================================================

    /// Get the current rendered layout (if computed)
    fn get_rendered_layout(&self) -> Option<docking_layout::flexible_layout::RenderedLayout>;

    /// Update the rendered layout for a given viewport size
    fn update_rendered_layout(&mut self, viewport_width: f32, viewport_height: f32);

    /// Get the layout generation counter (used for forcing re-renders)
    fn layout_generation(&self) -> u32;

    // =========================================================================
    // Serialization
    // =========================================================================

    /// Save layout to JSON
    fn save_layout(&self) -> Result<String, DockingError>;

    /// Load layout from JSON
    fn load_layout(&mut self, json: &str) -> Result<(), DockingError>;
}

/// Extension trait for Dioxus context integration
pub trait DockingServiceContext {
    /// Get a docking service from context
    fn use_docking_service<T: DockingService>() -> T;
}

/// Newtype wrapper for type-erased docking service
///
/// Use this when you need to store different docking service implementations
/// in the same collection or pass them through context without generics.
///
/// Note: This is provided for future extensibility when type-erased services are needed.
#[derive(Clone)]
#[allow(dead_code)]
pub struct DockingServiceHandle {
    inner: std::sync::Arc<dyn DockingServiceDyn>,
}

impl DockingServiceHandle {
    /// Create a new handle wrapping a docking service implementation
    pub fn new<T: DockingService + Send + Sync>(service: T) -> Self {
        Self {
            inner: std::sync::Arc::new(DynWrapper(std::sync::Mutex::new(service))),
        }
    }
}

/// Internal trait for dynamic dispatch (object-safe subset)
#[allow(dead_code)]
trait DockingServiceDyn: Send + Sync {
    fn get_zone_ids(&self) -> Vec<String>;
    fn get_panel_configs(
        &self,
    ) -> std::collections::HashMap<String, docking_layout::panels::PanelConfig>;
    fn get_rendered_layout(&self) -> Option<docking_layout::flexible_layout::RenderedLayout>;
    fn layout_generation(&self) -> u32;
    fn is_left_sidebar_visible(&self) -> bool;
    fn is_right_sidebar_visible(&self) -> bool;
    fn can_undo(&self) -> bool;
    fn can_redo(&self) -> bool;
}

struct DynWrapper<T>(std::sync::Mutex<T>);

impl<T> DynWrapper<T> {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "mutex locking and poisoned-lock recovery are runtime synchronization operations"
        )
    )]
    fn lock_service(&self) -> std::sync::MutexGuard<'_, T> {
        match self.0.lock() {
            Ok(service) => service,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl<T: DockingService + Send + Sync> DockingServiceDyn for DynWrapper<T> {
    fn get_zone_ids(&self) -> Vec<String> {
        self.lock_service().get_zone_ids()
    }

    fn get_panel_configs(
        &self,
    ) -> std::collections::HashMap<String, docking_layout::panels::PanelConfig> {
        self.lock_service().get_panel_configs()
    }

    fn get_rendered_layout(&self) -> Option<docking_layout::flexible_layout::RenderedLayout> {
        self.lock_service().get_rendered_layout()
    }

    fn layout_generation(&self) -> u32 {
        self.lock_service().layout_generation()
    }

    fn is_left_sidebar_visible(&self) -> bool {
        self.lock_service().is_left_sidebar_visible()
    }

    fn is_right_sidebar_visible(&self) -> bool {
        self.lock_service().is_right_sidebar_visible()
    }

    fn can_undo(&self) -> bool {
        self.lock_service().can_undo()
    }

    fn can_redo(&self) -> bool {
        self.lock_service().can_redo()
    }
}
