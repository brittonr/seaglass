/// Build a mapping from graph-assigned port IDs to stored Automerge port IDs.
///
/// Materialization assigns fresh port IDs. This helper matches them to stored
/// IDs by node and port position before edge persistence.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn build_graph_to_stored_port_map(
    doc: &automerge::AutoCommit,
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
) -> Result<std::collections::HashMap<u64, u64>, crate::common::error::DocumentError> {
    if graph.node_count() > MAX_NODES {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "graph node count {} exceeds maximum {MAX_NODES}",
            graph.node_count()
        )));
    }
    if graph.edge_count() > MAX_EDGES {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "graph edge count {} exceeds maximum {MAX_EDGES}",
            graph.edge_count()
        )));
    }

    let mut mapping = std::collections::HashMap::with_capacity(total_graph_port_count(graph));

    let graph_obj = match get_map(doc, &automerge::ROOT, crate::project::graph_schema::EDITOR_GRAPH)? {
        Some(obj) => obj,
        None => return Ok(mapping),
    };
    let nodes_obj = match get_map(doc, &graph_obj, crate::project::graph_schema::NODES)? {
        Some(obj) => obj,
        None => return Ok(mapping),
    };

    // For each node, match stored ports to graph ports by position
    for node_id in doc.keys(&nodes_obj) {
        let node_obj = get_map(doc, &nodes_obj, &node_id)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("stored graph node '{node_id}' must be a map"))
        })?;
        let graph_node = graph.node(&node_id).ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!(
                "stored graph node '{node_id}' has no materialized graph node"
            ))
        })?;

        if let Some(inputs_list) = get_list(doc, &node_obj, crate::project::graph_schema::INPUT_PORTS)? {
            map_graph_ports_to_stored_ids(
                &mut mapping,
                &graph_node.input_ports,
                doc,
                &inputs_list,
            )?;
        }
        if let Some(outputs_list) = get_list(doc, &node_obj, crate::project::graph_schema::OUTPUT_PORTS)? {
            map_graph_ports_to_stored_ids(
                &mut mapping,
                &graph_node.output_ports,
                doc,
                &outputs_list,
            )?;
        }
    }

    Ok(mapping)
}

fn require_edge_endpoint(
    doc: &automerge::AutoCommit,
    edge_obj: &automerge::ObjId,
    index: usize,
    endpoint: &str,
) -> Result<u64, crate::common::error::DocumentError> {
    get_u64(doc, edge_obj, endpoint)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "graph edge at index {index} {endpoint} endpoint must be a u64"
        ))
    })
}

/// Collect all edge indexes that reference any port in `port_ids`.
fn collect_edges_touching_ports(
    doc: &automerge::AutoCommit,
    edges_list: &automerge::ObjId,
    port_ids: &[u64],
) -> Result<Vec<usize>, crate::common::error::DocumentError> {
    let len = doc.length(edges_list);
    let mut indexes = Vec::with_capacity(len);
    for i in 0..len {
        let Some(edge_obj) = get_list_map(doc, edges_list, i)? else {
            return Err(crate::common::error::DocumentError::MaterializeError(format!(
                "graph edge at index {i} must be a map"
            )));
        };
        let src = require_edge_endpoint(doc, &edge_obj, i, crate::project::graph_schema::SOURCE)?;
        let tgt = require_edge_endpoint(doc, &edge_obj, i, crate::project::graph_schema::TARGET)?;
        if port_ids.contains(&src) || port_ids.contains(&tgt) {
            indexes.push(i);
        }
    }
    Ok(indexes)
}

fn remove_edges_at_indexes(
    doc: &mut automerge::AutoCommit,
    edges_list: &automerge::ObjId,
    indexes: &[usize],
) -> Result<(), crate::common::error::DocumentError> {
    for index in indexes.iter().rev() {
        doc.delete(edges_list, *index)
            .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("delete connected edge: {e}")))?;
    }
    Ok(())
}
