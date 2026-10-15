//! Graph commands — apply `GraphAction` events to `EditorGraph` and sync
//! changes back to the pipeline.
//!
//! Two layers:
//! 1. Pure mutation functions (`apply_graph_action`) that directly modify graph
//!    and pipeline — used for non-undoable paths or internal use.
//! 2. `graph_action_to_command()` that converts a `GraphAction` into a Command
//!    object for the undo/redo system. The canvas uses this path.

use crate::commands::node_commands::{
    CreateConnectionCommand, DeleteConnectionCommand, MoveNodeCommand,
};
use crate::commands::Command;
use crate::interaction::GraphAction;
use chrono::Utc;
use seaglass_kernel::editor::{GraphError, Position};
use seaglass_kernel::pipeline::InputSource;
use seaglass_types::pipeline::editor_graph::EditorGraph;
use seaglass_types::pipeline::editor_layout::try_auto_layout;
use seaglass_types::pipeline::pipeline::Pipeline;
use seaglass_ui_model::flow::editor_layout::{EditorLayoutError, LayoutConfig};

// Use web_time for WASM compatibility
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// Apply a single graph action to the editor graph and sync to pipeline.
///
/// Returns `Ok(true)` if the graph was modified, `Ok(false)` for view-only
/// changes (selection), or `Err` if the operation failed.
pub fn apply_graph_action(
    action: &GraphAction,
    graph: &mut EditorGraph,
    pipeline: &mut Pipeline,
) -> Result<bool, GraphError> {
    match action {
        GraphAction::EdgeCreated { source, target } => {
            let source_node_id = graph.port_owner(*source).map(str::to_string);
            let target_node_id = graph.port_owner(*target).map(str::to_string);
            graph.add_edge(*source, *target)?;
            if let (Some(source_node_id), Some(target_node_id)) = (source_node_id, target_node_id) {
                if let Some(target_node) = pipeline
                    .pipeline
                    .iter_mut()
                    .find(|node| node.id == target_node_id)
                {
                    target_node.input_source = InputSource::Node(source_node_id);
                }
            }
            Ok(true)
        }

        GraphAction::EdgeDeleted { source, target } => {
            let target_node_id = graph.port_owner(*target).map(str::to_string);
            graph.remove_edge(*source, *target)?;
            if let Some(node_id) = target_node_id {
                if let Some(target_node) =
                    pipeline.pipeline.iter_mut().find(|node| node.id == node_id)
                {
                    target_node.input_source = InputSource::Original;
                }
            }
            Ok(true)
        }

        GraphAction::NodeMoved { node_id, x, y } => {
            if let Some(editor_node) = graph.node_mut(node_id) {
                editor_node.x = *x;
                editor_node.y = *y;
            }

            // Sync position back to pipeline node.
            if let Some(pipeline_node) = pipeline.pipeline.iter_mut().find(|n| n.id == *node_id) {
                pipeline_node.position = Some(Position::new(*x, *y));
            }
            Ok(true)
        }

        // View-only actions — no graph or pipeline mutation.
        GraphAction::SelectionChanged { .. }
        | GraphAction::WiringStarted { .. }
        | GraphAction::WiringCancelled => Ok(false),
    }
}

/// Apply multiple graph actions in sequence.
///
/// Stops on first error and returns it. Returns the count of actions
/// that modified the graph.
pub fn apply_graph_actions(
    actions: &[GraphAction],
    graph: &mut EditorGraph,
    pipeline: &mut Pipeline,
) -> Result<u32, GraphError> {
    let mut modified_count = 0;
    for action in actions {
        if apply_graph_action(action, graph, pipeline)? {
            modified_count += 1;
        }
    }
    Ok(modified_count)
}

/// Run auto-layout on the editor graph and sync positions back to the pipeline.
///
/// Returns the number of nodes that were repositioned.
pub fn auto_layout_command(
    graph: &mut EditorGraph,
    config: &LayoutConfig,
    pipeline: &mut Pipeline,
) -> Result<u32, EditorLayoutError> {
    let repositioned_count = try_auto_layout(graph, config)?;

    // Sync positions back to pipeline nodes only after the pure layout succeeds.
    for node in graph.nodes() {
        if let Some(pipeline_node) = pipeline.pipeline.iter_mut().find(|n| n.id == node.node_id) {
            pipeline_node.position = Some(Position::new(node.x, node.y));
        }
    }
    Ok(repositioned_count)
}

// ---------------------------------------------------------------------------
// GraphAction → Command conversion
// ---------------------------------------------------------------------------

/// Convert a `GraphAction` into a `Command` for the undo/redo system.
///
/// Returns `None` for view-only actions (`SelectionChanged`, `WiringStarted`,
/// `WiringCancelled`) that don't mutate pipeline state and don't need undo
/// tracking.
///
/// The `graph` reference is read-only — used only to resolve port IDs to
/// node IDs via `port_owner()`.
pub fn graph_action_to_command_at(
    action: &GraphAction,
    graph: &EditorGraph,
    move_timestamp: Instant,
    created_at: chrono::DateTime<Utc>,
) -> Option<Box<dyn Command>> {
    match action {
        GraphAction::EdgeCreated { source, target } => {
            let from_node = graph.port_owner(*source)?;
            let to_node = graph.port_owner(*target)?;
            Some(Box::new(CreateConnectionCommand::new_at(
                from_node, to_node, created_at,
            )))
        }

        GraphAction::EdgeDeleted { source: _, target } => {
            let target_node = graph.port_owner(*target)?;
            Some(Box::new(DeleteConnectionCommand::new_at(
                target_node,
                created_at,
            )))
        }

        GraphAction::NodeMoved { node_id, x, y } => {
            let position = (f64::from(*x), f64::from(*y));
            Some(Box::new(MoveNodeCommand::new_at(
                node_id,
                position,
                move_timestamp,
                created_at,
            )))
        }

        // View-only actions — no pipeline mutation, no undo tracking.
        GraphAction::SelectionChanged { .. }
        | GraphAction::WiringStarted { .. }
        | GraphAction::WiringCancelled => None,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_kernel::editor::PortSpec;
    use seaglass_types::pipeline::Node;

    const SOURCE_NODE_ID: &str = "source";
    const TARGET_NODE_ID: &str = "target";
    const INPUT_LABEL: &str = "in";
    const OUTPUT_LABEL: &str = "out";
    const DATAFRAME_KIND: &str = "dataframe";
    const INVALID_SPACING_PX: f32 = -1.0;
    const EXPECTED_REPOSITIONED_COUNT: u32 = 2;
    const INITIAL_POSITION_PX: f32 = 0.0;

    fn port_spec(label: &str) -> PortSpec {
        PortSpec::new(label, DATAFRAME_KIND)
    }

    fn add_editor_node(graph: &mut EditorGraph, node_id: &str) {
        graph
            .add_node(
                node_id,
                node_id,
                &[port_spec(INPUT_LABEL)],
                &[port_spec(OUTPUT_LABEL)],
            )
            .expect("editor node should be inserted");
    }

    fn editor_graph() -> EditorGraph {
        let mut graph = EditorGraph::new();
        add_editor_node(&mut graph, SOURCE_NODE_ID);
        add_editor_node(&mut graph, TARGET_NODE_ID);
        graph
    }

    fn pipeline() -> Pipeline {
        Pipeline::with_nodes(vec![
            Node::new(SOURCE_NODE_ID, SOURCE_NODE_ID),
            Node::new(TARGET_NODE_ID, TARGET_NODE_ID),
        ])
    }

    fn pipeline_position(pipeline: &Pipeline, node_id: &str) -> Option<Position> {
        pipeline
            .pipeline
            .iter()
            .find(|node| node.id == node_id)
            .and_then(|node| node.position)
    }

    #[test]
    fn auto_layout_command_syncs_positions_after_successful_plan() {
        let mut graph = editor_graph();
        let mut pipeline = pipeline();

        let count = auto_layout_command(&mut graph, &LayoutConfig::default(), &mut pipeline)
            .expect("valid layout should sync positions");

        assert_eq!(count, EXPECTED_REPOSITIONED_COUNT);
        assert!(pipeline_position(&pipeline, SOURCE_NODE_ID).is_some());
        assert!(pipeline_position(&pipeline, TARGET_NODE_ID).is_some());
    }

    #[test]
    fn auto_layout_command_rejects_invalid_layout_before_pipeline_sync() {
        let mut graph = editor_graph();
        let mut pipeline = pipeline();
        let config = LayoutConfig {
            h_spacing: INVALID_SPACING_PX,
            ..LayoutConfig::default()
        };

        let error = auto_layout_command(&mut graph, &config, &mut pipeline)
            .expect_err("invalid layout should fail before sync");

        assert!(matches!(
            error,
            EditorLayoutError::InvalidPositiveSpacing { .. }
        ));
        assert_eq!(pipeline_position(&pipeline, SOURCE_NODE_ID), None);
        assert_eq!(pipeline_position(&pipeline, TARGET_NODE_ID), None);
        assert_eq!(
            graph
                .node(SOURCE_NODE_ID)
                .expect("source node should exist")
                .x,
            INITIAL_POSITION_PX
        );
    }
}
