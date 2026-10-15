enum EdgeEndpoint {
    Source,
    Target,
}

impl EdgeEndpoint {
    const fn key(&self) -> &'static str {
        match self {
            Self::Source => crate::project::graph_schema::SOURCE,
            Self::Target => crate::project::graph_schema::TARGET,
        }
    }

    const fn label(&self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Target => "target",
        }
    }
}

fn require_stored_edge_port_id(
    doc: &automerge::AutoCommit,
    edge_obj: &automerge::ObjId,
    endpoint: EdgeEndpoint,
    edge_index: usize,
) -> Result<seaglass_types::pipeline::port::PortId, crate::common::error::DocumentError> {
    let role = endpoint.label();
    let endpoint_value = seaglass_types::pipeline::port::PortId(get_u64(doc, edge_obj, endpoint.key())?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "editor graph edge {role} port id missing at index {edge_index}"
        ))
    })?);

    if endpoint_value.is_null() {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "editor graph edge {role} port id must not be null at index {edge_index}"
        )));
    }

    Ok(endpoint_value)
}

fn resolve_stored_edge_port(
    stored_to_graph_port: &std::collections::HashMap<u64, seaglass_types::pipeline::port::PortId>,
    endpoint_value: seaglass_types::pipeline::port::PortId,
    endpoint: EdgeEndpoint,
    edge_index: usize,
) -> Result<seaglass_types::pipeline::port::PortId, crate::common::error::DocumentError> {
    let role = endpoint.label();
    stored_to_graph_port
        .get(&endpoint_value.0)
        .copied()
        .ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!(
                "editor graph edge {role} port {endpoint_value} not found at index {edge_index}"
            ))
        })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_graph_index_consistency(graph: &seaglass_types::pipeline::editor_graph::EditorGraph) -> Result<(), crate::common::error::DocumentError> {
    let node_ids = graph.node_ids();
    let node_id_count = collection_len_to_count(node_ids.len());
    if graph.node_count() != node_id_count {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "graph node count {} does not match node id list length {}",
            graph.node_count(),
            node_ids.len()
        )));
    }

    let edge_count = collection_len_to_count(graph.edges().len());
    if graph.edge_count() != edge_count {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "graph edge count {} does not match edge list length {}",
            graph.edge_count(),
            graph.edges().len()
        )));
    }

    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn materialize_editor_node(doc: &automerge::AutoCommit, obj: &automerge::ObjId) -> Result<seaglass_types::pipeline::editor_graph::EditorNode, crate::common::error::DocumentError> {
    let node_id = require_stored_node_string(doc, obj, GraphNodeField::NodeId)?;
    let label = require_stored_node_string(doc, obj, GraphNodeField::Label)?;
    let x = require_stored_node_coordinate(doc, obj, GraphNodeCoordinate::X)?;
    let y = require_stored_node_coordinate(doc, obj, GraphNodeCoordinate::Y)?;

    let inputs = match get_list(doc, obj, crate::project::graph_schema::INPUT_PORTS)? {
        Some(list) => materialize_ports(doc, &list, seaglass_types::pipeline::port::PortDirection::Input)?,
        None => Vec::new(),
    };

    let outputs = match get_list(doc, obj, crate::project::graph_schema::OUTPUT_PORTS)? {
        Some(list) => materialize_ports(doc, &list, seaglass_types::pipeline::port::PortDirection::Output)?,
        None => Vec::new(),
    };

    let node = seaglass_types::pipeline::editor_graph::EditorNode {
        node_id,
        label,
        x,
        y,
        input_ports: inputs,
        output_ports: outputs,
    };
    validate_materialized_editor_node(&node)?;

    Ok(node)
}

fn require_stored_node_string(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    field: GraphNodeField,
) -> Result<String, crate::common::error::DocumentError> {
    get_string(doc, obj, field.key())?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!("editor graph node {} missing", field.label()))
    })
}

fn require_stored_node_coordinate(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    coordinate: GraphNodeCoordinate,
) -> Result<f32, crate::common::error::DocumentError> {
    let value = get_f64(doc, obj, coordinate.key())?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "editor graph node coordinate '{}' missing",
            coordinate.label()
        ))
    })?;
    Ok(value as f32)
}

enum GraphNodeField {
    NodeId,
    Label,
}

impl GraphNodeField {
    const fn key(&self) -> &'static str {
        match self {
            Self::NodeId => crate::project::graph_schema::NODE_ID,
            Self::Label => crate::project::graph_schema::LABEL,
        }
    }

    const fn label(&self) -> &'static str {
        match self {
            Self::NodeId => "id",
            Self::Label => "label",
        }
    }
}

enum GraphNodeCoordinate {
    X,
    Y,
}

impl GraphNodeCoordinate {
    const fn key(&self) -> &'static str {
        match self {
            Self::X => crate::project::graph_schema::X,
            Self::Y => crate::project::graph_schema::Y,
        }
    }

    const fn label(&self) -> &'static str {
        match self {
            Self::X => crate::project::graph_schema::X,
            Self::Y => crate::project::graph_schema::Y,
        }
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_materialized_editor_node(node: &seaglass_types::pipeline::editor_graph::EditorNode) -> Result<(), crate::common::error::DocumentError> {
    if node.node_id.is_empty() {
        return Err(crate::common::error::DocumentError::MaterializeError(
            "editor graph node id must not be empty".to_string(),
        ));
    }

    if node.label.is_empty() {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "editor graph node '{}' label must not be empty",
            node.node_id
        )));
    }

    if !node.x.is_finite() || !node.y.is_finite() {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "editor graph node '{}' position must be finite",
            node.node_id
        )));
    }

    Ok(())
}
