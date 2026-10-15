#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_materialized_node(node: &seaglass_types::pipeline::node::Node) -> Result<(), crate::common::error::DocumentError> {
    if node.id.is_empty() {
        return Err(crate::common::error::DocumentError::MaterializeError(
            "pipeline node id must not be empty".to_string(),
        ));
    }
    if node.name.is_empty() {
        return Err(crate::common::error::DocumentError::MaterializeError(format!(
            "pipeline node '{}' name must not be empty",
            node.id
        )));
    }
    match &node.input_source {
        seaglass_types::pipeline::input_source::InputSource::Node(source_id) | seaglass_types::pipeline::input_source::InputSource::NodeUnmatched(source_id)
            if source_id.is_empty() =>
        {
            return Err(crate::common::error::DocumentError::MaterializeError(format!(
                "pipeline node '{}' input source node id must not be empty",
                node.id
            )));
        }
        _ => {}
    }
    if let Some(position) = &node.position {
        if !position.x.is_finite() || !position.y.is_finite() {
            return Err(crate::common::error::DocumentError::MaterializeError(format!(
                "pipeline node '{}' position must be finite",
                node.id
            )));
        }
    }
    Ok(())
}

fn materialize_transformations(
    doc: &automerge::AutoCommit,
    list: &automerge::ObjId,
) -> Result<Vec<seaglass_types::pipeline::transformation::Transformation>, crate::common::error::DocumentError> {
    let len = list_length(doc, list);
    let mut transforms = Vec::with_capacity(len);

    for i in 0..len {
        let t_obj = get_list_map(doc, list, i)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("transform at index {i} is not a map"))
        })?;
        transforms.push(materialize_transformation(doc, &t_obj)?);
    }

    Ok(transforms)
}

fn require_transformation_string(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    field: &str,
) -> Result<String, crate::common::error::DocumentError> {
    get_string(doc, obj, field)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!("pipeline transformation {field} must be a string"))
    })
}

fn require_transformation_bool(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    field: &str,
) -> Result<bool, crate::common::error::DocumentError> {
    get_bool(doc, obj, field)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!("pipeline transformation {field} must be a bool"))
    })
}

fn require_transformation_u64(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    field: &str,
) -> Result<u64, crate::common::error::DocumentError> {
    require_present_u64(
        doc,
        obj,
        field,
        crate::common::error::DocumentError::MaterializeError(format!("pipeline transformation {field} must be a u64")),
    )
}

fn materialize_transformation(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
) -> Result<seaglass_types::pipeline::transformation::Transformation, crate::common::error::DocumentError> {
    debug_assert!(!super::schema::TYPE_NAME.is_empty(), "type name key must not be empty");
    debug_assert!(!super::schema::INDEX.is_empty(), "index key must not be empty");

    let type_str = require_transformation_string(doc, obj, super::schema::TYPE_NAME)?;
    let column = require_transformation_string(doc, obj, super::schema::COLUMN)?;
    let description = get_string(doc, obj, super::schema::DESCRIPTION)?.unwrap_or_default();
    let is_enabled = require_transformation_bool(doc, obj, super::schema::ENABLED)?;
    let index = checked_u32(
        require_transformation_u64(doc, obj, super::schema::INDEX)?,
        "transformation.index",
    )?;

    let params = match get_map(doc, obj, super::schema::PARAMS)? {
        Some(params_obj) => Some(materialize_transformation_params(doc, &params_obj)?),
        None => None,
    };

    let where_clause = get_string(doc, obj, super::schema::WHERE_CLAUSE)?;

    let validate = match get_map(doc, obj, super::schema::VALIDATE)? {
        Some(val_obj) => Some(seaglass_types::validation::TransformationValidation {
            pattern: get_string(doc, &val_obj, super::schema::PATTERN)?,
            message: get_string(doc, &val_obj, super::schema::MESSAGE)?,
            custom: get_string(doc, &val_obj, super::schema::CUSTOM)?,
        }),
        None => None,
    };

    let output_mode_str = require_transformation_string(doc, obj, super::schema::OUTPUT_MODE)?;
    let output_mode = match output_mode_str.as_str() {
        "replace" => seaglass_types::pipeline::transformation::OutputMode::Replace,
        "newcolumn" => seaglass_types::pipeline::transformation::OutputMode::NewColumn,
        other => seaglass_types::pipeline::transformation::OutputMode::CustomColumn(other.to_string()),
    };

    let transform = seaglass_types::pipeline::transformation::Transformation {
        type_name: parse_transformation_type(&type_str),
        column,
        description,
        enabled: is_enabled,
        index,
        params,
        where_clause,
        validate,
        output_mode,
    };
    validate_materialized_transformation(&transform)?;
    Ok(transform)
}

fn materialize_transformation_params(
    doc: &automerge::AutoCommit,
    params_obj: &automerge::ObjId,
) -> Result<std::collections::HashMap<String, String>, crate::common::error::DocumentError> {
    let keys: Vec<String> = doc.keys(params_obj).map(|key| key.to_string()).collect();
    let mut params = std::collections::HashMap::with_capacity(keys.len());
    for key in keys {
        let value = get_string(doc, params_obj, &key)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!(
                "pipeline transformation parameter '{key}' must be a string"
            ))
        })?;
        params.insert(key, value);
    }
    Ok(params)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn validate_materialized_transformation(transform: &seaglass_types::pipeline::transformation::Transformation) -> Result<(), crate::common::error::DocumentError> {
    if transform.type_name.as_str().is_empty() {
        return Err(crate::common::error::DocumentError::MaterializeError(
            "pipeline transformation type must not be empty".to_string(),
        ));
    }
    if let seaglass_types::pipeline::transformation::OutputMode::CustomColumn(name) = &transform.output_mode {
        if name.is_empty() {
            return Err(crate::common::error::DocumentError::MaterializeError(
                "pipeline transformation output column must not be empty".to_string(),
            ));
        }
    }
    if let Some(params) = &transform.params {
        for key in params.keys() {
            if key.is_empty() {
                return Err(crate::common::error::DocumentError::MaterializeError(
                    "pipeline transformation parameter key must not be empty".to_string(),
                ));
            }
        }
    }
    Ok(())
}
