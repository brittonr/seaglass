struct InputSourceHydrationRequest<'a> {
    node_id: &'a str,
    input_source: &'a seaglass_types::pipeline::input_source::InputSource,
    field: &'a str,
}

struct TransformationHydrationErrorRequest<'a> {
    node_id: Option<&'a str>,
    detail: &'a str,
}

struct ValidationStringHydrationRequest<'a> {
    node_id: &'a str,
    validation: &'a seaglass_types::pipeline::validation_item::Validation,
    value: Option<&'a str>,
    field: &'a str,
}

struct ValidationHydrationErrorRequest<'a> {
    node_id: &'a str,
    validation: &'a seaglass_types::pipeline::validation_item::Validation,
    detail: &'a str,
}

/// Hydrate an entire Pipeline into a fresh AutoCommit document.
pub fn hydrate(pipeline: &seaglass_types::pipeline::pipeline::Pipeline) -> Result<automerge::AutoCommit, crate::common::error::DocumentError> {
    try_hydrate(pipeline)
}

pub fn try_hydrate(pipeline: &seaglass_types::pipeline::pipeline::Pipeline) -> Result<automerge::AutoCommit, crate::common::error::DocumentError> {
    let mut doc = automerge::AutoCommit::new();
    hydrate_into(&mut doc, &automerge::ROOT, pipeline)?;
    Ok(doc)
}

/// Hydrate pipeline fields into an existing document at the given parent object.
pub fn hydrate_into(
    doc: &mut automerge::AutoCommit,
    parent: &automerge::ObjId,
    pipeline: &seaglass_types::pipeline::pipeline::Pipeline,
) -> Result<(), crate::common::error::DocumentError> {
    validate_pipeline_for_hydration(pipeline)?;

    put_string(doc, parent, super::schema::VERSION, Some(&pipeline.version.to_string()))?;

    let meta_obj = put_map(doc, parent, super::schema::METADATA)?;
    hydrate_metadata(doc, &meta_obj, &pipeline.metadata)?;

    let io_obj = put_map(doc, parent, super::schema::IO)?;
    hydrate_io_config(doc, &io_obj, &pipeline.io)?;

    let exec_obj = put_map(doc, parent, super::schema::EXECUTION)?;
    hydrate_execution_config(doc, &exec_obj, &pipeline.execution)?;

    let val_obj = put_map(doc, parent, super::schema::VALIDATION)?;
    hydrate_validation_config(doc, &val_obj, &pipeline.validation)?;

    let nodes_list = put_list(doc, parent, super::schema::PIPELINE)?;
    for (i, node) in pipeline.pipeline.iter().enumerate() {
        let node_obj = insert_map_in_list(doc, &nodes_list, i)?;
        hydrate_node(doc, &node_obj, node)?;
    }

    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
fn validate_pipeline_for_hydration(pipeline: &seaglass_types::pipeline::pipeline::Pipeline) -> Result<(), crate::common::error::DocumentError> {
    let mut node_ids = std::collections::HashSet::with_capacity(pipeline.pipeline.len());

    for node in &pipeline.pipeline {
        validate_node_for_hydration(node)?;
        if !node_ids.insert(node.id.as_str()) {
            return Err(crate::common::error::DocumentError::ValidationError(format!(
                "pipeline node '{}' already exists",
                node.id
            )));
        }
    }

    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_node_for_hydration(node: &seaglass_types::pipeline::node::Node) -> Result<(), crate::common::error::DocumentError> {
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
    validate_input_source_for_hydration(InputSourceHydrationRequest {
        node_id: &node.id,
        input_source: &node.input_source,
        field: "input source",
    })?;
    if let Some(join_source) = &node.join_source {
        validate_input_source_for_hydration(InputSourceHydrationRequest {
            node_id: &node.id,
            input_source: join_source,
            field: "join source",
        })?;
    }
    if let Some(pos) = &node.position {
        if !pos.x.is_finite() || !pos.y.is_finite() {
            return Err(crate::common::error::DocumentError::ValidationError(format!(
                "pipeline node '{}' position must be finite",
                node.id
            )));
        }
    }
    for transform in &node.transformations {
        validate_transformation_for_hydration(Some(&node.id), transform)?;
    }
    for validation in &node.validations {
        validate_validation_for_hydration(&node.id, validation)?;
    }

    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn validate_input_source_for_hydration(
    request: InputSourceHydrationRequest<'_>,
) -> Result<(), crate::common::error::DocumentError> {
    match request.input_source {
        seaglass_types::pipeline::input_source::InputSource::Node(source_id) | seaglass_types::pipeline::input_source::InputSource::NodeUnmatched(source_id)
            if source_id.is_empty() =>
        {
            Err(crate::common::error::DocumentError::ValidationError(format!(
                "pipeline node '{}' {} node id must not be empty",
                request.node_id, request.field
            )))
        }
        _ => Ok(()),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
pub(crate) fn validate_transformation_for_hydration(
    node_id: Option<&str>,
    transform: &seaglass_types::pipeline::transformation::Transformation,
) -> Result<(), crate::common::error::DocumentError> {
    if transform.type_name.as_str().is_empty() {
        return Err(transformation_hydration_error(
            TransformationHydrationErrorRequest {
                node_id,
                detail: "type must not be empty",
            },
        ));
    }
    if let seaglass_types::pipeline::transformation::OutputMode::CustomColumn(name) = &transform.output_mode {
        if name.is_empty() {
            return Err(transformation_hydration_error(
                TransformationHydrationErrorRequest {
                    node_id,
                    detail: "output column must not be empty",
                },
            ));
        }
    }
    if let Some(params) = &transform.params {
        for key in params.keys() {
            if key.is_empty() {
                return Err(transformation_hydration_error(
                    TransformationHydrationErrorRequest {
                        node_id,
                        detail: "parameter key must not be empty",
                    },
                ));
            }
        }
    }

    Ok(())
}

fn transformation_hydration_error(
    request: TransformationHydrationErrorRequest<'_>,
) -> crate::common::error::DocumentError {
    let subject = match request.node_id {
        Some(node_id) => format!("pipeline node '{node_id}' transformation"),
        None => "pipeline transformation".to_string(),
    };
    crate::common::error::DocumentError::ValidationError(format!(
        "{subject} {}",
        request.detail
    ))
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
pub(crate) fn validate_validation_for_hydration(
    node_id: &str,
    validation: &seaglass_types::pipeline::validation_item::Validation,
) -> Result<(), crate::common::error::DocumentError> {
    if validation.name.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(format!(
            "pipeline node '{node_id}' validation name must not be empty"
        )));
    }
    validate_optional_validation_string_for_hydration(ValidationStringHydrationRequest {
        node_id,
        validation,
        value: validation.expression.as_deref(),
        field: "expression",
    })?;
    validate_optional_validation_string_for_hydration(ValidationStringHydrationRequest {
        node_id,
        validation,
        value: validation.column.as_deref(),
        field: "column",
    })?;
    validate_optional_validation_string_for_hydration(ValidationStringHydrationRequest {
        node_id,
        validation,
        value: validation.severity.as_deref(),
        field: "severity",
    })?;
    validate_optional_validation_string_for_hydration(ValidationStringHydrationRequest {
        node_id,
        validation,
        value: validation.where_clause.as_deref(),
        field: "where clause",
    })?;
    if validation.error_message.is_empty() {
        return Err(validation_hydration_error(
            ValidationHydrationErrorRequest {
                node_id,
                validation,
                detail: "error message must not be empty",
            },
        ));
    }
    validate_optional_validation_string_for_hydration(ValidationStringHydrationRequest {
        node_id,
        validation,
        value: validation.color.as_deref(),
        field: "color",
    })?;
    if validation.tags.iter().any(String::is_empty) {
        return Err(validation_hydration_error(
            ValidationHydrationErrorRequest {
                node_id,
                validation,
                detail: "tag must not be empty",
            },
        ));
    }

    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn validate_optional_validation_string_for_hydration(
    request: ValidationStringHydrationRequest<'_>,
) -> Result<(), crate::common::error::DocumentError> {
    if request.value == Some("") {
        return Err(validation_hydration_error(
            ValidationHydrationErrorRequest {
                node_id: request.node_id,
                validation: request.validation,
                detail: &format!("{} must not be empty", request.field),
            },
        ));
    }

    Ok(())
}

fn validation_hydration_error(
    request: ValidationHydrationErrorRequest<'_>,
) -> crate::common::error::DocumentError {
    crate::common::error::DocumentError::ValidationError(format!(
        "pipeline node '{}' validation '{}' {}",
        request.node_id, request.validation.name, request.detail
    ))
}

// pub(crate) entry points used by mutations.rs
