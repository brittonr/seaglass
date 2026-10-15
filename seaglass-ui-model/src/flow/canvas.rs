#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::excessive_file_length,
        tigerstyle::underscore_in_module_filename,
        reason = "flow canvas model keeps UI-domain filename and pure canvas derivations together"
    )
)]
//! Pure flow canvas display derivations.
//!
//! This module owns UI rendering facts over minimal node views so web shells do
//! not need to keep deterministic canvas logic coupled to durable pipeline node
//! types.

use crate::flow::state::{ContextMenuTarget, VisualGraphState};
use crate::flow::types::UiPoint;

const DEFAULT_NODE_POSITION: UiPoint = UiPoint::new(0.0, 0.0);
const SNAP_TARGET_EPSILON: f32 = 0.1;
const ONE_BASED_INDEX_OFFSET: u32 = 1;

/// Input-source shape needed for canvas labels and connection badges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasInputSourceKind {
    File,
    Node,
    Split,
    Other,
}

/// Node identity and connection facts required by canvas derivations.
pub trait CanvasNodeIdentity {
    fn canvas_id(&self) -> &str;
    fn canvas_input_source_kind(&self) -> CanvasInputSourceKind;
    fn canvas_input_node_id(&self) -> Option<&str>;
    fn canvas_join_node_id(&self) -> Option<&str>;
    fn canvas_has_conditional_split(&self) -> bool;
}

/// Node geometry facts required by canvas derivations.
pub trait CanvasNodeGeometry {
    fn canvas_position(&self) -> Option<UiPoint>;
    fn canvas_input_port_position(&self) -> UiPoint;
    fn canvas_output_port_position(&self) -> UiPoint;
}

/// Optional node output metrics displayed by the canvas shell.
pub trait CanvasNodeMetrics {
    fn canvas_row_count(&self) -> Option<u64>;
    fn canvas_column_count(&self) -> Option<u32>;
}

/// Complete node view composed from cohesive canvas fact roles.
pub trait CanvasNodeView: CanvasNodeIdentity + CanvasNodeGeometry + CanvasNodeMetrics {}

impl<T> CanvasNodeView for T where T: CanvasNodeIdentity + CanvasNodeGeometry + CanvasNodeMetrics {}

/// Context-menu rendering facts.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextMenuView {
    pub menu_state: crate::flow::state::ContextMenuState,
    pub target_has_input: bool,
    pub target_has_split: bool,
}

/// Node-card rendering facts.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeCardView {
    pub screen_x: f32,
    pub screen_y: f32,
    pub is_selected: bool,
    pub is_connected: bool,
    pub node_index: u32,
    pub source_type: String,
    pub is_connect_candidate: bool,
    pub is_snap_target: bool,
    pub fanout_count: u64,
    pub has_split: bool,
    pub row_count: Option<u64>,
    pub column_count: Option<u32>,
}

/// Inputs for deriving node-card rendering facts.
pub struct NodeCardInput<'a, N> {
    pub index: usize,
    pub node: &'a N,
    pub selected_node_id: Option<&'a str>,
    pub state: &'a VisualGraphState,
    pub nodes: &'a [N],
}

/// Build context-menu rendering facts, if a context menu is open.
pub fn context_menu<N: CanvasNodeView>(
    state: &VisualGraphState,
    nodes: &[N],
) -> Option<ContextMenuView> {
    state.context_menu.clone().map(|menu_state| {
        let (target_has_input, target_has_split) = target_flags(&menu_state.target, nodes);
        ContextMenuView {
            menu_state,
            target_has_input,
            target_has_split,
        }
    })
}

/// Build node-card rendering facts from minimal node inputs.
pub fn node_card<N: CanvasNodeView>(input: NodeCardInput<'_, N>) -> NodeCardView {
    debug_assert!(!input.node.canvas_id().is_empty());
    debug_assert!(input.state.zoom.is_finite());

    let position = input.canvas_position_or_default();
    let screen_x = position.x * input.state.zoom + input.state.pan_x;
    let screen_y = position.y * input.state.zoom + input.state.pan_y;
    let node_id = input.node.canvas_id();
    let selected_node_id = input.selected_node_id;
    let is_selected = selected_node_id == Some(node_id);
    let is_connected = input.node.canvas_input_node_id().is_some();
    let node_index = display_node_index(input.index);
    let source_type = source_type_label(input.node.canvas_input_source_kind());
    let is_connect_candidate = input.state.keyboard_connect_candidate.as_deref() == Some(node_id);
    let is_snap_target = is_snap_target(input.state, input.node);
    let fanout_count = compute_fanout_count(node_id, input.nodes);
    let has_split = input.node.canvas_has_conditional_split();
    let row_count = input.node.canvas_row_count();
    let column_count = input.node.canvas_column_count();

    NodeCardView {
        screen_x,
        screen_y,
        is_selected,
        is_connected,
        node_index,
        source_type,
        is_connect_candidate,
        is_snap_target,
        fanout_count,
        has_split,
        row_count,
        column_count,
    }
}

impl<N: CanvasNodeView> NodeCardInput<'_, N> {
    fn canvas_position_or_default(&self) -> UiPoint {
        self.node.canvas_position().unwrap_or(DEFAULT_NODE_POSITION)
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "context target lookup dispatches through runtime node-view trait methods"
    )
)]
fn target_flags<N: CanvasNodeView>(target: &ContextMenuTarget, nodes: &[N]) -> (bool, bool) {
    match target {
        ContextMenuTarget::Node(node_id) => {
            let node = nodes
                .iter()
                .find(|candidate| candidate.canvas_id() == node_id);
            (
                node.is_some_and(|candidate| candidate.canvas_input_node_id().is_some()),
                node.is_some_and(CanvasNodeIdentity::canvas_has_conditional_split),
            )
        }
        ContextMenuTarget::Canvas => (false, false),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked platform-width conversion uses the non-const TryFrom trait API"
    )
)]
fn display_node_index(index: usize) -> u32 {
    match u32::try_from(index) {
        Ok(node_index) => node_index.saturating_add(ONE_BASED_INDEX_OFFSET),
        Err(_) => u32::MAX,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "source labels allocate owned UI text and new source kinds require explicit presentation semantics"
    )
)]
fn source_type_label(input_source: CanvasInputSourceKind) -> String {
    match input_source {
        CanvasInputSourceKind::File => "FILE".to_string(),
        CanvasInputSourceKind::Node => "NODE".to_string(),
        CanvasInputSourceKind::Split => "SPLIT".to_string(),
        CanvasInputSourceKind::Other => String::new(),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "snap detection dispatches through runtime node-view geometry methods"
    )
)]
fn is_snap_target<N: CanvasNodeView>(state: &VisualGraphState, node: &N) -> bool {
    state.snapped_position.is_some_and(|snap| {
        let input_pos = node.canvas_input_port_position();
        let output_pos = node.canvas_output_port_position();
        close_to_snap_target(snap.x - input_pos.x) && close_to_snap_target(snap.y - input_pos.y)
            || close_to_snap_target(snap.x - output_pos.x)
                && close_to_snap_target(snap.y - output_pos.y)
    })
}

const fn close_to_snap_target(delta: f32) -> bool {
    debug_assert!(delta.is_finite());

    delta.abs() < SNAP_TARGET_EPSILON
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "fanout counting uses runtime node-view dispatch and checked platform-width conversion"
    )
)]
fn compute_fanout_count<N: CanvasNodeView>(node_id: &str, nodes: &[N]) -> u64 {
    let fanout_count = nodes
        .iter()
        .filter(|node| {
            node.canvas_input_node_id() == Some(node_id)
                || node.canvas_join_node_id() == Some(node_id)
        })
        .count();
    match u64::try_from(fanout_count) {
        Ok(count) => count,
        Err(_) => u64::MAX,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::state::ContextMenuState;

    const SOURCE_ID: &str = "source";
    const TARGET_ID: &str = "target";
    const JOIN_ID: &str = "join";
    const FIRST_INDEX: usize = 0;
    const SECOND_INDEX: usize = 1;
    const NODE_X: f32 = 10.0;
    const NODE_Y: f32 = 20.0;
    const PAN_X: f32 = 5.0;
    const PAN_Y: f32 = 7.0;
    const ZOOM: f32 = 2.0;
    const INPUT_PORT_X: f32 = 10.0;
    const INPUT_PORT_Y: f32 = 60.0;
    const OUTPUT_PORT_X: f32 = 210.0;
    const OUTPUT_PORT_Y: f32 = 60.0;
    const ROW_COUNT: u64 = 42;
    const COLUMN_COUNT: u32 = 7;
    const DEFAULT_SCREEN_COORDINATE: f32 = 0.0;
    const EXPECTED_SOURCE_FANOUT: u64 = 2;

    #[derive(Debug, Clone)]
    struct TestNode {
        id: String,
        position: Option<UiPoint>,
        input_kind: CanvasInputSourceKind,
        input_node_id: Option<String>,
        join_node_id: Option<String>,
        has_split: bool,
        row_count: Option<u64>,
        column_count: Option<u32>,
    }

    impl TestNode {
        fn new(id: &str) -> Self {
            Self {
                id: id.to_string(),
                position: Some(UiPoint::new(NODE_X, NODE_Y)),
                input_kind: CanvasInputSourceKind::Other,
                input_node_id: None,
                join_node_id: None,
                has_split: false,
                row_count: None,
                column_count: None,
            }
        }
    }

    impl CanvasNodeIdentity for TestNode {
        fn canvas_id(&self) -> &str {
            &self.id
        }

        fn canvas_input_source_kind(&self) -> CanvasInputSourceKind {
            self.input_kind
        }

        fn canvas_input_node_id(&self) -> Option<&str> {
            self.input_node_id.as_deref()
        }

        fn canvas_join_node_id(&self) -> Option<&str> {
            self.join_node_id.as_deref()
        }

        fn canvas_has_conditional_split(&self) -> bool {
            self.has_split
        }
    }

    impl CanvasNodeGeometry for TestNode {
        fn canvas_position(&self) -> Option<UiPoint> {
            self.position
        }

        fn canvas_input_port_position(&self) -> UiPoint {
            UiPoint::new(INPUT_PORT_X, INPUT_PORT_Y)
        }

        fn canvas_output_port_position(&self) -> UiPoint {
            UiPoint::new(OUTPUT_PORT_X, OUTPUT_PORT_Y)
        }
    }

    impl CanvasNodeMetrics for TestNode {
        fn canvas_row_count(&self) -> Option<u64> {
            self.row_count
        }

        fn canvas_column_count(&self) -> Option<u32> {
            self.column_count
        }
    }

    #[test]
    fn node_card_derives_positive_canvas_facts() {
        let mut state = VisualGraphState {
            zoom: ZOOM,
            pan_x: PAN_X,
            pan_y: PAN_Y,
            keyboard_connect_candidate: Some(SOURCE_ID.to_string()),
            snapped_position: Some(UiPoint::new(OUTPUT_PORT_X, OUTPUT_PORT_Y)),
            ..VisualGraphState::default()
        };
        let mut source = TestNode::new(SOURCE_ID);
        source.input_kind = CanvasInputSourceKind::File;
        source.has_split = true;
        source.row_count = Some(ROW_COUNT);
        source.column_count = Some(COLUMN_COUNT);
        let mut target = TestNode::new(TARGET_ID);
        target.input_kind = CanvasInputSourceKind::Node;
        target.input_node_id = Some(SOURCE_ID.to_string());
        let mut join = TestNode::new(JOIN_ID);
        join.join_node_id = Some(SOURCE_ID.to_string());
        let nodes = vec![source, target, join];

        let card = node_card(NodeCardInput {
            index: FIRST_INDEX,
            node: &nodes[FIRST_INDEX],
            selected_node_id: Some(SOURCE_ID),
            state: &state,
            nodes: &nodes,
        });

        assert_eq!(card.screen_x, NODE_X * ZOOM + PAN_X);
        assert_eq!(card.screen_y, NODE_Y * ZOOM + PAN_Y);
        assert!(card.is_selected);
        assert_eq!(card.node_index, ONE_BASED_INDEX_OFFSET);
        assert_eq!(card.source_type, "FILE");
        assert!(card.is_connect_candidate);
        assert!(card.is_snap_target);
        assert_eq!(card.fanout_count, EXPECTED_SOURCE_FANOUT);
        assert!(card.has_split);
        assert_eq!(card.row_count, Some(ROW_COUNT));
        assert_eq!(card.column_count, Some(COLUMN_COUNT));

        state.keyboard_connect_candidate = None;
        let target_card = node_card(NodeCardInput {
            index: SECOND_INDEX,
            node: &nodes[SECOND_INDEX],
            selected_node_id: Some(SOURCE_ID),
            state: &state,
            nodes: &nodes,
        });
        assert_eq!(target_card.source_type, "NODE");
        assert!(target_card.is_connected);
    }

    #[test]
    fn node_card_handles_missing_position_and_unknown_source() {
        let state = VisualGraphState::default();
        let mut node = TestNode::new(SOURCE_ID);
        node.position = None;
        node.input_kind = CanvasInputSourceKind::Other;
        let nodes = vec![node];

        let card = node_card(NodeCardInput {
            index: FIRST_INDEX,
            node: &nodes[FIRST_INDEX],
            selected_node_id: None,
            state: &state,
            nodes: &nodes,
        });

        assert_eq!(card.screen_x, DEFAULT_SCREEN_COORDINATE);
        assert_eq!(card.screen_y, DEFAULT_SCREEN_COORDINATE);
        assert!(!card.is_selected);
        assert_eq!(card.source_type, String::new());
        assert!(!card.is_connected);
        assert_eq!(card.fanout_count, 0);
    }

    #[test]
    fn context_menu_reports_node_flags() {
        let mut state = VisualGraphState::default();
        state.context_menu = Some(ContextMenuState {
            screen_x: PAN_X,
            screen_y: PAN_Y,
            world_pos: UiPoint::new(NODE_X, NODE_Y),
            target: ContextMenuTarget::Node(SOURCE_ID.to_string()),
        });
        let mut node = TestNode::new(SOURCE_ID);
        node.input_node_id = Some(TARGET_ID.to_string());
        node.has_split = true;
        let nodes = vec![node];

        let menu = context_menu(&state, &nodes).expect("node context menu should exist");

        assert!(menu.target_has_input);
        assert!(menu.target_has_split);
    }

    #[test]
    fn context_menu_handles_canvas_and_missing_node_targets() {
        let mut state = VisualGraphState::default();
        state.context_menu = Some(ContextMenuState {
            screen_x: PAN_X,
            screen_y: PAN_Y,
            world_pos: UiPoint::new(NODE_X, NODE_Y),
            target: ContextMenuTarget::Canvas,
        });
        let nodes = Vec::<TestNode>::new();

        let canvas_menu = context_menu(&state, &nodes).expect("canvas context menu should exist");

        assert!(!canvas_menu.target_has_input);
        assert!(!canvas_menu.target_has_split);

        state.context_menu = Some(ContextMenuState {
            screen_x: PAN_X,
            screen_y: PAN_Y,
            world_pos: UiPoint::new(NODE_X, NODE_Y),
            target: ContextMenuTarget::Node("missing".to_string()),
        });

        let missing_menu =
            context_menu(&state, &nodes).expect("missing-node context menu should exist");

        assert!(!missing_menu.target_has_input);
        assert!(!missing_menu.target_has_split);
    }

    #[test]
    fn context_menu_absent_when_state_has_no_menu() {
        let state = VisualGraphState::default();
        let nodes = Vec::<TestNode>::new();

        assert_eq!(context_menu(&state, &nodes), None);
    }
}
