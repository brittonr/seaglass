/// Materialize an EditorGraph from a stored document graph.
pub fn materialize_graph(doc: &automerge::AutoCommit, parent: &automerge::ObjId) -> Result<seaglass_types::pipeline::editor_graph::EditorGraph, crate::common::error::DocumentError> {
    let graph_obj = match get_map(doc, parent, crate::project::graph_schema::EDITOR_GRAPH)? {
        Some(obj) => obj,
        None => return Ok(seaglass_types::pipeline::editor_graph::EditorGraph::new()),
    };

    materialize_graph_from(doc, &graph_obj)
}

/// Materialize from an existing graph object.
pub fn materialize_graph_from(
    doc: &automerge::AutoCommit,
    graph_obj: &automerge::ObjId,
) -> Result<seaglass_types::pipeline::editor_graph::EditorGraph, crate::common::error::DocumentError> {
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    use seaglass_types::pipeline::editor_graph::CompatibilityPolicy;
    let policy = match get_string(doc, graph_obj, crate::project::graph_schema::COMPATIBILITY_POLICY)?.as_deref() {
        None | Some(crate::project::graph_schema::POLICY_STRICT) => CompatibilityPolicy::Strict,
        Some(crate::project::graph_schema::POLICY_SEAGLASS) => CompatibilityPolicy::Seaglass,
        Some(_) => return Err(crate::common::error::DocumentError::MaterializeError(
            "unknown editor graph compatibility policy".to_string(),
        )),
    };
    graph.set_compatibility_policy(policy).map_err(|error|
        crate::common::error::DocumentError::MaterializeError(format!("invalid editor graph compatibility policy: {error}"))
    )?;


    let nodes_obj = match get_map(doc, graph_obj, crate::project::graph_schema::NODES)? {
        Some(obj) => obj,
        None => return Ok(graph),
    };

    let stored_nodes = load_stored_nodes(doc, &nodes_obj)?;
    replay_stored_nodes(&mut graph, &stored_nodes)?;

    let stored_to_graph_lookup = build_stored_to_graph_port_map(&graph, &stored_nodes)?;
    replay_edges(doc, graph_obj, &stored_to_graph_lookup, &mut graph)?;

    Ok(graph)
}

fn load_stored_nodes(
    doc: &automerge::AutoCommit,
    nodes_obj: &automerge::ObjId,
) -> Result<Vec<seaglass_types::pipeline::editor_graph::EditorNode>, crate::common::error::DocumentError> {
    let node_ids: Vec<String> = doc.keys(nodes_obj).collect();
    let mut stored_nodes = Vec::with_capacity(node_ids.len());

    for node_id in node_ids {
        let node_obj = require_node_map(doc, nodes_obj, &node_id)?;
        stored_nodes.push(materialize_editor_node(doc, &node_obj)?);
    }

    Ok(stored_nodes)
}

fn require_node_map(
    doc: &automerge::AutoCommit,
    nodes_obj: &automerge::ObjId,
    node_id: &str,
) -> Result<automerge::ObjId, crate::common::error::DocumentError> {
    get_map(doc, nodes_obj, node_id)?
        .ok_or_else(|| crate::common::error::DocumentError::MaterializeError(format!("node '{node_id}' is not a map")))
}

fn replay_stored_nodes(
    graph: &mut seaglass_types::pipeline::editor_graph::EditorGraph,
    stored_nodes: &[seaglass_types::pipeline::editor_graph::EditorNode],
) -> Result<(), crate::common::error::DocumentError> {
    for stored_node in stored_nodes {
        let input_specs = port_specs(&stored_node.input_ports);
        let output_specs = port_specs(&stored_node.output_ports);

        graph
            .add_node(
                &stored_node.node_id,
                &stored_node.label,
                &input_specs,
                &output_specs,
            )
            .map_err(|e| crate::common::error::DocumentError::MaterializeError(format!("add_node failed: {e}")))?;

        apply_stored_position(graph, stored_node);
    }

    Ok(())
}

fn port_specs(ports: &[seaglass_types::pipeline::port::Port]) -> Vec<seaglass_types::pipeline::port::PortSpec> {
    ports
        .iter()
        .map(|port| seaglass_types::pipeline::port::PortSpec::new(&port.label, &port.type_tag))
        .collect()
}

fn apply_stored_position(graph: &mut seaglass_types::pipeline::editor_graph::EditorGraph, stored_node: &seaglass_types::pipeline::editor_graph::EditorNode) {
    if let Some(graph_node) = graph.node_mut(&stored_node.node_id) {
        graph_node.x = stored_node.x;
        graph_node.y = stored_node.y;
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn build_stored_to_graph_port_map(
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
    stored_nodes: &[seaglass_types::pipeline::editor_graph::EditorNode],
) -> Result<std::collections::HashMap<u64, seaglass_types::pipeline::port::PortId>, crate::common::error::DocumentError> {
    validate_replayed_graph_contains_stored_nodes(graph, stored_nodes)?;

    let mut stored_to_graph_lookup = std::collections::HashMap::with_capacity(total_stored_port_count(stored_nodes));

    for stored_node in stored_nodes {
        let graph_node = graph.node(&stored_node.node_id).ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!(
                "graph node '{}' missing after replay",
                stored_node.node_id
            ))
        })?;

        map_ports(
            &mut stored_to_graph_lookup,
            &stored_node.input_ports,
            &graph_node.input_ports,
        );
        map_ports(
            &mut stored_to_graph_lookup,
            &stored_node.output_ports,
            &graph_node.output_ports,
        );
    }

    Ok(stored_to_graph_lookup)
}

fn total_stored_port_count(stored_nodes: &[seaglass_types::pipeline::editor_graph::EditorNode]) -> usize {
    stored_nodes
        .iter()
        .map(|node| {
            node.input_ports
                .len()
                .saturating_add(node.output_ports.len())
        })
        .sum()
}

fn map_ports(mapping: &mut std::collections::HashMap<u64, seaglass_types::pipeline::port::PortId>, stored_ports: &[seaglass_types::pipeline::port::Port], graph_ports: &[seaglass_types::pipeline::port::Port]) {
    for (stored_port, graph_port) in stored_ports.iter().zip(graph_ports.iter()) {
        mapping.insert(stored_port.id.0, graph_port.id);
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn collection_len_to_count(len: usize) -> u64 {
    match u64::try_from(len) {
        Ok(count) => count,
        Err(_) => u64::MAX,
    }
}

fn validate_replayed_graph_contains_stored_nodes(
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
    stored_nodes: &[seaglass_types::pipeline::editor_graph::EditorNode],
) -> Result<(), crate::common::error::DocumentError> {
    let stored_node_count = collection_len_to_count(stored_nodes.len());
    if stored_node_count > graph.node_count() {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "replayed graph has {} nodes for {} stored nodes",
            graph.node_count(),
            stored_nodes.len()
        )));
    }

    for stored_node in stored_nodes {
        if graph.node(&stored_node.node_id).is_none() {
            return Err(crate::common::error::DocumentError::MaterializeError(format!(
                "graph node '{}' missing after replay",
                stored_node.node_id
            )));
        }
    }

    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn replay_edges(
    doc: &automerge::AutoCommit,
    graph_obj: &automerge::ObjId,
    stored_to_graph_port: &std::collections::HashMap<u64, seaglass_types::pipeline::port::PortId>,
    graph: &mut seaglass_types::pipeline::editor_graph::EditorGraph,
) -> Result<(), crate::common::error::DocumentError> {
    validate_graph_index_consistency(graph)?;

    let edges_list = match get_list(doc, graph_obj, crate::project::graph_schema::EDGES)? {
        Some(list) => list,
        None => return Ok(()),
    };

    let edge_count = list_length(doc, &edges_list);
    let mut seen_edges = std::collections::HashSet::with_capacity(edge_count);
    for edge_index in 0..edge_count {
        let edge_obj = get_list_map(doc, &edges_list, edge_index)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("edge at index {edge_index} is not a map"))
        })?;

        let stored_source =
            require_stored_edge_port_id(doc, &edge_obj, EdgeEndpoint::Source, edge_index)?;
        let stored_target =
            require_stored_edge_port_id(doc, &edge_obj, EdgeEndpoint::Target, edge_index)?;
        let source = resolve_stored_edge_port(
            stored_to_graph_port,
            stored_source,
            EdgeEndpoint::Source,
            edge_index,
        )?;
        let target = resolve_stored_edge_port(
            stored_to_graph_port,
            stored_target,
            EdgeEndpoint::Target,
            edge_index,
        )?;

        if !seen_edges.insert((source.0, target.0)) {
            return Err(crate::common::error::DocumentError::MaterializeError(format!(
                "duplicate editor graph edge at index {edge_index}: {source} -> {target}"
            )));
        }

        graph.add_edge(source, target).map_err(|error| {
            crate::common::error::DocumentError::MaterializeError(format!(
                "invalid editor graph edge at index {edge_index}: {source} -> {target}: {error}"
            ))
        })?;
    }

    Ok(())
}
