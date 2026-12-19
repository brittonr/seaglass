//! Web-owned pipeline state port and typed state operations.
//!
//! Raw Dioxus radio access stays in this shell module. Components should prefer
//! focused handles such as `PipelineSelectionHandle` when they only need a named
//! query or mutation.

use crate::models::DataChannel;
use dioxus_radio::prelude::Radio;
use seaglass_types::pipeline::Pipeline;
use seaglass_ui_model::{
    apply_node_selection_intent, NodeSelectionIntent, NodeSelectionNoopReason, NodeSelectionOrigin,
    NodeSelectionOutcome, NodeSelectionState,
};

/// Named request for selecting a node in the active pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectNodeRequest {
    pub node_id: String,
    pub origin: NodeSelectionOrigin,
}

/// Typed state operations supported by the first pipeline state port slice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipelineStateOperation {
    SelectNode(SelectNodeRequest),
    ClearSelection,
}

/// No-op reasons returned by typed state operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelineStateNoopReason {
    EmptyNodeId,
    EmptyPipeline,
    MissingNodeId,
    DuplicateSelection,
    StaleAgentRequest,
    NoSelectionChanged,
}

/// Result of applying a typed state operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelineStateOperationResult {
    Applied,
    Noop(PipelineStateNoopReason),
}

/// Pure core for applying a typed pipeline state operation.
pub fn apply_pipeline_state_operation(
    pipeline: &mut Pipeline,
    operation: PipelineStateOperation,
) -> PipelineStateOperationResult {
    let state = current_selection_state(pipeline);
    let known_node_ids = known_node_ids(pipeline);
    let intent = match operation {
        PipelineStateOperation::SelectNode(request) => NodeSelectionIntent::SelectNode {
            node_id: request.node_id,
            origin: request.origin,
        },
        PipelineStateOperation::ClearSelection => NodeSelectionIntent::Clear,
    };
    let outcome = apply_node_selection_intent(&state, &known_node_ids, intent);
    apply_selection_outcome(pipeline, outcome)
}

fn current_selection_state(pipeline: &Pipeline) -> NodeSelectionState {
    NodeSelectionState::single(pipeline.selected_node_id.clone())
}

fn known_node_ids(pipeline: &Pipeline) -> Vec<String> {
    pipeline
        .pipeline
        .iter()
        .map(|node| node.id.to_string())
        .collect()
}

fn noop_reason(reason: NodeSelectionNoopReason) -> PipelineStateNoopReason {
    match reason {
        NodeSelectionNoopReason::EmptyNodeId => PipelineStateNoopReason::EmptyNodeId,
        NodeSelectionNoopReason::EmptyPipeline => PipelineStateNoopReason::EmptyPipeline,
        NodeSelectionNoopReason::MissingNodeId => PipelineStateNoopReason::MissingNodeId,
        NodeSelectionNoopReason::DuplicateSelection => PipelineStateNoopReason::DuplicateSelection,
        NodeSelectionNoopReason::StaleAgentRequest => PipelineStateNoopReason::StaleAgentRequest,
        NodeSelectionNoopReason::NoSelectionChanged => PipelineStateNoopReason::NoSelectionChanged,
    }
}

fn apply_selection_outcome(
    pipeline: &mut Pipeline,
    outcome: NodeSelectionOutcome,
) -> PipelineStateOperationResult {
    match outcome {
        NodeSelectionOutcome::Applied { state, .. } => {
            pipeline.selected_node_id = state.primary_selected_node_id().map(ToString::to_string);
            PipelineStateOperationResult::Applied
        }
        NodeSelectionOutcome::Noop { reason, .. } => {
            PipelineStateOperationResult::Noop(noop_reason(reason))
        }
    }
}

/// Shell port that owns raw radio reads and writes for pipeline state.
pub struct PipelineStatePort<'a> {
    radio: &'a mut Radio<Pipeline, DataChannel>,
}

impl<'a> PipelineStatePort<'a> {
    pub fn new(radio: &'a mut Radio<Pipeline, DataChannel>) -> Self {
        Self { radio }
    }

    pub fn selected_node_id(&self) -> Option<String> {
        self.radio.read().selected_node_id.clone()
    }

    pub fn apply(&mut self, operation: PipelineStateOperation) -> PipelineStateOperationResult {
        let mut pipeline = self.radio.write();
        apply_pipeline_state_operation(&mut pipeline, operation)
    }
}

/// Focused component handle for selecting nodes without exposing raw radio.
#[derive(Clone, Copy, PartialEq)]
pub struct PipelineSelectionHandle {
    radio: Radio<Pipeline, DataChannel>,
}

impl PipelineSelectionHandle {
    pub fn new(radio: Radio<Pipeline, DataChannel>) -> Self {
        Self { radio }
    }

    pub fn select_node(self, node_id: &str) -> PipelineStateOperationResult {
        self.select_node_from(node_id, NodeSelectionOrigin::Sidebar)
    }

    pub fn select_node_from(
        self,
        node_id: &str,
        origin: NodeSelectionOrigin,
    ) -> PipelineStateOperationResult {
        let mut radio = self.radio;
        let mut port = PipelineStatePort::new(&mut radio);
        port.apply(PipelineStateOperation::SelectNode(SelectNodeRequest {
            node_id: node_id.to_string(),
            origin,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_NODE_ID: &str = "node-a";
    const PADDED_NODE_ID: &str = "  node-a  ";
    const EMPTY_NODE_ID: &str = "";
    const WHITESPACE_NODE_ID: &str = "   ";
    const MISSING_NODE_ID: &str = "missing-node";

    fn pipeline_with_node() -> Pipeline {
        Pipeline::with_nodes(vec![seaglass_types::pipeline::Node::new(
            VALID_NODE_ID.try_into().expect("valid fixture ID"),
            "Valid node",
        )])
    }

    fn select_request(node_id: &str) -> PipelineStateOperation {
        PipelineStateOperation::SelectNode(SelectNodeRequest {
            node_id: node_id.to_string(),
            origin: NodeSelectionOrigin::Mouse,
        })
    }

    #[test]
    fn select_node_operation_updates_selected_node() {
        let mut pipeline = pipeline_with_node();

        let result = apply_pipeline_state_operation(&mut pipeline, select_request(VALID_NODE_ID));

        assert_eq!(result, PipelineStateOperationResult::Applied);
        assert_eq!(pipeline.selected_node_id.as_deref(), Some(VALID_NODE_ID));
    }

    #[test]
    fn select_node_operation_trims_node_id() {
        let mut pipeline = pipeline_with_node();

        let result = apply_pipeline_state_operation(&mut pipeline, select_request(PADDED_NODE_ID));

        assert_eq!(result, PipelineStateOperationResult::Applied);
        assert_eq!(pipeline.selected_node_id.as_deref(), Some(VALID_NODE_ID));
    }

    #[test]
    fn select_node_operation_rejects_empty_node_id() {
        let mut pipeline = pipeline_with_node();

        let result = apply_pipeline_state_operation(&mut pipeline, select_request(EMPTY_NODE_ID));

        assert_eq!(
            result,
            PipelineStateOperationResult::Noop(PipelineStateNoopReason::EmptyNodeId)
        );
        assert_eq!(pipeline.selected_node_id, None);
    }

    #[test]
    fn select_node_operation_rejects_whitespace_node_id() {
        let mut pipeline = pipeline_with_node();

        let result =
            apply_pipeline_state_operation(&mut pipeline, select_request(WHITESPACE_NODE_ID));

        assert_eq!(
            result,
            PipelineStateOperationResult::Noop(PipelineStateNoopReason::EmptyNodeId)
        );
        assert_eq!(pipeline.selected_node_id, None);
    }

    #[test]
    fn select_node_operation_rejects_missing_node() {
        let mut pipeline = pipeline_with_node();

        let result = apply_pipeline_state_operation(&mut pipeline, select_request(MISSING_NODE_ID));

        assert_eq!(
            result,
            PipelineStateOperationResult::Noop(PipelineStateNoopReason::MissingNodeId)
        );
        assert_eq!(pipeline.selected_node_id, None);
    }

    #[test]
    fn clear_selection_operation_clears_selected_node() {
        let mut pipeline = pipeline_with_node();
        pipeline.selected_node_id = Some(VALID_NODE_ID.to_string());

        let result =
            apply_pipeline_state_operation(&mut pipeline, PipelineStateOperation::ClearSelection);

        assert_eq!(result, PipelineStateOperationResult::Applied);
        assert_eq!(pipeline.selected_node_id, None);
    }
}
