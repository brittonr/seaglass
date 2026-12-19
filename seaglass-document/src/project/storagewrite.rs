//! Hydrate: EditorGraph → Automerge document sub-tree.
//!
//! Functional core: pure conversion. Stores durable compatibility policy,
//! skips derived fields (`port_owner`, `next_port_id`), and rejects callbacks.

use crate::common::schema_helpers::*;

/// Hydrate an EditorGraph into a parent object at key `editor_graph`.
///
/// Creates the `editor_graph` map with compatibility policy, `nodes`
/// (map keyed by node_id), and `edges` (list of {source, target} maps).
pub fn hydrate_graph(
    doc: &mut automerge::AutoCommit,
    parent: &automerge::ObjId,
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
) {
    match try_hydrate_graph(doc, parent, graph) {
        Ok(()) => {}
        Err(_error) => {}
    }
}

pub fn try_hydrate_graph(
    doc: &mut automerge::AutoCommit,
    parent: &automerge::ObjId,
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
) -> Result<(), crate::common::error::DocumentError> {
    ensure_durable_graph(graph)?;
    super::graph_core::validate_graph_for_storage(graph)?;

    let graph_obj = put_map(doc, parent, crate::project::graph_schema::EDITOR_GRAPH)?;
    hydrate_graph_into(doc, &graph_obj, graph)
}

/// Hydrate graph fields into an existing object (for reuse in mutations).
pub fn hydrate_graph_into(
    doc: &mut automerge::AutoCommit,
    graph_obj: &automerge::ObjId,
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
) -> Result<(), crate::common::error::DocumentError> {
    ensure_durable_graph(graph)?;
    use seaglass_types::pipeline::editor_graph::CompatibilityPolicy;
    let policy = match graph.compatibility_policy() {
        CompatibilityPolicy::Strict => crate::project::graph_schema::POLICY_STRICT,
        CompatibilityPolicy::Seaglass => crate::project::graph_schema::POLICY_SEAGLASS,
    };
    put_string(
        doc,
        graph_obj,
        crate::project::graph_schema::COMPATIBILITY_POLICY,
        Some(policy),
    )?;

    // Nodes: stored as a map keyed by node_id for O(1) lookup
    let nodes_obj = put_map(doc, graph_obj, crate::project::graph_schema::NODES)?;
    for node in graph.nodes() {
        let node_obj = put_map(doc, &nodes_obj, &node.node_id)?;
        hydrate_editor_node(doc, &node_obj, node)?;
    }

    // Edges: stored as a list
    let edges_list = put_list(doc, graph_obj, crate::project::graph_schema::EDGES)?;
    for (i, edge) in graph.edges().iter().enumerate() {
        let edge_obj = insert_map_in_list(doc, &edges_list, i)?;
        hydrate_edge(doc, &edge_obj, edge)?;
    }

    Ok(())
}

fn ensure_durable_graph(
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
) -> Result<(), crate::common::error::DocumentError> {
    if graph.has_runtime_compatibility() {
        return Err(crate::common::error::DocumentError::ValidationError(
            "runtime compatibility callback cannot be stored; use a durable compatibility policy"
                .to_string(),
        ));
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
fn hydrate_editor_node(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    node: &seaglass_types::pipeline::editor_graph::EditorNode,
) -> Result<(), crate::common::error::DocumentError> {
    put_string(
        doc,
        obj,
        crate::project::graph_schema::NODE_ID,
        Some(&node.node_id),
    )?;
    put_string(
        doc,
        obj,
        crate::project::graph_schema::LABEL,
        Some(&node.label),
    )?;
    put_f64(doc, obj, crate::project::graph_schema::X, node.x as f64)?;
    put_f64(doc, obj, crate::project::graph_schema::Y, node.y as f64)?;

    let inputs_list = put_list(doc, obj, crate::project::graph_schema::INPUT_PORTS)?;
    for (input_port_index, port) in node.input_ports.iter().enumerate() {
        let input_obj = insert_map_in_list(doc, &inputs_list, input_port_index)?;
        hydrate_port(doc, &input_obj, port)?;
    }

    let outputs_list = put_list(doc, obj, crate::project::graph_schema::OUTPUT_PORTS)?;
    for (output_port_index, port) in node.output_ports.iter().enumerate() {
        let output_obj = insert_map_in_list(doc, &outputs_list, output_port_index)?;
        hydrate_port(doc, &output_obj, port)?;
    }

    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
fn hydrate_port(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    port: &seaglass_types::pipeline::port::Port,
) -> Result<(), crate::common::error::DocumentError> {
    put_u64(doc, obj, crate::project::graph_schema::PORT_ID, port.id.0)?;
    put_string(
        doc,
        obj,
        crate::project::graph_schema::PORT_LABEL,
        Some(&port.label),
    )?;
    put_string(
        doc,
        obj,
        crate::project::graph_schema::TYPE_TAG,
        Some(&port.type_tag),
    )?;
    let dir_str = match port.direction {
        seaglass_types::pipeline::port::PortDirection::Input => {
            crate::project::graph_schema::DIR_INPUT
        }
        seaglass_types::pipeline::port::PortDirection::Output => {
            crate::project::graph_schema::DIR_OUTPUT
        }
    };
    put_string(
        doc,
        obj,
        crate::project::graph_schema::DIRECTION,
        Some(dir_str),
    )
}

fn hydrate_edge(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    edge: &seaglass_types::pipeline::editor_graph::Edge,
) -> Result<(), crate::common::error::DocumentError> {
    put_u64(
        doc,
        obj,
        crate::project::graph_schema::SOURCE,
        edge.source.0,
    )?;
    put_u64(
        doc,
        obj,
        crate::project::graph_schema::TARGET,
        edge.target.0,
    )
}

#[cfg(test)]
#[path = "storagewrite/tests.rs"]
mod tests;
