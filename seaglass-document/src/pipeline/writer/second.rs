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
    put_string(doc, obj, super::schema::METADATA_NAME, Some(&meta.name))?;
    put_string(doc, obj, super::schema::METADATA_VERSION, Some(&meta.version))?;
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
    match &io.input {
        seaglass_types::pipeline::config::InputEndpoint::Files(files) => {
            put_string(doc, obj, super::schema::SOURCE_ENDPOINT, None)?;
            let files_list = put_list(doc, obj, super::schema::INPUT_FILES)?;
            for (i, file) in files.iter().enumerate() {
                insert_string_in_list(doc, &files_list, i, file)?;
            }
        }
        seaglass_types::pipeline::config::InputEndpoint::Provider(endpoint) => {
            put_list(doc, obj, super::schema::INPUT_FILES)?;
            hydrate_endpoint(doc, obj, super::schema::SOURCE_ENDPOINT, endpoint)?;
        }
        seaglass_types::pipeline::config::InputEndpoint::None => {
            put_string(doc, obj, super::schema::SOURCE_ENDPOINT, None)?;
            put_list(doc, obj, super::schema::INPUT_FILES)?;
        }
    }
    match &io.output {
        seaglass_types::pipeline::config::OutputEndpoint::File(file) => {
            put_string(doc, obj, super::schema::SINK_ENDPOINT, None)?;
            put_string(doc, obj, super::schema::OUTPUT_FILE, Some(file))?;
        }
        seaglass_types::pipeline::config::OutputEndpoint::Provider(endpoint) => {
            put_string(doc, obj, super::schema::OUTPUT_FILE, None)?;
            hydrate_endpoint(doc, obj, super::schema::SINK_ENDPOINT, endpoint)?;
        }
        seaglass_types::pipeline::config::OutputEndpoint::None => {
            put_string(doc, obj, super::schema::OUTPUT_FILE, None)?;
            put_string(doc, obj, super::schema::SINK_ENDPOINT, None)?;
        }
    }
    put_string(
        doc,
        obj,
        super::schema::INPUT_FORMAT,
        Some(io.input_format.as_str()),
    )?;
    put_string(
        doc,
        obj,
        super::schema::OUTPUT_FORMAT,
        Some(io.output_format.as_str()),
    )?;
    put_string(doc, obj, super::schema::DELIMITER, Some(&io.delimiter))?;
    put_string(
        doc,
        obj,
        super::schema::EXCEL_SHEET_NAME,
        io.excel_sheet_name.as_deref(),
    )?;
    put_bool(doc, obj, super::schema::HAS_HEADER, io.has_header)?;
    if let Some(options) = io.parquet_options {
        let parquet_obj = put_map(doc, obj, super::schema::PARQUET_OPTIONS)?;
        let compression = match options.compression {
            seaglass_types::pipeline::config::ParquetCompression::Snappy => "snappy",
            seaglass_types::pipeline::config::ParquetCompression::Uncompressed => "uncompressed",
        };
        put_string(doc, &parquet_obj, super::schema::COMPRESSION, Some(compression))?;
    }
    put_string(doc, obj, super::schema::JSON_ROW_POINTER, io.json_row_pointer.as_deref())?;
    hydrate_string_map(doc, obj, super::schema::JSON_COLUMN_PATHS, io.json_column_paths.as_ref())?;
    put_string(doc, obj, super::schema::XML_ROW_PATH, io.xml_row_path.as_deref())?;
    hydrate_string_map(doc, obj, super::schema::XML_COLUMN_PATHS, io.xml_column_paths.as_ref())?;
    Ok(())
}

fn hydrate_string_map(
    doc: &mut automerge::AutoCommit,
    parent: &automerge::ObjId,
    field: &str,
    values: Option<&std::collections::BTreeMap<String, String>>,
) -> Result<(), crate::common::error::DocumentError> {
    if let Some(values) = values {
        let map = put_map(doc, parent, field)?;
        for (key, value) in values {
            put_string(doc, &map, key, Some(value))?;
        }
    } else {
        put_string(doc, parent, field, None)?;
    }
    Ok(())
}

fn hydrate_endpoint(
    doc: &mut automerge::AutoCommit,
    parent: &automerge::ObjId,
    field: &str,
    endpoint: &seaglass_types::pipeline::config::ProviderEndpointSpec,
) -> Result<(), crate::common::error::DocumentError> {
    let map = put_map(doc, parent, field)?;
    put_string(doc, &map, super::schema::PROVIDER, Some(endpoint.provider()))?;
    put_string(doc, &map, super::schema::ENDPOINT, Some(endpoint.endpoint()))?;
    hydrate_string_map(doc, &map, super::schema::ENDPOINT_PARAMS, Some(endpoint.params()))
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
    put_bool(doc, obj, super::schema::VALIDATE_REFERENCES, val.validate_references)?;
    put_string(
        doc,
        obj,
        super::schema::REJECTED_OUTPUT,
        val.rejected_output.as_deref(),
    )?;
    put_string(
        doc,
        obj,
        super::schema::ON_FAILURE,
        Some(match val.on_failure {
            seaglass_types::pipeline::config::ValidationFailureMode::Keep => "keep",
            seaglass_types::pipeline::config::ValidationFailureMode::Split => "split",
        }),
    )
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional document core returns typed errors while caller-owned tests assert outcomes"))]
fn hydrate_node(doc: &mut automerge::AutoCommit, obj: &automerge::ObjId, node: &seaglass_types::pipeline::node::Node) -> Result<(), crate::common::error::DocumentError> {
    validate_node_for_hydration(node)?;

    put_string(doc, obj, super::schema::ID, Some(&node.id))?;
    put_string(doc, obj, super::schema::NAME, Some(&node.name))?;
    super::source_codec::put_input_source(doc, obj, &node.input_source)?;
    super::source_codec::put_join_source(doc, obj, node.join_source.as_ref())?;
    put_node_role(doc, obj, node.role)?;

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

/// Write or remove a node's declared role using the durable role spelling.
pub(crate) fn put_node_role(
    doc: &mut automerge::AutoCommit,
    obj: &automerge::ObjId,
    role: Option<seaglass_types::pipeline::node_role::NodeRoleKind>,
) -> Result<(), crate::common::error::DocumentError> {
    let value = role.map(|role| match role {
        seaglass_types::pipeline::node_role::NodeRoleKind::Source => "Source",
        seaglass_types::pipeline::node_role::NodeRoleKind::Transform => "Transform",
        seaglass_types::pipeline::node_role::NodeRoleKind::Sink => "Sink",
        seaglass_types::pipeline::node_role::NodeRoleKind::Compatibility => "Compatibility",
        seaglass_types::pipeline::node_role::NodeRoleKind::Unknown => "Unknown",
    });
    put_string(doc, obj, super::schema::ROLE, value)
}
