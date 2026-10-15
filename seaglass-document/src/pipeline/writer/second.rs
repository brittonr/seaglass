pub(crate) fn hydrate_node_into(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    node: &seaglass_types::pipeline::node::Node,
) -> Result<(), crate::common::error::DocumentError> {
    hydrate_node(doc, obj, node)
}
pub(crate) fn hydrate_transformation_into(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    t: &seaglass_types::pipeline::transformation::Transformation,
) -> Result<(), crate::common::error::DocumentError> {
    hydrate_transformation(doc, obj, t)
}
pub(crate) fn hydrate_metadata_into(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    meta: &seaglass_types::pipeline::config::Metadata,
) -> Result<(), crate::common::error::DocumentError> {
    hydrate_metadata(doc, obj, meta)
}
pub(crate) fn hydrate_io_config_into(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    io: &seaglass_types::pipeline::config::IoConfig,
) -> Result<(), crate::common::error::DocumentError> {
    hydrate_io_config(doc, obj, io)
}
pub(crate) fn hydrate_execution_config_into(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    exec: &seaglass_types::pipeline::config::ExecutionConfig,
) -> Result<(), crate::common::error::DocumentError> {
    hydrate_execution_config(doc, obj, exec)
}
pub(crate) fn hydrate_validation_config_into(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    val: &seaglass_types::pipeline::config::ValidationConfig,
) -> Result<(), crate::common::error::DocumentError> {
    hydrate_validation_config(doc, obj, val)
}

fn hydrate_metadata(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    meta: &seaglass_types::pipeline::config::Metadata,
) -> Result<(), crate::common::error::DocumentError> {
    put_string(doc, obj, super::schema::CREATED_AT, Some(&meta.created_at))?;
    put_string(doc, obj, super::schema::DESCRIPTION, Some(&meta.description))?;
    put_string(doc, obj, super::schema::AUTHOR, Some(&meta.author))?;

    let tags_list = put_list(doc, obj, super::schema::TAGS)?;
    for (i, tag) in meta.tags.iter().enumerate() {
        insert_string_in_list(doc, &tags_list, i, tag.as_str())?;
    }

    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn hydrate_io_config(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    io: &seaglass_types::pipeline::config::IoConfig,
) -> Result<(), crate::common::error::DocumentError> {
    let files_list = put_list(doc, obj, super::schema::INPUT_FILES)?;
    for (i, f) in io.input_files.iter().enumerate() {
        insert_string_in_list(doc, &files_list, i, f.as_str())?;
    }

    put_string(doc, obj, super::schema::OUTPUT_FILE, io.output_file.as_deref())?;
    put_string(
        doc,
        obj,
        super::schema::INPUT_FORMAT,
        Some(&format!("{:?}", io.input_format)),
    )?;
    put_string(
        doc,
        obj,
        super::schema::OUTPUT_FORMAT,
        Some(&format!("{:?}", io.output_format)),
    )?;
    put_string(doc, obj, super::schema::DELIMITER, Some(&io.delimiter))?;
    put_string(
        doc,
        obj,
        super::schema::EXCEL_SHEET_NAME,
        io.excel_sheet_name.as_deref(),
    )?;
    put_bool(doc, obj, super::schema::HAS_HEADER, io.has_header)
}

fn hydrate_execution_config(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    exec: &seaglass_types::pipeline::config::ExecutionConfig,
) -> Result<(), crate::common::error::DocumentError> {
    put_bool(doc, obj, super::schema::PARALLEL, exec.parallel)?;
    put_u64(doc, obj, super::schema::BATCH_SIZE_ROWS, exec.batch_size_rows as u64)?;
    put_string(doc, obj, super::schema::LOG_LEVEL, Some(&exec.log_level))?;
    put_bool(doc, obj, super::schema::CACHE_ENABLED, exec.cache_enabled)?;
    put_u64(doc, obj, super::schema::MEMORY_LIMIT_MB, exec.memory_limit_mb as u64)?;
    put_u64(doc, obj, super::schema::TIMEOUT_SECS, exec.timeout_secs as u64)?;
    put_bool(doc, obj, super::schema::VALIDATE_INPUT, exec.validate_input)?;
    put_bool(doc, obj, super::schema::VALIDATE_OUTPUT, exec.validate_output)?;
    put_bool(
        doc,
        obj,
        super::schema::ENABLE_TYPE_INFERENCE,
        exec.enable_type_inference,
    )
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn hydrate_validation_config(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    val: &seaglass_types::pipeline::config::ValidationConfig,
) -> Result<(), crate::common::error::DocumentError> {
    put_bool(doc, obj, super::schema::ENABLED, val.enabled)?;
    put_bool(doc, obj, super::schema::STOP_ON_ERROR, val.stop_on_error)?;
    put_u64(doc, obj, super::schema::MAX_ERRORS_COUNT, val.max_errors_count as u64)?;
    put_u64(
        doc,
        obj,
        super::schema::MAX_WARNINGS_COUNT,
        val.max_warnings_count as u64,
    )?;
    put_bool(doc, obj, super::schema::VALIDATE_TYPES, val.validate_types)?;
    put_bool(doc, obj, super::schema::VALIDATE_RANGES, val.validate_ranges)?;
    put_bool(doc, obj, super::schema::VALIDATE_FORMATS, val.validate_formats)?;
    put_bool(
        doc,
        obj,
        super::schema::VALIDATE_BUSINESS_RULES,
        val.validate_business_rules,
    )?;
    put_bool(doc, obj, super::schema::VALIDATE_REFERENCES, val.validate_references)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn hydrate_node(doc: &mut automerge::AutoCommit, obj: &automerge::ObjId, node: &seaglass_types::pipeline::node::Node) -> Result<(), crate::common::error::DocumentError> {
    validate_node_for_hydration(node)?;

    put_string(doc, obj, super::schema::ID, Some(&node.id))?;
    put_string(doc, obj, super::schema::NAME, Some(&node.name))?;
    put_string(doc, obj, super::schema::INPUT_SOURCE, Some(node.input_source.as_str()))?;

    if let Some(pos) = &node.position {
        let pos_obj = put_map(doc, obj, super::schema::POSITION)?;
        put_f64(doc, &pos_obj, super::schema::X, pos.x as f64)?;
        put_f64(doc, &pos_obj, super::schema::Y, pos.y as f64)?;
    }

    let transforms_list = put_list(doc, obj, super::schema::TRANSFORMATIONS)?;
    for (i, t) in node.transformations.iter().enumerate() {
        let t_obj = insert_map_in_list(doc, &transforms_list, i)?;
        hydrate_transformation(doc, &t_obj, t)?;
    }

    let validations_list = put_list(doc, obj, super::schema::VALIDATIONS)?;
    for (i, v) in node.validations.iter().enumerate() {
        let v_obj = insert_map_in_list(doc, &validations_list, i)?;
        hydrate_validation_into(doc, &v_obj, v)?;
    }

    Ok(())
}
