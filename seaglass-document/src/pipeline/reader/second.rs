fn materialize_io_config(doc: &automerge::AutoCommit, obj: &automerge::ObjId) -> Result<seaglass_types::pipeline::config::IoConfig, crate::common::error::DocumentError> {
    let input_format_str = require_section_string(doc, obj, PipelineSection::Io, super::schema::INPUT_FORMAT)?;
    let output_format_str =
        require_section_string(doc, obj, PipelineSection::Io, super::schema::OUTPUT_FORMAT)?;

    let files = get_list(doc, obj, super::schema::INPUT_FILES)?;
    let source = materialize_endpoint(doc, obj, super::schema::SOURCE_ENDPOINT)?;
    let input = match (files, source) {
        (Some(_), Some(endpoint)) => {
            if !materialize_string_list(doc, obj, super::schema::INPUT_FILES)?.is_empty() {
                return Err(crate::common::error::DocumentError::MaterializeError(
                    "pipeline io.input_files conflicts with source_endpoint".to_string(),
                ));
            }
            seaglass_types::pipeline::config::InputEndpoint::Provider(endpoint)
        },
        (Some(_), None) => {
            let files = materialize_string_list(doc, obj, super::schema::INPUT_FILES)?;
            if files.is_empty() {
                seaglass_types::pipeline::config::InputEndpoint::None
            } else {
                seaglass_types::pipeline::config::InputEndpoint::Files(files)
            }
        }
        (None, Some(endpoint)) => seaglass_types::pipeline::config::InputEndpoint::Provider(endpoint),
        (None, None) => seaglass_types::pipeline::config::InputEndpoint::None,
    };
    let file = get_string(doc, obj, super::schema::OUTPUT_FILE)?;
    let sink = materialize_endpoint(doc, obj, super::schema::SINK_ENDPOINT)?;
    let output = match (file, sink) {
        (Some(_), Some(_)) => return Err(crate::common::error::DocumentError::MaterializeError(
            "pipeline io.output_file conflicts with sink_endpoint".to_string(),
        )),
        (Some(file), None) => seaglass_types::pipeline::config::OutputEndpoint::File(file),
        (None, Some(endpoint)) => seaglass_types::pipeline::config::OutputEndpoint::Provider(endpoint),
        (None, None) => seaglass_types::pipeline::config::OutputEndpoint::None,
    };

    Ok(seaglass_types::pipeline::config::IoConfig {
        input,
        output,
        source_endpoints: std::collections::BTreeMap::new(),
        sink_endpoints: std::collections::BTreeMap::new(),
        input_format: parse_file_format(PipelineFormatField::Input, &input_format_str)?,
        output_format: parse_file_format(PipelineFormatField::Output, &output_format_str)?,
        delimiter: require_section_string(doc, obj, PipelineSection::Io, super::schema::DELIMITER)?,
        excel_sheet_name: get_string(doc, obj, super::schema::EXCEL_SHEET_NAME)?,
        has_header: require_section_bool(doc, obj, PipelineSection::Io, super::schema::HAS_HEADER)?,
        parquet_options: materialize_parquet_options(doc, obj)?,
        json_row_pointer: get_string(doc, obj, super::schema::JSON_ROW_POINTER)?,
        json_column_paths: materialize_string_map(doc, obj, super::schema::JSON_COLUMN_PATHS)?,
        xml_row_path: get_string(doc, obj, super::schema::XML_ROW_PATH)?,
        xml_column_paths: materialize_string_map(doc, obj, super::schema::XML_COLUMN_PATHS)?,
    })
}

fn materialize_string_map(
    doc: &automerge::AutoCommit,
    parent: &automerge::ObjId,
    field: &str,
) -> Result<Option<std::collections::BTreeMap<String, String>>, crate::common::error::DocumentError> {
    let Some(map) = get_map(doc, parent, field)? else {
        return Ok(None);
    };
    let mut values = std::collections::BTreeMap::new();
    for key in doc.keys(&map) {
        let value = get_string(doc, &map, &key)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("pipeline io.{field}.{key} must be a string"))
        })?;
        values.insert(key, value);
    }
    Ok(Some(values))
}

fn materialize_endpoint(
    doc: &automerge::AutoCommit,
    io: &automerge::ObjId,
    field: &str,
) -> Result<Option<seaglass_types::pipeline::config::ProviderEndpointSpec>, crate::common::error::DocumentError> {
    let Some(map) = get_map(doc, io, field)? else {
        return Ok(None);
    };
    for key in doc.keys(&map) {
        if key != super::schema::PROVIDER && key != super::schema::ENDPOINT && key != super::schema::ENDPOINT_PARAMS {
            return Err(crate::common::error::DocumentError::MaterializeError(format!(
                "pipeline io.{field} contains unsupported authority field"
            )));
        }
    }
    let provider = get_string(doc, &map, super::schema::PROVIDER)?
        .ok_or_else(|| crate::common::error::DocumentError::MaterializeError(format!("pipeline io.{field}.provider must be a nonempty string")))?;
    let endpoint = get_string(doc, &map, super::schema::ENDPOINT)?
        .ok_or_else(|| crate::common::error::DocumentError::MaterializeError(format!("pipeline io.{field}.endpoint must be a nonempty string")))?;
    let params = materialize_string_map(doc, &map, super::schema::ENDPOINT_PARAMS)?.unwrap_or_default();
    let endpoint = seaglass_types::pipeline::config::ProviderEndpointSpec::new(seaglass_types::pipeline::config::ProviderEndpointRequest { provider, endpoint, params })
        .map_err(|detail| crate::common::error::DocumentError::MaterializeError(format!("pipeline io.{field} {detail}")))?;
    Ok(Some(endpoint))
}

fn materialize_parquet_options(
    doc: &automerge::AutoCommit,
    io: &automerge::ObjId,
) -> Result<Option<seaglass_types::pipeline::config::ParquetOptions>, crate::common::error::DocumentError> {
    let Some(options) = get_map(doc, io, super::schema::PARQUET_OPTIONS)? else {
        return Ok(None);
    };
    for key in doc.keys(&options) {
        if key != super::schema::COMPRESSION {
            return Err(crate::common::error::DocumentError::MaterializeError(format!(
                "pipeline io.parquet_options has unsupported field '{key}'"
            )));
        }
    }
    let compression = match get_string(doc, &options, super::schema::COMPRESSION)?.as_deref() {
        None | Some("snappy") => seaglass_types::pipeline::config::ParquetCompression::Snappy,
        Some("uncompressed") => seaglass_types::pipeline::config::ParquetCompression::Uncompressed,
        Some(other) => {
            return Err(crate::common::error::DocumentError::MaterializeError(format!(
                "pipeline io.parquet_options.compression '{other}' is unsupported"
            )));
        }
    };
    Ok(Some(seaglass_types::pipeline::config::ParquetOptions { compression }))
}

fn materialize_execution_config(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
) -> Result<seaglass_types::pipeline::config::ExecutionConfig, crate::common::error::DocumentError> {
    Ok(seaglass_types::pipeline::config::ExecutionConfig {
        parallel: require_section_bool(doc, obj, PipelineSection::Execution, super::schema::PARALLEL)?,
        batch_size_rows: checked_u32(
            require_section_u64(doc, obj, PipelineSection::Execution, super::schema::BATCH_SIZE_ROWS)?,
            super::schema::BATCH_SIZE_ROWS,
        )?,
        log_level: require_section_string(doc, obj, PipelineSection::Execution, super::schema::LOG_LEVEL)?,
        cache_enabled: require_section_bool(
            doc,
            obj,
            PipelineSection::Execution,
            super::schema::CACHE_ENABLED,
        )?,
        memory_limit_mb: checked_u32(
            require_section_u64(doc, obj, PipelineSection::Execution, super::schema::MEMORY_LIMIT_MB)?,
            super::schema::MEMORY_LIMIT_MB,
        )?,
        timeout_secs: checked_u32(
            require_section_u64(doc, obj, PipelineSection::Execution, super::schema::TIMEOUT_SECS)?,
            super::schema::TIMEOUT_SECS,
        )?,
        validate_input: require_section_bool(
            doc,
            obj,
            PipelineSection::Execution,
            super::schema::VALIDATE_INPUT,
        )?,
        validate_output: require_section_bool(
            doc,
            obj,
            PipelineSection::Execution,
            super::schema::VALIDATE_OUTPUT,
        )?,
        enable_type_inference: require_section_bool(
            doc,
            obj,
            PipelineSection::Execution,
            super::schema::ENABLE_TYPE_INFERENCE,
        )?,
    })
}

fn materialize_validation_config(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
) -> Result<seaglass_types::pipeline::config::ValidationConfig, crate::common::error::DocumentError> {
    Ok(seaglass_types::pipeline::config::ValidationConfig {
        enabled: require_section_bool(doc, obj, PipelineSection::Validation, super::schema::ENABLED)?,
        stop_on_error: require_section_bool(
            doc,
            obj,
            PipelineSection::Validation,
            super::schema::STOP_ON_ERROR,
        )?,
        max_errors_count: checked_u32(
            require_section_u64(doc, obj, PipelineSection::Validation, super::schema::MAX_ERRORS_COUNT)?,
            super::schema::MAX_ERRORS_COUNT,
        )?,
        max_warnings_count: checked_u32(
            require_section_u64(doc, obj, PipelineSection::Validation, super::schema::MAX_WARNINGS_COUNT)?,
            super::schema::MAX_WARNINGS_COUNT,
        )?,
        validate_types: require_section_bool(
            doc,
            obj,
            PipelineSection::Validation,
            super::schema::VALIDATE_TYPES,
        )?,
        validate_ranges: require_section_bool(
            doc,
            obj,
            PipelineSection::Validation,
            super::schema::VALIDATE_RANGES,
        )?,
        validate_formats: require_section_bool(
            doc,
            obj,
            PipelineSection::Validation,
            super::schema::VALIDATE_FORMATS,
        )?,
        validate_business_rules: require_section_bool(
            doc,
            obj,
            PipelineSection::Validation,
            super::schema::VALIDATE_BUSINESS_RULES,
        )?,
        validate_references: require_section_bool(
            doc,
            obj,
            PipelineSection::Validation,
            super::schema::VALIDATE_REFERENCES,
        )?,
        rejected_output: get_string(doc, obj, super::schema::REJECTED_OUTPUT)?,
        on_failure: match get_string(doc, obj, super::schema::ON_FAILURE)?.as_deref() {
            None | Some("keep") => {
                seaglass_types::pipeline::config::ValidationFailureMode::Keep
            }
            Some("split") => seaglass_types::pipeline::config::ValidationFailureMode::Split,
            Some(_) => {
                return Err(crate::common::error::DocumentError::MaterializeError(
                    "pipeline validation on_failure must be keep or split".to_string(),
                ))
            }
        },
    })
}

fn materialize_nodes(doc: &automerge::AutoCommit, list: &automerge::ObjId) -> Result<Vec<seaglass_types::pipeline::node::Node>, crate::common::error::DocumentError> {
    let len = list_length(doc, list);
    let mut nodes = Vec::with_capacity(len);
    let mut node_ids = std::collections::HashSet::with_capacity(len);

    for i in 0..len {
        let node_obj = get_list_map(doc, list, i)?.ok_or_else(|| {
            crate::common::error::DocumentError::MaterializeError(format!("node at index {i} is not a map"))
        })?;
        let node = materialize_node(doc, &node_obj)?;
        if !node_ids.insert(node.id.clone()) {
            return Err(crate::common::error::DocumentError::MaterializeError(format!(
                "pipeline node '{}' already exists",
                node.id
            )));
        }
        nodes.push(node);
    }

    Ok(nodes)
}

fn require_node_string(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    field: &str,
) -> Result<String, crate::common::error::DocumentError> {
    get_string(doc, obj, field)?.ok_or_else(|| {
        crate::common::error::DocumentError::MaterializeError(format!("pipeline node {field} must be a string"))
    })
}

fn materialize_node(doc: &automerge::AutoCommit, obj: &automerge::ObjId) -> Result<seaglass_types::pipeline::node::Node, crate::common::error::DocumentError> {
    debug_assert!(!super::schema::ID.is_empty(), "node id key must not be empty");
    debug_assert!(
        !super::schema::INPUT_SOURCE.is_empty(),
        "input source key must not be empty"
    );

    let id = seaglass_types::pipeline::NodeId::try_from(require_node_string(doc, obj, super::schema::ID)?)
        .map_err(|error| crate::common::error::DocumentError::MaterializeError(format!("pipeline node id is invalid: {error}")))?;
    let name = require_node_string(doc, obj, super::schema::NAME)?;
    let role = match get_string(doc, obj, super::schema::ROLE)?.as_deref() {
        None => None,
        Some("Source") => Some(seaglass_types::pipeline::node_role::NodeRoleKind::Source),
        Some("Transform") => Some(seaglass_types::pipeline::node_role::NodeRoleKind::Transform),
        Some("Sink") => Some(seaglass_types::pipeline::node_role::NodeRoleKind::Sink),
        Some("Compatibility") => Some(seaglass_types::pipeline::node_role::NodeRoleKind::Compatibility),
        Some("Unknown") => Some(seaglass_types::pipeline::node_role::NodeRoleKind::Unknown),
        Some(_) => return Err(crate::common::error::DocumentError::MaterializeError(
            "pipeline node role is invalid".to_string()
        )),
    };

    let position = match get_map(doc, obj, super::schema::POSITION)? {
        Some(pos_obj) => {
            let x = require_position_coordinate(doc, &pos_obj, &id, PositionCoordinate::X)?;
            let y = require_position_coordinate(doc, &pos_obj, &id, PositionCoordinate::Y)?;
            Some(seaglass_types::pipeline::position::Position::new(x, y))
        }
        None => None,
    };

    let transformations = match get_list(doc, obj, super::schema::TRANSFORMATIONS)? {
        Some(list) => materialize_transformations(doc, &list)?,
        None => Vec::new(),
    };

    let validations = match get_list(doc, obj, super::schema::VALIDATIONS)? {
        Some(list) => materialize_validation_items(doc, &list)?,
        None => Vec::new(),
    };

    let node = seaglass_types::pipeline::node::Node {
        id,
        name,
        role,
        input_source: super::source_codec::read_input_source(doc, obj)?,
        join_source: super::source_codec::read_join_source(doc, obj)?,
        position,
        validations,
        transformations,
        input_df: None,
        output_df: None,
        split_unmatched_df: None,
        dirty: false,
        validation_report: None,
        last_input_hash: None,
        last_output_hash: None,
        execution_state: seaglass_types::pipeline::execution_state::NodeExecutionState::Idle,
        last_run: None,
    };
    validate_materialized_node(&node)?;
    Ok(node)
}
