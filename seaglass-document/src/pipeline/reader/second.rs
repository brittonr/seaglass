fn materialize_io_config(doc: &automerge::AutoCommit, obj: &automerge::ObjId) -> Result<seaglass_types::pipeline::config::IoConfig, crate::common::error::DocumentError> {
    let input_format_str = require_section_string(doc, obj, PipelineSection::Io, super::schema::INPUT_FORMAT)?;
    let output_format_str =
        require_section_string(doc, obj, PipelineSection::Io, super::schema::OUTPUT_FORMAT)?;

    Ok(seaglass_types::pipeline::config::IoConfig {
        input_files: materialize_string_list(doc, obj, super::schema::INPUT_FILES)?,
        output_file: get_string(doc, obj, super::schema::OUTPUT_FILE)?,
        input_format: parse_file_format(PipelineFormatField::Input, &input_format_str)?,
        output_format: parse_file_format(PipelineFormatField::Output, &output_format_str)?,
        delimiter: require_section_string(doc, obj, PipelineSection::Io, super::schema::DELIMITER)?,
        excel_sheet_name: get_string(doc, obj, super::schema::EXCEL_SHEET_NAME)?,
        has_header: require_section_bool(doc, obj, PipelineSection::Io, super::schema::HAS_HEADER)?,
    })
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

    let id = require_node_string(doc, obj, super::schema::ID)?;
    let name = require_node_string(doc, obj, super::schema::NAME)?;
    let input_source_str = require_node_string(doc, obj, super::schema::INPUT_SOURCE)?;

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
        input_source: seaglass_types::pipeline::input_source::InputSource::from_string(&input_source_str),
        join_source: None,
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
    };
    validate_materialized_node(&node)?;
    Ok(node)
}
