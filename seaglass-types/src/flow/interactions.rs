//! Compatibility bridge for flow interaction helpers.
//!
//! Pure UI graph logic lives in `seaglass-ui-model`; this module adapts legacy
//! `seaglass-types::pipeline::Node` callers without moving runtime node types
//! into the UI model crate.

use crate::pipeline::Node;
use seaglass_ui_model::flow::interactions as core;
use seaglass_ui_model::flow::types::{position_to_ui_point, GraphNodeIndex, UiPoint};

pub use core::{is_near_point, point_in_node_rect, FlowHitNode, FlowNodeView};

/// Active port connection state: node index and whether it's an output port.
pub type ConnectingPort = Option<(GraphNodeIndex, bool)>;

/// A finalized connection between two nodes: (source_id, target_id).
pub type ConnectionPair = Option<(String, String)>;

impl FlowHitNode for Node {
    fn flow_id(&self) -> &str {
        &self.id
    }

    fn flow_top_left(&self) -> UiPoint {
        position_to_ui_point(self.position.unwrap_or_default())
    }

    fn flow_input_port(&self) -> UiPoint {
        position_to_ui_point(self.input_port_position())
    }

    fn flow_output_port(&self) -> UiPoint {
        position_to_ui_point(self.output_port_position())
    }
}

/// Finds the nearest port on another node, if we are currently
/// connecting from an existing port.
pub fn find_nearest_port(
    position: UiPoint,
    connecting_from: Option<(GraphNodeIndex, bool)>,
    nodes: &[Node],
) -> Option<UiPoint> {
    core::find_nearest_port(position, connecting_from, nodes)
}

/// Find which node (if any) contains the click position.
pub fn find_clicked_node(click_pos: UiPoint, nodes: &[Node]) -> Option<GraphNodeIndex> {
    core::find_clicked_node(click_pos, nodes)
}

/// Helper function to find clicked port.
pub fn find_clicked_port(click_pos: UiPoint, nodes: &[Node]) -> Option<(GraphNodeIndex, bool)> {
    core::find_clicked_port(click_pos, nodes)
}

/// Helper function to handle port connection - returns connection info for command execution.
pub fn handle_port_connection(
    clicked_node_idx: GraphNodeIndex,
    is_output: bool,
    connecting_from: Option<(GraphNodeIndex, bool)>,
    nodes: &[Node],
) -> (ConnectingPort, ConnectionPair) {
    core::handle_port_connection(clicked_node_idx, is_output, connecting_from, nodes)
}
