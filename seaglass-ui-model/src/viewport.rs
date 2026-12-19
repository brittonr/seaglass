//! State management for the flow view.
//!
//! Functional core: pure state types and coordinate transform functions.

type GraphNodeIndex = petgraph::stable_graph::NodeIndex;
type UiPoint = crate::flow::types::UiPoint;

const DEFAULT_COORDINATE: f32 = 0.0;
const DEFAULT_ZOOM: f32 = 1.0;
const DEFAULT_CANVAS_WIDTH: f32 = 800.0;
const DEFAULT_CANVAS_HEIGHT: f32 = 600.0;

/// What the user right-clicked on in the flow canvas.
#[derive(Clone, Debug, PartialEq)]
pub enum ContextMenuTarget {
    /// Empty canvas area — offer "Add Node".
    Canvas,
    /// A specific node — offer "Delete Node", "Disconnect".
    Node(String),
}

/// Action requested by a context menu item click.
/// The menu item sets this, and FlowCanvas picks it up and executes the command.
/// This decouples action execution from Dioxus event delegation on the menu element.
#[derive(Clone, Debug, PartialEq)]
pub enum PendingMenuAction {
    /// Add a new node at the given world position.
    AddNode { world_x: f32, world_y: f32 },
    /// Delete the node with the given ID.
    DeleteNode { node_id: String },
    /// Disconnect the node with the given ID.
    Disconnect { node_id: String },
}

/// State for an open context menu.
#[derive(Clone, Debug, PartialEq)]
pub struct ContextMenuState {
    /// Screen-space X position for the menu.
    pub screen_x: f32,
    /// Screen-space Y position for the menu.
    pub screen_y: f32,
    /// World-space position where the user right-clicked.
    pub world_pos: UiPoint,
    /// What was right-clicked.
    pub target: ContextMenuTarget,
}

/// Holds temporary UI state during user interactions.
#[derive(Clone, PartialEq)]
pub struct VisualGraphState {
    pub currently_dragging: Option<usize>,
    pub connecting_from: Option<(GraphNodeIndex, bool)>,
    /// When true, `connecting_from` originated from an unmatched output port.
    /// The resulting connection uses `InputSource::NodeUnmatched` instead of `Node`.
    pub connecting_from_unmatched: bool,
    /// Exact role of the pending endpoint; ordinal state alone loses Join/Split.
    pub connecting_from_role: Option<seaglass_kernel::editor::PortRole>,
    pub mouse_position: UiPoint,
    pub snapped_position: Option<UiPoint>,
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub is_panning: bool,
    pub last_pan_position: UiPoint,
    /// Open context menu state, if any.
    pub context_menu: Option<ContextMenuState>,
    /// Pending action from a context menu item click.
    pub pending_menu_action: Option<PendingMenuAction>,

    /// Node ID being considered as a keyboard connection target.
    /// Set when the user presses Tab in connect mode to cycle through candidates.
    pub keyboard_connect_candidate: Option<String>,

    /// Cached page-level offset of the canvas container element.
    /// Used to convert page_coordinates() into canvas-local coordinates.
    pub canvas_offset_x: f32,
    pub canvas_offset_y: f32,
    /// Cached width of the canvas container element (from onmounted).
    pub canvas_width: f32,
    /// Cached height of the canvas container element (from onmounted).
    pub canvas_height: f32,
}

impl Default for VisualGraphState {
    fn default() -> Self {
        Self {
            currently_dragging: None,
            connecting_from: None,
            connecting_from_unmatched: false,
            connecting_from_role: None,
            mouse_position: UiPoint::new(DEFAULT_COORDINATE, DEFAULT_COORDINATE),
            snapped_position: None,
            zoom: DEFAULT_ZOOM,
            pan_x: DEFAULT_COORDINATE,
            pan_y: DEFAULT_COORDINATE,
            is_panning: false,
            last_pan_position: UiPoint::new(DEFAULT_COORDINATE, DEFAULT_COORDINATE),
            context_menu: None,
            pending_menu_action: None,
            keyboard_connect_candidate: None,
            canvas_offset_x: DEFAULT_COORDINATE,
            canvas_offset_y: DEFAULT_COORDINATE,
            canvas_width: DEFAULT_CANVAS_WIDTH,
            canvas_height: DEFAULT_CANVAS_HEIGHT,
        }
    }
}

/// Transform screen coordinates to world coordinates (accounting for zoom and pan).
pub fn screen_to_world(screen_pos: UiPoint, visual_state: &VisualGraphState) -> UiPoint {
    UiPoint::new(
        (screen_pos.x - visual_state.pan_x) / visual_state.zoom,
        (screen_pos.y - visual_state.pan_y) / visual_state.zoom,
    )
}

/// Transform world coordinates to screen coordinates (accounting for zoom and pan).
pub fn world_to_screen(world_pos: UiPoint, visual_state: &VisualGraphState) -> UiPoint {
    UiPoint::new(
        world_pos.x * visual_state.zoom + visual_state.pan_x,
        world_pos.y * visual_state.zoom + visual_state.pan_y,
    )
}
