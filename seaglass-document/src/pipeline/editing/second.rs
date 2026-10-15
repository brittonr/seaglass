#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_node_for_add(
    doc: &automerge::AutoCommit,
    nodes_list: Option<&automerge::ObjId>,
    node: &seaglass_types::pipeline::node::Node,
    current_node_count: usize,
) -> Result<(), crate::common::error::DocumentError> {
    let existing_node_ids = match nodes_list {
        Some(nodes_list) => collect_node_ids(doc, nodes_list)?,
        None => Vec::new(),
    };
    let position = node.position.as_ref().map(|position| super::codec_core::NodePositionFacts {
        x: position.x,
        y: position.y,
    });
    super::codec_core::plan_add_node(super::codec_core::NodeAddFacts {
        id: &node.id,
        name: &node.name,
        position,
        existing_node_ids: &existing_node_ids,
        current_node_count,
        max_node_count: MAX_NODES,
    })
    .map(|_| ())
    .map_err(codec_error_to_document)
}

fn collect_node_ids(
    doc: &automerge::AutoCommit,
    nodes_list: &automerge::ObjId,
) -> Result<Vec<String>, crate::common::error::DocumentError> {
    let len = doc.length(nodes_list);
    let mut node_ids = Vec::with_capacity(len);
    for i in 0..len {
        let obj = get_list_map(doc, nodes_list, i)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("pipeline node at index {i} must be a map"))
        })?;
        let id = get_string(doc, &obj, super::schema::ID)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("pipeline node id missing at index {i}"))
        })?;
        node_ids.push(id);
    }

    Ok(node_ids)
}

fn validate_node_name_update(
    facts: super::codec_core::NodeNameUpdateFacts<'_>,
) -> Result<(), crate::common::error::DocumentError> {
    super::codec_core::plan_node_name_update(facts)
        .map(|_| ())
        .map_err(codec_error_to_document)
}

fn validate_position_update(
    facts: super::codec_core::NodePositionUpdateFacts<'_>,
) -> Result<(), crate::common::error::DocumentError> {
    super::codec_core::plan_node_position_update(facts)
    .map(|_| ())
    .map_err(codec_error_to_document)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn validate_input_source_update(node_id: &str, source: &seaglass_types::pipeline::input_source::InputSource) -> Result<(), crate::common::error::DocumentError> {
    let source_node_id = match source {
        seaglass_types::pipeline::input_source::InputSource::Node(source_id) | seaglass_types::pipeline::input_source::InputSource::NodeUnmatched(source_id) => {
            Some(source_id.as_str())
        }
        _ => None,
    };
    super::codec_core::plan_input_source_update(super::codec_core::InputSourceUpdateFacts {
        node_id,
        source_node_id,
    })
    .map(|_| ())
    .map_err(codec_error_to_document)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "stable pipeline codec error domain requires explicit capacity and validation error ownership"))]
fn codec_error_to_document(error: super::codec_core::PipelineCodecError) -> crate::common::error::DocumentError {
    match error {
        super::codec_core::PipelineCodecError::NodeCapacityExceeded => {
            crate::common::error::DocumentError::CapacityExceeded(error.to_string())
        }
        super::codec_core::PipelineCodecError::EmptyNodeId
        | super::codec_core::PipelineCodecError::EmptyNodeName { .. }
        | super::codec_core::PipelineCodecError::NonFinitePosition { .. }
        | super::codec_core::PipelineCodecError::DuplicateNodeId { .. }
        | super::codec_core::PipelineCodecError::EmptyInputSourceNodeId { .. } => {
            crate::common::error::DocumentError::ValidationError(error.to_string())
        }
    }
}

fn validate_transformation_for_mutation(
    node_id: &str,
    transform: &seaglass_types::pipeline::transformation::Transformation,
) -> Result<(), crate::common::error::DocumentError> {
    super::hydrate::validate_transformation_for_hydration(Some(node_id), transform)
}

/// Find a node's ObjId by scanning the pipeline list for a matching "id" field.
fn find_node_obj(doc: &automerge::AutoCommit, node_id: &str) -> Result<automerge::ObjId, crate::common::error::DocumentError> {
    let nodes_list = get_list(doc, &automerge::ROOT, super::schema::PIPELINE)?
        .ok_or_else(|| crate::common::error::DocumentError::NotFound("pipeline list missing".into()))?;

    let len = doc.length(&nodes_list);
    for i in 0..len {
        let obj = get_list_map(doc, &nodes_list, i)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("pipeline node at index {i} must be a map"))
        })?;
        let id = get_string(doc, &obj, super::schema::ID)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("pipeline node id missing at index {i}"))
        })?;
        if id == node_id {
            return Ok(obj);
        }
    }

    Err(crate::common::error::DocumentError::NotFound(format!(
        "node '{node_id}' not found"
    )))
}

/// Find a node's index by scanning the pipeline list.
fn find_node_index(
    doc: &automerge::AutoCommit,
    nodes_list: &automerge::ObjId,
    node_id: &str,
) -> Result<usize, crate::common::error::DocumentError> {
    let len = doc.length(nodes_list);
    for i in 0..len {
        let obj = get_list_map(doc, nodes_list, i)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("pipeline node at index {i} must be a map"))
        })?;
        let id = get_string(doc, &obj, super::schema::ID)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("pipeline node id missing at index {i}"))
        })?;
        if id == node_id {
            return Ok(i);
        }
    }
    Err(crate::common::error::DocumentError::NotFound(format!(
        "node '{node_id}' not found"
    )))
}
