fn describe_pipeline_change(change: &crate::common::diff::PipelineChange) -> String {
    match change {
        crate::common::diff::PipelineChange::NodeAdded(node) => format!("NodeAdded({})", node.id),
        crate::common::diff::PipelineChange::NodeRemoved(node_id) => format!("NodeRemoved({node_id})"),
        crate::common::diff::PipelineChange::NodeNameChanged { node_id, .. } => {
            format!("NodeNameChanged({node_id})")
        }
        crate::common::diff::PipelineChange::NodePositionChanged { node_id, .. } => {
            format!("NodePositionChanged({node_id})")
        }
        crate::common::diff::PipelineChange::NodeInputSourceChanged { node_id, .. } => {
            format!("NodeInputSourceChanged({node_id})")
        }
        crate::common::diff::PipelineChange::TransformationsReplaced { node_id, .. } => {
            format!("TransformationsReplaced({node_id})")
        }
        crate::common::diff::PipelineChange::ValidationsReplaced { node_id, .. } => {
            format!("ValidationsReplaced({node_id})")
        }
        crate::common::diff::PipelineChange::MetadataChanged(_) => "MetadataChanged".to_string(),
        crate::common::diff::PipelineChange::IoConfigChanged(_) => "IoConfigChanged".to_string(),
        crate::common::diff::PipelineChange::ExecutionConfigChanged(_) => "ExecutionConfigChanged".to_string(),
        crate::common::diff::PipelineChange::ValidationConfigChanged(_) => "ValidationConfigChanged".to_string(),
    }
}

/// Find a pipeline node's ObjId by scanning the pipeline list.
fn find_pipeline_node(doc: &automerge::AutoCommit, node_id: &str) -> Result<automerge::ObjId, crate::common::error::DocumentError> {
    let pipeline_list = get_list(doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE)?
        .ok_or_else(|| crate::common::error::DocumentError::NotFound("pipeline list".into()))?;
    let len = doc.length(&pipeline_list);
    let mut target = None;
    for i in 0..len {
        let Some(obj) = get_list_map(doc, &pipeline_list, i)? else {
            return Err(malformed_pipeline_node_error(i, "must be a map"));
        };
        let id = required_pipeline_node_id(doc, &obj, i)?;
        if id == node_id {
            target = Some(obj);
        }
    }
    target.ok_or_else(|| crate::common::error::DocumentError::NotFound(format!("node '{node_id}'")))
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_node_added(doc: &automerge::AutoCommit, node: &seaglass_types::pipeline::node::Node) -> Result<(), crate::common::error::DocumentError> {
    if node.id.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(
            "pipeline node id must not be empty".to_string(),
        ));
    }

    if node.name.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "pipeline node '{}' name must not be empty",
            node.id
        )));
    }

    if pipeline_node_exists(doc, &node.id)? {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "pipeline node '{}' already exists",
            node.id
        )));
    }

    if let Some(position) = node.position {
        if !position.x.is_finite() || !position.y.is_finite() {
            return Err(crate::common::error::DocumentError::ValidationError(format!(
                "pipeline node '{}' position must be finite",
                node.id
            )));
        }
    }

    Ok(())
}

struct NodeNameChange<'a> {
    node_id: &'a str,
    name: &'a str,
}

struct TransformationReplacement<'a> {
    node_id: &'a str,
    transformations: &'a [seaglass_types::pipeline::transformation::Transformation],
}

struct ValidationReplacement<'a> {
    node_id: &'a str,
    validations: &'a [seaglass_types::pipeline::validation_item::Validation],
}

fn validate_node_name_change(change: NodeNameChange<'_>) -> Result<(), crate::common::error::DocumentError> {
    if change.name.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "pipeline node '{}' name must not be empty",
            change.node_id
        )));
    }

    Ok(())
}

fn validate_node_position_change(
    node_id: &str,
    position: Option<seaglass_types::pipeline::position::Position>,
) -> Result<(), crate::common::error::DocumentError> {
    let Some(position) = position else {
        return Ok(());
    };

    if !position.x.is_finite() || !position.y.is_finite() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "pipeline node '{node_id}' position must be finite"
        )));
    }

    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn validate_node_input_source_change(
    node_id: &str,
    source: &seaglass_types::pipeline::input_source::InputSource,
) -> Result<(), crate::common::error::DocumentError> {
    match source {
        seaglass_types::pipeline::input_source::InputSource::Node(source_id) | seaglass_types::pipeline::input_source::InputSource::NodeUnmatched(source_id)
            if source_id.is_empty() =>
        {
            Err(crate::common::error::DocumentError::ValidationError(format!(
                "pipeline node '{node_id}' input source node id must not be empty"
            )))
        }
        _ => Ok(()),
    }
}

fn validate_transformations_replaced(
    replacement: TransformationReplacement<'_>,
) -> Result<(), crate::common::error::DocumentError> {
    for transformation in replacement.transformations {
        crate::pipeline::hydrate::validate_transformation_for_hydration(Some(replacement.node_id), transformation)?;
    }

    Ok(())
}

fn validate_validations_replaced(
    replacement: ValidationReplacement<'_>,
) -> Result<(), crate::common::error::DocumentError> {
    for validation in replacement.validations {
        crate::pipeline::hydrate::validate_validation_for_hydration(replacement.node_id, validation)?;
    }

    Ok(())
}

fn pipeline_node_exists(doc: &automerge::AutoCommit, node_id: &str) -> Result<bool, crate::common::error::DocumentError> {
    let Some(pipeline_list) = get_list(doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE)? else {
        return Ok(false);
    };

    let len = doc.length(&pipeline_list);
    for i in 0..len {
        let Some(obj) = get_list_map(doc, &pipeline_list, i)? else {
            return Err(malformed_pipeline_node_error(i, "must be a map"));
        };
        let id = required_pipeline_node_id(doc, &obj, i)?;
        if id == node_id {
            return Ok(true);
        }
    }

    Ok(false)
}

fn required_pipeline_node_id(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    index: usize,
) -> Result<String, crate::common::error::DocumentError> {
    let Some(id) = get_string(doc, obj, crate::pipeline::schema::ID)? else {
        return Err(malformed_pipeline_node_error(index, "id must be a string"));
    };
    if id.is_empty() {
        return Err(malformed_pipeline_node_error(index, "id must not be empty"));
    }
    Ok(id)
}

fn malformed_pipeline_node_error(index: usize, detail: &str) -> crate::common::error::DocumentError {
    crate::common::error::DocumentError::MaterializeError(format!("pipeline node at index {index} {detail}"))
}
