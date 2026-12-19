/// Get or create the `editor_graph` map under ROOT.
fn ensure_graph_obj(doc: &mut automerge::AutoCommit) -> Result<automerge::ObjId, crate::common::error::DocumentError> {
    match get_map(doc, &automerge::ROOT, crate::project::graph_schema::EDITOR_GRAPH)? {
        Some(obj) => Ok(obj),
        None => put_map(doc, &automerge::ROOT, crate::project::graph_schema::EDITOR_GRAPH),
    }
}

/// Get or create a nested map at `key` under `parent`.
fn ensure_map(
    doc: &mut automerge::AutoCommit,
    parent: &automerge::ObjId,
    key: &str,
) -> Result<automerge::ObjId, crate::common::error::DocumentError> {
    match get_map(doc, parent, key)? {
        Some(obj) => Ok(obj),
        None => put_map(doc, parent, key),
    }
}

/// Get or create a nested list at `key` under `parent`.
fn ensure_list(
    doc: &mut automerge::AutoCommit,
    parent: &automerge::ObjId,
    key: &str,
) -> Result<automerge::ObjId, crate::common::error::DocumentError> {
    match get_list(doc, parent, key)? {
        Some(obj) => Ok(obj),
        None => put_list(doc, parent, key),
    }
}

fn require_pipeline_node_map(
    doc: &automerge::AutoCommit,
    pipeline_list: &automerge::ObjId,
    index: usize,
) -> Result<automerge::ObjId, crate::common::error::DocumentError> {
    get_list_map(doc, pipeline_list, index)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "stored pipeline node at index {index} must be a map"
        ))
    })
}

fn require_pipeline_node_id(
    doc: &automerge::AutoCommit,
    item_obj: &automerge::ObjId,
    index: usize,
) -> Result<String, crate::common::error::DocumentError> {
    get_string(doc, item_obj, crate::pipeline::schema::ID)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!("stored pipeline node id missing at index {index}"))
    })
}

fn require_pipeline_node_input_source(
    doc: &automerge::AutoCommit,
    item_obj: &automerge::ObjId,
    index: usize,
) -> Result<String, crate::common::error::DocumentError> {
    get_string(doc, item_obj, crate::pipeline::schema::INPUT_SOURCE)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "stored pipeline node input_source missing at index {index}"
        ))
    })
}

#[derive(Clone, Copy)]
struct PipelineNodeLookup<'a> {
    doc: &'a automerge::AutoCommit,
    pipeline_list: &'a automerge::ObjId,
    node_id: &'a str,
    role: &'a str,
}

fn find_required_pipeline_node_index(
    lookup: PipelineNodeLookup<'_>,
) -> Result<usize, crate::common::error::DocumentError> {
    let pipeline_len = lookup.doc.length(lookup.pipeline_list);
    let mut matching_index = None;
    for i in 0..pipeline_len {
        let item_id = require_pipeline_node_map(lookup.doc, lookup.pipeline_list, i)?;
        let id = require_pipeline_node_id(lookup.doc, &item_id, i)?;
        if id == lookup.node_id {
            matching_index = Some(i);
        }
    }
    matching_index.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!(
            "stored pipeline node missing for {} '{}'",
            lookup.role, lookup.node_id
        ))
    })
}

fn find_required_pipeline_node(lookup: PipelineNodeLookup<'_>) -> Result<automerge::ObjId, crate::common::error::DocumentError> {
    let index = find_required_pipeline_node_index(PipelineNodeLookup {
        doc: lookup.doc,
        pipeline_list: lookup.pipeline_list,
        node_id: lookup.node_id,
        role: lookup.role,
    })?;
    require_pipeline_node_map(lookup.doc, lookup.pipeline_list, index)
}

fn collect_pipeline_nodes_with_input_source(
    doc: &automerge::AutoCommit,
    pipeline_list: &automerge::ObjId,
    source_node_id: &str,
    excluded_index: usize,
) -> Result<(Vec<automerge::ObjId>, Vec<automerge::ObjId>), crate::common::error::DocumentError> {
    let pipeline_len = doc.length(pipeline_list);
    let mut matching_nodes = Vec::with_capacity(pipeline_len.saturating_sub(1));
    let mut joining_nodes = Vec::new();
    for i in 0..pipeline_len {
        let item_id = require_pipeline_node_map(doc, pipeline_list, i)?;
        if i == excluded_index {
            continue;
        }
        let source = crate::pipeline::source_codec::read_input_source(doc, &item_id)?;
        if source.get_node_id() == Some(source_node_id) {
            matching_nodes.push(item_id.clone());
        }
        let join_source = crate::pipeline::source_codec::read_join_source(doc, &item_id)?;
        if join_source.as_ref().and_then(seaglass_types::pipeline::InputSource::get_node_id) == Some(source_node_id) {
            joining_nodes.push(item_id);
        }
    }
    Ok((matching_nodes, joining_nodes))
}

fn validate_graph_node_id(node_id: &str) -> Result<(), crate::common::error::DocumentError> {
    if node_id.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(
            "graph node id must not be empty".to_string(),
        ));
    }

    Ok(())
}

fn validate_graph_node_label(label: &GraphNodeLabelValidation<'_>) -> Result<(), crate::common::error::DocumentError> {
    if label.label.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "graph node '{}' label must not be empty",
            label.node_id
        )));
    }

    Ok(())
}

fn validate_graph_position(position: &GraphPosition<'_>) -> Result<(), crate::common::error::DocumentError> {
    if !position.x.is_finite() || !position.y.is_finite() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "graph node '{}' position must be finite",
            position.node_id
        )));
    }

    Ok(())
}

fn validate_graph_port_id(port_id: seaglass_types::pipeline::port::PortId, role: &str) -> Result<(), crate::common::error::DocumentError> {
    if port_id.is_null() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "graph edge {role} port id must not be null"
        )));
    }

    Ok(())
}

fn validate_graph_port_spec(port: &GraphPortSpecValidation<'_>) -> Result<(), crate::common::error::DocumentError> {
    if port.spec.label.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "graph node '{}' {} port label must not be empty",
            port.node_id, port.port_role
        )));
    }
    if port.spec.type_tag.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "graph node '{}' {} port type tag must not be empty",
            port.node_id, port.port_role
        )));
    }

    Ok(())
}

fn validate_graph_port_specs(list: &GraphPortSpecListValidation<'_>) -> Result<(), crate::common::error::DocumentError> {
    for spec in list.specs {
        validate_graph_port_spec(&GraphPortSpecValidation {
            node_id: list.node_id,
            port_role: list.port_role,
            spec,
        })?;
    }

    Ok(())
}
