//! Thin shell adapter that runs add/connect/move node commands through the
//! alloc-only kernel durable models.

use crate::commands::{CommandError, CommandResult};
use seaglass_kernel::editor::{
    reduce_add_node, reduce_connect_nodes, reduce_move_node, ConnectNodesRequest, ConnectionKind,
    Position, ReducerError,
};
use seaglass_types::pipeline::dag::has_cycle;
use seaglass_types::pipeline::{Node, Pipeline};

pub struct KernelConnection<'a> {
    pub source_node_id: &'a str,
    pub target_node_id: &'a str,
    pub unmatched: bool,
}

pub fn add_node(pipeline: &mut Pipeline, node: &Node) -> CommandResult {
    let mut kernel_pipeline = pipeline.durable_spec();
    let kernel_node = node.durable_spec();
    reduce_add_node(&mut kernel_pipeline, kernel_node).map_err(map_reducer_error)?;
    let inserted = kernel_pipeline
        .node(&node.id)
        .ok_or_else(|| missing_node_error(&node.id))?;
    pipeline.pipeline.push(Node::from_durable_spec(inserted));
    pipeline.force_rebuild_index();
    Ok(())
}

pub fn connect_nodes(pipeline: &mut Pipeline, connection: KernelConnection<'_>) -> CommandResult {
    validate_connection(pipeline, &connection)?;

    let mut kernel_pipeline = pipeline.durable_spec();
    let connection_kind = if connection.unmatched {
        ConnectionKind::Unmatched
    } else {
        ConnectionKind::Matched
    };
    reduce_connect_nodes(
        &mut kernel_pipeline,
        ConnectNodesRequest {
            source_node_id: connection.source_node_id,
            target_node_id: connection.target_node_id,
            connection_kind,
        },
    )
    .map_err(map_reducer_error)?;
    let target_spec = kernel_pipeline
        .node(connection.target_node_id)
        .ok_or_else(|| missing_node_error(connection.target_node_id))?;
    let target_node = pipeline
        .get_node_by_id_mut(connection.target_node_id)
        .ok_or_else(|| missing_node_error(connection.target_node_id))?;
    target_node.apply_durable_spec(target_spec);
    Ok(())
}

pub fn move_node(pipeline: &mut Pipeline, node_id: &str, new_position: Position) -> CommandResult {
    let mut kernel_pipeline = pipeline.durable_spec();
    reduce_move_node(&mut kernel_pipeline, node_id, new_position).map_err(map_reducer_error)?;
    let moved_spec = kernel_pipeline
        .node(node_id)
        .ok_or_else(|| missing_node_error(node_id))?;
    let moved_node = pipeline
        .get_node_by_id_mut(node_id)
        .ok_or_else(|| missing_node_error(node_id))?;
    moved_node.apply_durable_spec(moved_spec);
    Ok(())
}

pub(crate) fn validate_connection(
    pipeline: &Pipeline,
    connection: &KernelConnection<'_>,
) -> CommandResult {
    let source = pipeline
        .get_node_by_id(connection.source_node_id)
        .ok_or_else(|| {
            CommandError::InvalidState(format!(
                "Source node {} not found",
                connection.source_node_id
            ))
        })?;
    let target = pipeline
        .get_node_by_id(connection.target_node_id)
        .ok_or_else(|| {
            CommandError::InvalidState(format!(
                "Target node {} not found",
                connection.target_node_id
            ))
        })?;
    let source_roles = seaglass_kernel::editor::node_port_role_facts(&source.durable_spec())
        .map_err(|error| CommandError::InvalidState(error.to_string()))?;
    let target_roles = seaglass_kernel::editor::node_port_role_facts(&target.durable_spec())
        .map_err(|error| CommandError::InvalidState(error.to_string()))?;
    if !target_roles.primary_input {
        return Err(CommandError::InvalidState(format!(
            "Node {} does not accept a primary input",
            connection.target_node_id
        )));
    }
    if !source_roles.matched_output || (connection.unmatched && !source_roles.unmatched_output) {
        return Err(CommandError::InvalidState(format!(
            "Node {} does not expose the requested output port",
            connection.source_node_id
        )));
    }
    if has_cycle(
        &pipeline.pipeline,
        connection.source_node_id,
        connection.target_node_id,
    ) {
        return Err(CommandError::InvalidState(
            "This connection would create a cycle".to_string(),
        ));
    }
    Ok(())
}

fn map_reducer_error(error: ReducerError) -> CommandError {
    CommandError::InvalidState(error.to_string())
}

fn missing_node_error(node_id: &str) -> CommandError {
    CommandError::InvalidState(format!("Node {node_id} not found after kernel reduction"))
}
