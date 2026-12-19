//! Web-shell adapters for flow canvas view-model helpers.

use seaglass_kernel::pipeline::input::InputSource;
use seaglass_types::pipeline::Node;
use seaglass_ui_model::flow::canvas_model::{
    self, CanvasInputSourceKind, CanvasNodeGeometry, CanvasNodeIdentity, CanvasNodeMetrics,
};
use seaglass_ui_model::flow::types::{position_to_ui_point, UiPoint};

pub(super) type ContextMenuView = canvas_model::ContextMenuView;
pub(super) type NodeCardView = canvas_model::NodeCardView;

pub(super) struct PipelineCanvasNode<'a> {
    node: &'a Node,
}

pub(super) struct NodeCardInput<'a> {
    pub index: usize,
    pub node: &'a PipelineCanvasNode<'a>,
    pub selected_node_id: Option<&'a str>,
    pub state: &'a crate::flow::state::VisualGraphState,
    pub nodes: &'a [PipelineCanvasNode<'a>],
}

pub(super) fn node_views(nodes: &[Node]) -> Vec<PipelineCanvasNode<'_>> {
    nodes
        .iter()
        .map(|node| PipelineCanvasNode { node })
        .collect()
}

pub(super) fn context_menu(
    state: &crate::flow::state::VisualGraphState,
    nodes: &[PipelineCanvasNode<'_>],
) -> Option<ContextMenuView> {
    canvas_model::context_menu(state, nodes)
}

pub(super) fn node_card(input: NodeCardInput<'_>) -> NodeCardView {
    canvas_model::node_card(canvas_model::NodeCardInput {
        index: input.index,
        node: input.node,
        selected_node_id: input.selected_node_id,
        state: input.state,
        nodes: input.nodes,
    })
}

impl CanvasNodeIdentity for PipelineCanvasNode<'_> {
    fn canvas_id(&self) -> &str {
        &self.node.id
    }

    fn canvas_input_source_kind(&self) -> CanvasInputSourceKind {
        match &self.node.input_source {
            InputSource::File => CanvasInputSourceKind::File,
            InputSource::Node(_) => CanvasInputSourceKind::Node,
            InputSource::NodeUnmatched(_) => CanvasInputSourceKind::Split,
            _ => CanvasInputSourceKind::Other,
        }
    }

    fn canvas_input_node_id(&self) -> Option<&str> {
        if crate::flow::events::port_available(self.node, seaglass_kernel::editor::PortRole::PrimaryInput) {
            self.node.input_source.get_node_id()
        } else {
            None
        }
    }

    fn canvas_join_node_id(&self) -> Option<&str> {
        if crate::flow::events::port_available(self.node, seaglass_kernel::editor::PortRole::JoinInput) {
            self.node.join_source.as_ref().and_then(|source| source.get_node_id())
        } else {
            None
        }
    }

    fn canvas_has_conditional_split(&self) -> bool {
        crate::flow::events::port_available(
            self.node,
            seaglass_kernel::editor::PortRole::UnmatchedOutput,
        )
    }
}

impl CanvasNodeGeometry for PipelineCanvasNode<'_> {
    fn canvas_position(&self) -> Option<UiPoint> {
        self.node
            .position
            .as_ref()
            .map(|position| UiPoint::new(position.x, position.y))
    }

    fn canvas_input_port_position(&self) -> UiPoint {
        position_to_ui_point(self.node.input_port_position())
    }

    fn canvas_output_port_position(&self) -> UiPoint {
        position_to_ui_point(self.node.output_port_position())
    }
}

impl CanvasNodeMetrics for PipelineCanvasNode<'_> {
    fn canvas_row_count(&self) -> Option<u64> {
        self.node
            .output_df
            .as_ref()
            .map(|data_frame| usize_to_u64(data_frame.height()))
    }

    fn canvas_column_count(&self) -> Option<u32> {
        self.node
            .output_df
            .as_ref()
            .map(|data_frame| usize_to_u32(data_frame.width()))
    }
}

fn usize_to_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}

fn usize_to_u32(value: usize) -> u32 {
    match u32::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u32::MAX,
    }
}
