//! Interaction state machine for the pipeline editor canvas.
//!
//! Manages modal behavior: normal selection, port wiring, node dragging,
//! and box selection. Lives in the viewmodel (pure logic, no rendering)
//! and produces `GraphAction` events that the web layer applies.
//!
//! Ported from `rat-nodegraph/src/view.rs` (subwayrat), adapted for
//! Dioxus event model and f32 coordinates.

use seaglass_kernel::editor::{Edge, EditorNode, PortDirection, PortId};
use seaglass_types::pipeline::editor_graph::EditorGraph;
use std::cmp::Ordering;
use std::collections::HashSet;

// ---------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------

/// Events produced by interaction handlers.
///
/// The caller decides whether to apply these — the interaction state machine
/// never mutates the graph directly.
#[derive(Debug, Clone, PartialEq)]
pub enum GraphAction {
    SelectionChanged { selected: Vec<String> },
    NodeMoved { node_id: String, x: f32, y: f32 },
    EdgeCreated { source: PortId, target: PortId },
    EdgeDeleted { source: PortId, target: PortId },
    WiringStarted { source: PortId },
    WiringCancelled,
}

// ---------------------------------------------------------------------------
// Interaction mode
// ---------------------------------------------------------------------------

/// What the user is currently doing in the editor.
#[derive(Debug, Clone, PartialEq)]
pub enum InteractionMode {
    /// Default idle state. Clicks select, drags move.
    Normal,
    /// Dragging selected nodes.
    Dragging { start_x: f32, start_y: f32 },
    /// Drawing a wire from a source output port.
    Wiring {
        source: PortId,
        cursor_x: f32,
        cursor_y: f32,
    },
    /// Rubber-band box selection.
    BoxSelect {
        start_x: f32,
        start_y: f32,
        end_x: f32,
        end_y: f32,
    },
}

// ---------------------------------------------------------------------------
// Hit testing
// ---------------------------------------------------------------------------

/// A point in canvas pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasPoint {
    pub x: f32,
    pub y: f32,
}

/// What a canvas position hits.
#[derive(Debug, Clone, PartialEq)]
pub enum HitTarget {
    Node(String),
    Port(PortId),
    Edge(PortId, PortId),
    Empty,
}

/// Computed bounding box for a rendered node (canvas coordinates).
#[derive(Debug, Clone, Copy)]
pub struct NodeBounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl NodeBounds {
    pub fn contains(&self, point: CanvasPoint) -> bool {
        debug_assert!(point.x.is_finite(), "hit-test x coordinate must be finite");
        debug_assert!(point.y.is_finite(), "hit-test y coordinate must be finite");

        if point.x < self.x {
            return false;
        }
        if point.x >= self.x + self.width {
            return false;
        }
        if point.y < self.y {
            return false;
        }
        point.y < self.y + self.height
    }
}

#[derive(Debug, Clone, Copy)]
struct SelectionBounds {
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
}

struct TabOrderNodes<'a> {
    left: &'a str,
    right: &'a str,
}

/// Default node dimensions for hit testing (pixels).
const DEFAULT_NODE_WIDTH_PX: u32 = 200;
const DEFAULT_NODE_WIDTH: f32 = DEFAULT_NODE_WIDTH_PX as f32;
/// Default node height for hit testing (pixels).
const DEFAULT_NODE_HEIGHT_PX: u32 = 80;
const DEFAULT_NODE_HEIGHT: f32 = DEFAULT_NODE_HEIGHT_PX as f32;
/// Port hit radius (pixels from port center).
const PORT_HIT_RADIUS_PX: u32 = 12;
const PORT_HIT_RADIUS: f32 = PORT_HIT_RADIUS_PX as f32;
/// Port vertical spacing within a node (pixels between port centers).
const PORT_VERTICAL_SPACING_PX: u32 = 24;
const PORT_VERTICAL_SPACING: f32 = PORT_VERTICAL_SPACING_PX as f32;
/// Port area top offset from node top (pixels).
const PORT_AREA_TOP_PX: u32 = 36;
const PORT_AREA_TOP: f32 = PORT_AREA_TOP_PX as f32;
/// Port padding below the final port row (pixels).
const PORT_PADDING_BOTTOM_PX: u32 = 8;
const PORT_PADDING_BOTTOM: f32 = PORT_PADDING_BOTTOM_PX as f32;
/// Keyboard nudge distance (pixels).
const NUDGE_STEP_PX: f32 = 1.0;

const _: () =
    assert!(PORT_AREA_TOP_PX.saturating_add(PORT_PADDING_BOTTOM_PX) <= DEFAULT_NODE_HEIGHT_PX);

/// Compute the bounding box for a node.
pub fn node_bounds(node: &EditorNode) -> NodeBounds {
    let n = node.input_ports.len().max(node.output_ports.len()) as f32;
    let height =
        (PORT_AREA_TOP + n * PORT_VERTICAL_SPACING + PORT_PADDING_BOTTOM).max(DEFAULT_NODE_HEIGHT);

    NodeBounds {
        x: node.x,
        y: node.y,
        width: DEFAULT_NODE_WIDTH,
        height,
    }
}

/// Get the canvas position of a port marker.
pub fn port_canvas_position(node: &EditorNode, port_id: PortId) -> Option<(f32, f32)> {
    let bounds = node_bounds(node);

    // Check input ports (left side).
    for (i, port) in node.input_ports.iter().enumerate() {
        if port.id == port_id {
            let px = bounds.x;
            let py = bounds.y + PORT_AREA_TOP + i as f32 * PORT_VERTICAL_SPACING;
            return Some((px, py));
        }
    }

    // Check output ports (right side).
    for (i, port) in node.output_ports.iter().enumerate() {
        if port.id == port_id {
            let px = bounds.x + bounds.width;
            let py = bounds.y + PORT_AREA_TOP + i as f32 * PORT_VERTICAL_SPACING;
            return Some((px, py));
        }
    }

    None
}

fn edge_hit_target(graph: &EditorGraph, edge: &Edge, point: CanvasPoint) -> Option<HitTarget> {
    let src_node_id = graph.port_owner(edge.source)?;
    let tgt_node_id = graph.port_owner(edge.target)?;
    let src_node = graph.node(src_node_id)?;
    let tgt_node = graph.node(tgt_node_id)?;
    let (sx, sy) = port_canvas_position(src_node, edge.source)?;
    let (tx, ty) = port_canvas_position(tgt_node, edge.target)?;

    point_near_path((point.x, point.y), (sx, sy), (tx, ty), PORT_PADDING_BOTTOM)
        .then_some(HitTarget::Edge(edge.source, edge.target))
}

/// Hit-test a canvas position against the editor graph.
///
/// Priority: ports > nodes > edges > empty.
pub fn hit_test(graph: &EditorGraph, point: CanvasPoint) -> HitTarget {
    debug_assert!(point.x.is_finite(), "hit-test x coordinate must be finite");
    debug_assert!(point.y.is_finite(), "hit-test y coordinate must be finite");

    // Check ports first (most specific).
    for node in graph.nodes() {
        for (i, port) in node.input_ports.iter().enumerate() {
            let bounds = node_bounds(node);
            let px = bounds.x;
            let py = bounds.y + PORT_AREA_TOP + i as f32 * PORT_VERTICAL_SPACING;
            let dist = ((point.x - px).powi(2) + (point.y - py).powi(2)).sqrt();
            if dist <= PORT_HIT_RADIUS {
                return HitTarget::Port(port.id);
            }
        }
        for (i, port) in node.output_ports.iter().enumerate() {
            let bounds = node_bounds(node);
            let px = bounds.x + bounds.width;
            let py = bounds.y + PORT_AREA_TOP + i as f32 * PORT_VERTICAL_SPACING;
            let dist = ((point.x - px).powi(2) + (point.y - py).powi(2)).sqrt();
            if dist <= PORT_HIT_RADIUS {
                return HitTarget::Port(port.id);
            }
        }
    }

    // Check node bodies.
    for node in graph.nodes() {
        let bounds = node_bounds(node);
        if bounds.contains(point) {
            return HitTarget::Node(node.node_id.clone());
        }
    }

    // Check edges (proximity to midpoint segment).
    for edge in graph.edges() {
        if let Some(target) = edge_hit_target(graph, edge, point) {
            return target;
        }
    }

    HitTarget::Empty
}

/// Check if a point is within `threshold` pixels of a straight line path.
fn point_near_path(point: (f32, f32), start: (f32, f32), end: (f32, f32), threshold: f32) -> bool {
    let (px, py) = point;
    let (sx, sy) = start;
    let (tx, ty) = end;
    let dx = tx - sx;
    let dy = ty - sy;
    let len_sq = dx * dx + dy * dy;

    if len_sq < 0.001 {
        // Source and target are at the same point.
        let dist = ((px - sx).powi(2) + (py - sy).powi(2)).sqrt();
        return dist <= threshold;
    }

    // Project point onto line segment, clamped to [0, 1].
    let t = ((px - sx) * dx + (py - sy) * dy) / len_sq;
    let t = t.clamp(0.0, 1.0);

    let closest_x = sx + t * dx;
    let closest_y = sy + t * dy;
    let dist = ((px - closest_x).powi(2) + (py - closest_y).powi(2)).sqrt();
    dist <= threshold
}

fn node_intersects_selection(bounds: NodeBounds, selection: SelectionBounds) -> bool {
    debug_assert!(
        selection.min_x <= selection.max_x,
        "selection x bounds must be ordered"
    );
    debug_assert!(
        selection.min_y <= selection.max_y,
        "selection y bounds must be ordered"
    );

    let bounds_max_x = bounds.x + bounds.width;
    if bounds.x >= selection.max_x {
        return false;
    }
    if bounds_max_x <= selection.min_x {
        return false;
    }

    let bounds_max_y = bounds.y + bounds.height;
    if bounds.y >= selection.max_y {
        return false;
    }
    bounds_max_y > selection.min_y
}

// ---------------------------------------------------------------------------
// Interaction state
// ---------------------------------------------------------------------------

/// Interaction state + handler methods for the pipeline editor.
pub struct InteractionState {
    /// Current interaction mode.
    pub mode: InteractionMode,
    /// Currently selected node IDs.
    pub selected: HashSet<String>,
    /// Focused node (receives keyboard input).
    pub focused: Option<String>,
    /// Focused port during wiring (Tab target).
    pub focused_port: Option<PortId>,
    /// Selected edge (for deletion).
    pub selected_edge: Option<(PortId, PortId)>,
    /// Tab-order cache of node IDs.
    tab_order: Vec<String>,
}

fn compare_tab_order_nodes(graph: &EditorGraph, nodes: TabOrderNodes<'_>) -> Ordering {
    match (graph.node(nodes.left), graph.node(nodes.right)) {
        (Some(node_a), Some(node_b)) => node_a
            .y
            .partial_cmp(&node_b.y)
            .unwrap_or(Ordering::Equal)
            .then(node_a.x.partial_cmp(&node_b.x).unwrap_or(Ordering::Equal)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => nodes.left.cmp(nodes.right),
    }
}

impl InteractionState {
    pub fn new() -> Self {
        Self {
            mode: InteractionMode::Normal,
            selected: HashSet::new(),
            focused: None,
            focused_port: None,
            selected_edge: None,
            tab_order: Vec::new(),
        }
    }

    /// Rebuild tab order sorted by position (top-left to bottom-right).
    fn rebuild_tab_order(&mut self, graph: &EditorGraph) {
        let mut ids: Vec<String> = graph.node_ids();
        ids.sort_by(|left, right| compare_tab_order_nodes(graph, TabOrderNodes { left, right }));
        self.tab_order = ids;
    }

    /// Handle a click at canvas coordinates. Returns actions.
    pub fn handle_click(
        &mut self,
        graph: &EditorGraph,
        canvas_x: f32,
        canvas_y: f32,
        shift: bool,
    ) -> Vec<GraphAction> {
        let hit = hit_test(
            graph,
            CanvasPoint {
                x: canvas_x,
                y: canvas_y,
            },
        );
        let mut actions = Vec::new();

        match (&self.mode, hit) {
            // Wiring mode — clicking a port completes the wire.
            (InteractionMode::Wiring { source, .. }, HitTarget::Port(target_port)) => {
                let source = *source;

                if let (Some(src_port), Some(tgt_port)) =
                    (graph.port(source), graph.port(target_port))
                {
                    if src_port.direction == PortDirection::Output
                        && tgt_port.direction == PortDirection::Input
                    {
                        if let (Some(src_node), Some(tgt_node)) =
                            (graph.port_owner(source), graph.port_owner(target_port))
                        {
                            if src_node != tgt_node && src_port.type_tag == tgt_port.type_tag {
                                actions.push(GraphAction::EdgeCreated {
                                    source,
                                    target: target_port,
                                });
                            }
                        }
                    }
                }
                self.mode = InteractionMode::Normal;
            }
            // Wiring mode — clicking anything else cancels.
            (InteractionMode::Wiring { .. }, _) => {
                self.mode = InteractionMode::Normal;
                actions.push(GraphAction::WiringCancelled);
            }

            // Normal mode — port click starts wiring.
            (InteractionMode::Normal, HitTarget::Port(port_id)) => {
                if let Some(p) = graph.port(port_id) {
                    if p.direction == PortDirection::Output {
                        self.mode = InteractionMode::Wiring {
                            source: port_id,
                            cursor_x: canvas_x,
                            cursor_y: canvas_y,
                        };
                        actions.push(GraphAction::WiringStarted { source: port_id });
                    }
                }
            }

            // Normal mode — node click selects.
            (InteractionMode::Normal, HitTarget::Node(node_id)) => {
                if shift {
                    if self.selected.contains(&node_id) {
                        self.selected.remove(&node_id);
                    } else {
                        self.selected.insert(node_id.clone());
                    }
                } else {
                    self.selected.clear();
                    self.selected.insert(node_id.clone());
                }
                self.focused = Some(node_id);
                actions.push(GraphAction::SelectionChanged {
                    selected: self.selected.iter().cloned().collect(),
                });
            }

            // Normal mode — edge click selects edge.
            (InteractionMode::Normal, HitTarget::Edge(src, tgt)) => {
                self.selected_edge = Some((src, tgt));
            }

            // Normal mode — empty click clears selection.
            (InteractionMode::Normal, HitTarget::Empty) => {
                if !self.selected.is_empty() || self.selected_edge.is_some() {
                    self.selected.clear();
                    self.selected_edge = None;
                    self.focused = None;
                    actions.push(GraphAction::SelectionChanged {
                        selected: Vec::new(),
                    });
                }
            }

            _ => {}
        }

        actions
    }

    /// Handle mouse drag to move selected nodes.
    pub fn handle_drag(
        &mut self,
        graph: &EditorGraph,
        canvas_x: f32,
        canvas_y: f32,
        dx: f32,
        dy: f32,
    ) -> Vec<GraphAction> {
        let mut actions = Vec::new();

        if self.selected.is_empty() {
            // Box selection.
            match &mut self.mode {
                InteractionMode::BoxSelect { end_x, end_y, .. } => {
                    *end_x = canvas_x;
                    *end_y = canvas_y;
                }
                _ => {
                    self.mode = InteractionMode::BoxSelect {
                        start_x: canvas_x - dx,
                        start_y: canvas_y - dy,
                        end_x: canvas_x,
                        end_y: canvas_y,
                    };
                }
            }
            return actions;
        }

        // Move selected nodes.
        let selected: Vec<String> = self.selected.iter().cloned().collect();
        actions.reserve(selected.len());
        for id in &selected {
            if let Some(node) = graph.node(id) {
                actions.push(GraphAction::NodeMoved {
                    node_id: id.clone(),
                    x: node.x + dx,
                    y: node.y + dy,
                });
            }
        }

        actions
    }

    /// Finalize box selection.
    pub fn finish_box_select(&mut self, graph: &EditorGraph) -> Vec<GraphAction> {
        let mut actions = Vec::new();

        if let InteractionMode::BoxSelect {
            start_x,
            start_y,
            end_x,
            end_y,
        } = self.mode
        {
            let selection = SelectionBounds {
                min_x: start_x.min(end_x),
                max_x: start_x.max(end_x),
                min_y: start_y.min(end_y),
                max_y: start_y.max(end_y),
            };

            self.selected.clear();
            for node in graph.nodes() {
                let bounds = node_bounds(node);
                if node_intersects_selection(bounds, selection) {
                    self.selected.insert(node.node_id.clone());
                }
            }

            actions.push(GraphAction::SelectionChanged {
                selected: self.selected.iter().cloned().collect(),
            });
            self.mode = InteractionMode::Normal;
        }

        actions
    }

    fn handle_escape_key(&mut self) -> Vec<GraphAction> {
        if !matches!(self.mode, InteractionMode::Wiring { .. }) {
            return Vec::new();
        }

        self.mode = InteractionMode::Normal;
        vec![GraphAction::WiringCancelled]
    }

    fn handle_delete_key(&mut self) -> Vec<GraphAction> {
        let Some((source, target)) = self.selected_edge.take() else {
            return Vec::new();
        };

        vec![GraphAction::EdgeDeleted { source, target }]
    }

    fn handle_tab_key(&mut self, graph: &EditorGraph, shift: bool) -> Vec<GraphAction> {
        self.rebuild_tab_order(graph);
        if self.tab_order.is_empty() {
            return Vec::new();
        }

        match self.mode.clone() {
            InteractionMode::Wiring { source, .. } => {
                self.focus_next_compatible_input_port(graph, source);
                Vec::new()
            }
            _ => self.focus_next_node(shift),
        }
    }

    fn focus_next_compatible_input_port(&mut self, graph: &EditorGraph, source: PortId) {
        let Some(source_port) = graph.port(source) else {
            return;
        };

        let source_node = graph.port_owner(source);
        let compatible: Vec<PortId> = graph
            .nodes()
            .filter(|node| Some(node.node_id.as_str()) != source_node)
            .flat_map(|node| node.input_ports.iter())
            .filter(|port| port.type_tag == source_port.type_tag)
            .map(|port| port.id)
            .collect();

        if compatible.is_empty() {
            return;
        }

        let next_idx = self
            .focused_port
            .and_then(|focused_port| {
                compatible
                    .iter()
                    .position(|&port_id| port_id == focused_port)
            })
            .map(|idx| {
                let next_idx = idx.saturating_add(1);
                if next_idx == compatible.len() {
                    0
                } else {
                    next_idx
                }
            })
            .unwrap_or(0);
        self.focused_port = Some(compatible[next_idx]);
    }

    fn focus_next_node(&mut self, shift: bool) -> Vec<GraphAction> {
        debug_assert!(
            !self.tab_order.is_empty(),
            "tab order must exist before navigation"
        );

        let current_idx = self
            .focused
            .as_ref()
            .and_then(|focused| self.tab_order.iter().position(|id| id == focused));
        let next_idx = current_idx
            .map(|idx| {
                let next_idx = idx.saturating_add(1);
                if next_idx == self.tab_order.len() {
                    0
                } else {
                    next_idx
                }
            })
            .unwrap_or(0);
        let next = self.tab_order[next_idx].clone();
        self.focused = Some(next.clone());

        if shift {
            return Vec::new();
        }

        self.selected.clear();
        self.selected.insert(next.clone());
        vec![GraphAction::SelectionChanged {
            selected: vec![next],
        }]
    }

    fn handle_enter_key(&mut self, graph: &EditorGraph) -> Vec<GraphAction> {
        match self.mode.clone() {
            InteractionMode::Wiring { source, .. } => {
                self.complete_wiring_from_focused_port(graph, source)
            }
            InteractionMode::Normal => self.start_wiring_from_focused_node(graph),
            _ => Vec::new(),
        }
    }

    fn complete_wiring_from_focused_port(
        &mut self,
        graph: &EditorGraph,
        source: PortId,
    ) -> Vec<GraphAction> {
        let mut actions = Vec::new();

        if let Some(target) = self.focused_port {
            if let (Some(src_port), Some(tgt_port)) = (graph.port(source), graph.port(target)) {
                if src_port.direction == PortDirection::Output
                    && tgt_port.direction == PortDirection::Input
                {
                    if let (Some(src_node), Some(tgt_node)) =
                        (graph.port_owner(source), graph.port_owner(target))
                    {
                        if src_node != tgt_node && src_port.type_tag == tgt_port.type_tag {
                            actions.push(GraphAction::EdgeCreated { source, target });
                        }
                    }
                }
            }
        }

        self.mode = InteractionMode::Normal;
        self.focused_port = None;
        actions
    }

    fn start_wiring_from_focused_node(&mut self, graph: &EditorGraph) -> Vec<GraphAction> {
        let Some(focused) = self.focused.as_ref() else {
            return Vec::new();
        };
        let Some(node) = graph.node(focused) else {
            return Vec::new();
        };
        let Some(port) = node.output_ports.first() else {
            return Vec::new();
        };

        let source = port.id;
        self.mode = InteractionMode::Wiring {
            source,
            cursor_x: node.x,
            cursor_y: node.y,
        };
        vec![GraphAction::WiringStarted { source }]
    }

    fn handle_arrow_key(&self, graph: &EditorGraph, dx: f32, dy: f32) -> Vec<GraphAction> {
        debug_assert!(
            dx != 0.0 || dy != 0.0,
            "arrow movement must change position"
        );
        debug_assert!(
            dx.abs() <= NUDGE_STEP_PX || dy.abs() <= NUDGE_STEP_PX,
            "keyboard nudge should stay within one step"
        );

        self.selected
            .iter()
            .filter_map(|node_id| {
                graph.node(node_id).map(|node| GraphAction::NodeMoved {
                    node_id: node_id.clone(),
                    x: node.x + dx,
                    y: node.y + dy,
                })
            })
            .collect()
    }

    /// Handle a key press. Returns actions.
    pub fn handle_key(&mut self, graph: &EditorGraph, key: &str, shift: bool) -> Vec<GraphAction> {
        debug_assert!(!key.is_empty(), "key name must not be empty");

        match key {
            "Escape" | "Esc" => self.handle_escape_key(),
            "Delete" | "Backspace" => self.handle_delete_key(),
            "Tab" => self.handle_tab_key(graph, shift),
            "Enter" | "Return" => self.handle_enter_key(graph),
            "Up" | "ArrowUp" => self.handle_arrow_key(graph, 0.0, -NUDGE_STEP_PX),
            "Down" | "ArrowDown" => self.handle_arrow_key(graph, 0.0, NUDGE_STEP_PX),
            "Left" | "ArrowLeft" => self.handle_arrow_key(graph, -NUDGE_STEP_PX, 0.0),
            "Right" | "ArrowRight" => self.handle_arrow_key(graph, NUDGE_STEP_PX, 0.0),
            _ => Vec::new(),
        }
    }
}

impl Default for InteractionState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_kernel::editor::PortSpec;

    fn port_spec(label: &str) -> PortSpec {
        PortSpec::new(label, "dataframe")
    }

    fn sample_graph() -> EditorGraph {
        let mut graph = EditorGraph::new();
        graph
            .add_node("node_a", "Node A", &[port_spec("in")], &[port_spec("out")])
            .unwrap();
        graph
            .add_node("node_b", "Node B", &[port_spec("in")], &[port_spec("out")])
            .unwrap();
        graph.node_mut("node_a").unwrap().x = 10.0;
        graph.node_mut("node_a").unwrap().y = 10.0;
        graph.node_mut("node_b").unwrap().x = 50.0;
        graph.node_mut("node_b").unwrap().y = 20.0;
        graph
    }

    #[test]
    fn tab_selects_next_node() {
        let graph = sample_graph();
        let mut state = InteractionState::new();

        let actions = state.handle_key(&graph, "Tab", false);

        assert_eq!(state.focused.as_deref(), Some("node_a"));
        assert_eq!(actions.len(), 1);
        assert_eq!(
            actions[0],
            GraphAction::SelectionChanged {
                selected: vec!["node_a".to_string()],
            }
        );
    }

    #[test]
    fn enter_starts_wiring_from_focused_node() {
        let graph = sample_graph();
        let mut state = InteractionState::new();
        state.focused = Some("node_a".to_string());

        let actions = state.handle_key(&graph, "Enter", false);

        assert!(matches!(state.mode, InteractionMode::Wiring { .. }));
        assert_eq!(actions.len(), 1);
        assert!(matches!(actions[0], GraphAction::WiringStarted { .. }));
    }

    #[test]
    fn arrow_key_moves_selected_node_by_one_step() {
        let graph = sample_graph();
        let mut state = InteractionState::new();
        state.selected.insert("node_a".to_string());

        let actions = state.handle_key(&graph, "ArrowRight", false);

        assert_eq!(actions.len(), 1);
        assert_eq!(
            actions[0],
            GraphAction::NodeMoved {
                node_id: "node_a".to_string(),
                x: 11.0,
                y: 10.0,
            }
        );
    }

    #[test]
    fn missing_owner_port_id_has_no_canvas_position() {
        let graph = sample_graph();
        let node = graph.node("node_a").expect("sample node must exist");

        let position = port_canvas_position(node, PortId::NULL);

        assert_eq!(position, None);
    }
}
