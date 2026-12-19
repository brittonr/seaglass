//! Graph commands — apply `GraphAction` events to `EditorGraph` and sync
//! changes back to the pipeline.
//!
//! Two layers:
//! 1. Pure mutation functions (`apply_graph_action`) that directly modify graph
//!    and pipeline — used for non-undoable paths or internal use.
//! 2. `graph_action_to_command()` that converts a `GraphAction` into a Command
//!    object for the undo/redo system. The canvas uses this path.

use crate::commands::node_commands::{
    ChangeJoinSourceCommand, CreateConnectionCommand, DeleteConnectionCommand, MoveNodeCommand,
};
use crate::commands::Command;
use crate::interaction::GraphAction;
use chrono::Utc;
use seaglass_kernel::editor::{GraphError, PortDirection, PortRole, Position};
#[cfg(test)]
use seaglass_kernel::editor::{
    JOIN_INPUT_PORT_LABEL, PRIMARY_INPUT_PORT_LABEL, UNMATCHED_OUTPUT_PORT_LABEL,
};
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

struct EdgeRoles {
    from_node_id: String,
    to_node_id: String,
    source_role: PortRole,
    target_role: PortRole,
}

fn edge_roles(
    graph: &EditorGraph,
    source: seaglass_kernel::editor::PortId,
    target: seaglass_kernel::editor::PortId,
) -> Result<EdgeRoles, GraphError> {
    let source_port = graph.port(source).ok_or(GraphError::PortNotFound(source))?;
    let target_port = graph.port(target).ok_or(GraphError::PortNotFound(target))?;
    if source_port.direction != PortDirection::Output
        || target_port.direction != PortDirection::Input
    {
        return Err(GraphError::WrongDirection);
    }
    let source_role =
        PortRole::from_label(source_port.direction, &source_port.label).ok_or_else(|| {
            GraphError::UnsupportedPortTopology {
                node_id: graph.port_owner(source).unwrap_or_default().to_string(),
                reason: "unknown output role".into(),
            }
        })?;
    let target_role =
        PortRole::from_label(target_port.direction, &target_port.label).ok_or_else(|| {
            GraphError::UnsupportedPortTopology {
                node_id: graph.port_owner(target).unwrap_or_default().to_string(),
                reason: "unknown input role".into(),
            }
        })?;
    let from_id = graph
        .port_owner(source)
        .ok_or(GraphError::PortNotFound(source))?
        .to_string();
    let to_id = graph
        .port_owner(target)
        .ok_or(GraphError::PortNotFound(target))?
        .to_string();
    Ok(EdgeRoles {
        from_node_id: from_id,
        to_node_id: to_id,
        source_role,
        target_role,
    })
}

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
            let EdgeRoles {
                from_node_id: from_id,
                to_node_id: to_id,
                source_role,
                target_role,
            } = edge_roles(graph, *source, *target)?;
            let target_node = pipeline
                .pipeline
                .iter()
                .find(|node| node.id == to_id)
                .ok_or_else(|| GraphError::NodeNotFound(to_id.to_string()))?;
            let source_node = pipeline
                .pipeline
                .iter()
                .find(|node| node.id == from_id)
                .ok_or_else(|| GraphError::NodeNotFound(from_id.to_string()))?;
            let source_id = source_node.id.clone();
            let source_spec = source_node.durable_spec();
            let target_spec = target_node.durable_spec();
            let source_roles = seaglass_kernel::editor::node_port_role_facts(&source_spec)
                .map_err(|error| GraphError::UnsupportedPortTopology {
                    node_id: from_id.to_string(),
                    reason: error.to_string(),
                })?;
            let target_roles = seaglass_kernel::editor::node_port_role_facts(&target_spec)
                .map_err(|error| GraphError::UnsupportedPortTopology {
                    node_id: to_id.to_string(),
                    reason: error.to_string(),
                })?;
            if !source_roles.allows(source_role) || !target_roles.allows(target_role) {
                return Err(GraphError::UnsupportedPortTopology {
                    node_id: to_id.to_string(),
                    reason: "connection endpoint role is disabled".into(),
                });
            }
            graph.replace_edge(*source, *target)?;
            let target_node = pipeline
                .pipeline
                .iter_mut()
                .find(|node| node.id == to_id)
                .ok_or_else(|| GraphError::NodeNotFound(to_id.to_string()))?;
            let input = if source_role == PortRole::UnmatchedOutput {
                InputSource::NodeUnmatched(source_id)
            } else {
                InputSource::Node(source_id)
            };
            if target_role == PortRole::JoinInput {
                target_node.join_source = Some(input);
            } else {
                target_node.input_source = input;
            }
            Ok(true)
        }

        GraphAction::EdgeDeleted { source, target } => {
            let EdgeRoles {
                to_node_id: to_id,
                target_role,
                ..
            } = edge_roles(graph, *source, *target)?;
            if !pipeline.pipeline.iter().any(|node| node.id == to_id) {
                return Err(GraphError::NodeNotFound(to_id.to_string()));
            }
            graph.remove_edge(*source, *target)?;
            let target_node = pipeline
                .pipeline
                .iter_mut()
                .find(|node| node.id == to_id)
                .ok_or_else(|| GraphError::NodeNotFound(to_id.to_string()))?;
            if target_role == PortRole::JoinInput {
                target_node.join_source = None;
            } else {
                target_node.input_source = InputSource::Original;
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
            let EdgeRoles {
                from_node_id: from_node,
                to_node_id: to_node,
                source_role,
                target_role,
            } = edge_roles(graph, *source, *target).ok()?;
            if target_role == PortRole::JoinInput {
                let from_node = seaglass_kernel::pipeline::NodeId::try_from(from_node).ok()?;
                let join_source = if source_role == PortRole::UnmatchedOutput {
                    InputSource::NodeUnmatched(from_node)
                } else {
                    InputSource::Node(from_node)
                };
                Some(Box::new(ChangeJoinSourceCommand::new_at(
                    &to_node,
                    Some(join_source),
                    created_at,
                )))
            } else if source_role == PortRole::UnmatchedOutput {
                Some(Box::new(CreateConnectionCommand::new_unmatched_at(
                    &from_node, &to_node, created_at,
                )))
            } else {
                Some(Box::new(CreateConnectionCommand::new_at(
                    &from_node, &to_node, created_at,
                )))
            }
        }

        GraphAction::EdgeDeleted { source, target } => {
            let EdgeRoles {
                to_node_id: target_node,
                target_role,
                ..
            } = edge_roles(graph, *source, *target).ok()?;
            if target_role == PortRole::JoinInput {
                Some(Box::new(ChangeJoinSourceCommand::new_at(
                    &target_node,
                    None,
                    created_at,
                )))
            } else {
                Some(Box::new(DeleteConnectionCommand::new_at(
                    &target_node,
                    created_at,
                )))
            }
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
    use crate::state_access::{DirectStateAccess, StateAccess};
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
            Node::new(
                SOURCE_NODE_ID.try_into().expect("valid fixture ID"),
                SOURCE_NODE_ID,
            ),
            Node::new(
                TARGET_NODE_ID.try_into().expect("valid fixture ID"),
                TARGET_NODE_ID,
            ),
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
    #[test]
    fn graph_action_preserves_join_and_unmatched_roles() {
        let mut pipeline = pipeline();
        let source = pipeline.get_node_by_id_mut(SOURCE_NODE_ID).unwrap();
        source
            .transformations
            .push(seaglass_types::pipeline::Transformation {
                type_name: seaglass_types::parsed::TransformationType::ConditionalSplit,
                enabled: true,
                ..Default::default()
            });
        let target = pipeline.get_node_by_id_mut(TARGET_NODE_ID).unwrap();
        target
            .transformations
            .push(seaglass_types::pipeline::Transformation {
                type_name: seaglass_types::parsed::TransformationType::Join,
                enabled: true,
                ..Default::default()
            });
        let mut graph = EditorGraph::try_from_pipeline(&pipeline).expect("valid role graph");
        let source = graph
            .node(SOURCE_NODE_ID)
            .unwrap()
            .output_ports
            .iter()
            .find(|port| port.label == UNMATCHED_OUTPUT_PORT_LABEL)
            .unwrap()
            .id;
        let target = graph
            .node(TARGET_NODE_ID)
            .unwrap()
            .input_ports
            .iter()
            .find(|port| port.label == JOIN_INPUT_PORT_LABEL)
            .unwrap()
            .id;
        let mut state = DirectStateAccess::new(pipeline.clone());
        graph_action_to_command_at(
            &GraphAction::EdgeCreated { source, target },
            &graph,
            Instant::now(),
            chrono::DateTime::from_timestamp(0, 0).unwrap(),
        )
        .expect("valid join edge produces command")
        .execute(&mut state)
        .expect("join command executes");
        assert_eq!(
            state
                .read()
                .get_node_by_id(TARGET_NODE_ID)
                .unwrap()
                .join_source,
            Some(InputSource::NodeUnmatched(
                SOURCE_NODE_ID.try_into().expect("valid fixture ID")
            ))
        );

        apply_graph_action(
            &GraphAction::EdgeCreated { source, target },
            &mut graph,
            &mut pipeline,
        )
        .unwrap();
        assert_eq!(
            pipeline.get_node_by_id(TARGET_NODE_ID).unwrap().join_source,
            Some(InputSource::NodeUnmatched(
                SOURCE_NODE_ID.try_into().expect("valid fixture ID")
            ))
        );
        assert_eq!(
            pipeline
                .get_node_by_id(TARGET_NODE_ID)
                .unwrap()
                .input_source,
            InputSource::Original
        );
        apply_graph_action(
            &GraphAction::EdgeDeleted { source, target },
            &mut graph,
            &mut pipeline,
        )
        .unwrap();
        assert_eq!(
            pipeline.get_node_by_id(TARGET_NODE_ID).unwrap().join_source,
            None
        );
    }

    #[test]
    fn graph_action_rejects_disabled_unmatched_role_before_mutation() {
        let mut pipeline = pipeline();
        let mut graph = EditorGraph::new();
        graph
            .add_node(
                SOURCE_NODE_ID,
                SOURCE_NODE_ID,
                &[],
                &[port_spec(UNMATCHED_OUTPUT_PORT_LABEL)],
            )
            .unwrap();
        graph
            .add_node(
                TARGET_NODE_ID,
                TARGET_NODE_ID,
                &[port_spec(PRIMARY_INPUT_PORT_LABEL)],
                &[],
            )
            .unwrap();
        let source = graph.node(SOURCE_NODE_ID).unwrap().output_ports[0].id;
        let target = graph.node(TARGET_NODE_ID).unwrap().input_ports[0].id;
        let error = apply_graph_action(
            &GraphAction::EdgeCreated { source, target },
            &mut graph,
            &mut pipeline,
        )
        .unwrap_err();
        assert!(matches!(error, GraphError::UnsupportedPortTopology { .. }));
        assert!(graph.edges().is_empty());
        assert_eq!(
            pipeline
                .get_node_by_id(TARGET_NODE_ID)
                .unwrap()
                .input_source,
            InputSource::Original
        );
    }

    #[test]
    fn graph_action_rejects_custom_or_wrong_direction_roles_without_mutation() {
        let mut pipeline = pipeline();
        let mut graph = EditorGraph::new();
        graph
            .add_node(SOURCE_NODE_ID, SOURCE_NODE_ID, &[], &[port_spec("custom")])
            .unwrap();
        graph
            .add_node(
                TARGET_NODE_ID,
                TARGET_NODE_ID,
                &[port_spec(PRIMARY_INPUT_PORT_LABEL)],
                &[],
            )
            .unwrap();
        let source = graph.node(SOURCE_NODE_ID).unwrap().output_ports[0].id;
        let target = graph.node(TARGET_NODE_ID).unwrap().input_ports[0].id;
        let action = GraphAction::EdgeCreated { source, target };
        assert!(matches!(
            apply_graph_action(&action, &mut graph, &mut pipeline),
            Err(GraphError::UnsupportedPortTopology { .. })
        ));
        assert!(graph_action_to_command_at(
            &action,
            &graph,
            Instant::now(),
            chrono::DateTime::from_timestamp(0, 0).unwrap()
        )
        .is_none());
        assert!(graph.edges().is_empty());

        graph.node_mut(SOURCE_NODE_ID).unwrap().output_ports[0].label =
            PRIMARY_INPUT_PORT_LABEL.into();
        assert!(matches!(
            apply_graph_action(&action, &mut graph, &mut pipeline),
            Err(GraphError::UnsupportedPortTopology { .. })
        ));
        assert!(matches!(
            apply_graph_action(
                &GraphAction::EdgeCreated {
                    source: target,
                    target: source
                },
                &mut graph,
                &mut pipeline
            ),
            Err(GraphError::WrongDirection)
        ));
        assert!(graph.edges().is_empty());
        assert_eq!(
            pipeline
                .get_node_by_id(TARGET_NODE_ID)
                .unwrap()
                .input_source,
            InputSource::Original
        );
    }

    #[test]
    fn graph_action_rewires_occupied_primary_input_atomically() {
        let mut target_node = Node::new(
            TARGET_NODE_ID.try_into().expect("valid fixture ID"),
            TARGET_NODE_ID,
        );
        target_node
            .transformations
            .push(seaglass_types::pipeline::Transformation::new(
                "Trim",
                "name",
                "expose primary input",
            ));
        let mut pipeline = Pipeline::with_nodes(vec![
            Node::new(
                SOURCE_NODE_ID.try_into().expect("valid fixture ID"),
                SOURCE_NODE_ID,
            ),
            Node::new(
                "alternate".try_into().expect("valid fixture ID"),
                "Alternate",
            ),
            target_node,
        ]);
        let mut graph = EditorGraph::try_from_pipeline(&pipeline).unwrap();
        let first = graph.node(SOURCE_NODE_ID).unwrap().output_ports[0].id;
        let alternate = graph.node("alternate").unwrap().output_ports[0].id;
        let target = graph.node(TARGET_NODE_ID).unwrap().input_ports[0].id;
        apply_graph_action(
            &GraphAction::EdgeCreated {
                source: first,
                target,
            },
            &mut graph,
            &mut pipeline,
        )
        .unwrap();

        graph.node_mut("alternate").unwrap().output_ports[0].type_tag = "incompatible".to_string();
        let error = apply_graph_action(
            &GraphAction::EdgeCreated {
                source: alternate,
                target,
            },
            &mut graph,
            &mut pipeline,
        )
        .unwrap_err();
        assert!(matches!(error, GraphError::IncompatibleTypes { .. }));
        assert_eq!(
            graph.edges(),
            &[seaglass_kernel::editor::Edge {
                source: first,
                target,
            }]
        );
        assert_eq!(
            pipeline
                .get_node_by_id(TARGET_NODE_ID)
                .unwrap()
                .input_source,
            InputSource::Node(SOURCE_NODE_ID.try_into().expect("valid fixture ID"))
        );

        graph.node_mut("alternate").unwrap().output_ports[0].type_tag =
            seaglass_kernel::editor::DATAFRAME_PORT_TYPE_TAG.to_string();
        apply_graph_action(
            &GraphAction::EdgeCreated {
                source: alternate,
                target,
            },
            &mut graph,
            &mut pipeline,
        )
        .unwrap();
        assert_eq!(
            graph.edges(),
            &[seaglass_kernel::editor::Edge {
                source: alternate,
                target,
            }]
        );
        assert_eq!(
            pipeline
                .get_node_by_id(TARGET_NODE_ID)
                .unwrap()
                .input_source,
            InputSource::Node("alternate".try_into().expect("valid fixture ID"))
        );
    }
}
