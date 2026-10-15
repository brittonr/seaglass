#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_new_graph_node(
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
    node: &NewGraphNode<'_>,
) -> Result<(), crate::common::error::DocumentError> {
    validate_graph_node_id(node.node_id)?;
    validate_graph_node_label(&GraphNodeLabelValidation {
        node_id: node.node_id,
        label: node.label,
    })?;

    if graph.node(node.node_id).is_some() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "graph node '{}' already exists",
            node.node_id
        )));
    }

    validate_graph_position(&GraphPosition {
        node_id: node.node_id,
        x: node.x,
        y: node.y,
    })?;
    validate_graph_port_specs(&GraphPortSpecListValidation {
        node_id: node.node_id,
        port_role: "input",
        specs: node.input_ports,
    })?;
    validate_graph_port_specs(&GraphPortSpecListValidation {
        node_id: node.node_id,
        port_role: "output",
        specs: node.output_ports,
    })?;

    Ok(())
}

fn require_stored_port_id(lookup: StoredPortLookup<'_>) -> Result<u64, crate::common::error::DocumentError> {
    lookup.mapping.get(&lookup.port.0).copied().ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "stored graph {} port mapping missing for port {}",
            lookup.endpoint, lookup.port
        ))
    })
}

fn port_list_length(
    doc: &automerge::AutoCommit,
    node_obj: &automerge::ObjId,
    port_list_key: &str,
) -> Result<usize, crate::common::error::DocumentError> {
    let Some(list) = get_list(doc, node_obj, port_list_key)? else {
        return Ok(0);
    };
    Ok(list_length(doc, &list))
}

fn port_list_capacity(
    doc: &automerge::AutoCommit,
    node_obj: &automerge::ObjId,
) -> Result<usize, crate::common::error::DocumentError> {
    let input_total = port_list_length(doc, node_obj, crate::project::graph_schema::INPUT_PORTS)?;
    let output_total = port_list_length(doc, node_obj, crate::project::graph_schema::OUTPUT_PORTS)?;
    Ok(input_total.saturating_add(output_total))
}

fn with_each_port_list(
    doc: &automerge::AutoCommit,
    node_obj: &automerge::ObjId,
    mut visit: impl FnMut(&automerge::ObjId) -> Result<(), crate::common::error::DocumentError>,
) -> Result<(), crate::common::error::DocumentError> {
    for port_list_key in [crate::project::graph_schema::INPUT_PORTS, crate::project::graph_schema::OUTPUT_PORTS] {
        let Some(list) = get_list(doc, node_obj, port_list_key)? else {
            continue;
        };
        visit(&list)?;
    }
    Ok(())
}

fn with_each_stored_port_id(
    doc: &automerge::AutoCommit,
    list: &automerge::ObjId,
    mut visit: impl FnMut(u64, usize) -> Result<(), crate::common::error::DocumentError>,
) -> Result<(), crate::common::error::DocumentError> {
    let len = list_length(doc, list);
    for i in 0..len {
        let entry = get_list_map(doc, list, i)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("stored graph port at index {i} must be a map"))
        })?;
        let stored_key = get_u64(doc, &entry, crate::project::graph_schema::PORT_ID)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!(
                "stored graph port at index {i} port_id must be a u64"
            ))
        })?;
        visit(stored_key, i)?;
    }
    Ok(())
}

/// Find the maximum port ID across all nodes in the graph's nodes map.
fn find_max_port_id(doc: &automerge::AutoCommit, nodes_obj: &automerge::ObjId) -> Result<u64, crate::common::error::DocumentError> {
    let mut max_id: u64 = 0;

    for node_key in doc.keys(nodes_obj) {
        let node_obj = get_map(doc, nodes_obj, &node_key)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("stored graph node '{node_key}' must be a map"))
        })?;
        with_each_port_list(doc, &node_obj, |list| {
            with_each_stored_port_id(doc, list, |port_id, _| {
                max_id = max_id.max(port_id);
                Ok(())
            })
        })?;
    }

    Ok(max_id)
}

/// Collect all port IDs belonging to a node.
fn collect_node_port_ids(
    doc: &automerge::AutoCommit,
    nodes_obj: &automerge::ObjId,
    node_id: &str,
) -> Result<Vec<u64>, crate::common::error::DocumentError> {
    let Some(node_obj) = get_map(doc, nodes_obj, node_id)? else {
        return Ok(Vec::new());
    };

    let mut node_stored_keys = Vec::with_capacity(port_list_capacity(doc, &node_obj)?);
    with_each_port_list(doc, &node_obj, |list| {
        with_each_stored_port_id(doc, list, |port_id, _| {
            node_stored_keys.push(port_id);
            Ok(())
        })
    })?;

    Ok(node_stored_keys)
}

fn total_graph_port_count(graph: &seaglass_types::pipeline::editor_graph::EditorGraph) -> usize {
    graph
        .node_ids()
        .into_iter()
        .filter_map(|node_id| graph.node(&node_id))
        .map(|node| {
            node.input_ports
                .len()
                .saturating_add(node.output_ports.len())
        })
        .sum()
}

fn map_graph_ports_to_stored_ids(
    mapping: &mut std::collections::HashMap<u64, u64>,
    graph_ports: &[seaglass_types::pipeline::port::Port],
    doc: &automerge::AutoCommit,
    list: &automerge::ObjId,
) -> Result<(), crate::common::error::DocumentError> {
    with_each_stored_port_id(doc, list, |stored_id, index| {
        let materialized = graph_ports.get(index).ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!(
                "stored graph port at index {index} has no materialized graph port"
            ))
        })?;
        mapping.insert(materialized.id.0, stored_id);
        Ok(())
    })
}
