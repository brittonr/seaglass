//! Compatibility bridge for flow node layout helpers.
//!
//! Pure UI graph layout logic lives in `seaglass-ui-model`; this module adapts
//! legacy `seaglass-types::pipeline::Node` callers.

use crate::pipeline::{Node, Position};
use seaglass_ui_model::flow::node_layout as core;
use seaglass_ui_model::flow::types::{
    position_to_ui_point, ui_point_to_position, SerPoint, UiPoint,
};

pub use core::{FlowLayoutNode, LayoutNode};

impl FlowLayoutNode for Node {
    fn flow_position(&self) -> Option<UiPoint> {
        self.position.map(position_to_ui_point)
    }

    fn set_flow_position(&mut self, position: UiPoint) {
        let position: Position = ui_point_to_position(position);
        self.position = Some(position);
    }
}

/// Arranges the given list of `Node`s in a simple grid layout,
/// for a visual "auto-placement" or "reset" in the UI.
pub fn arrange_nodes_in_grid(nodes: &mut [Node]) {
    core::arrange_nodes_in_grid(nodes);
}

/// Finds a free position for a newly created `Node` so that it doesn't
/// overlap existing nodes.
pub fn find_free_position(nodes: &[Node]) -> SerPoint {
    core::find_free_position(nodes)
}
