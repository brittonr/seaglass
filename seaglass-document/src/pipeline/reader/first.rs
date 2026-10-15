/// Materialize a Pipeline from an Automerge document.
pub fn materialize(doc: &automerge::AutoCommit) -> Result<seaglass_types::pipeline::pipeline::Pipeline, crate::common::error::DocumentError> {
    materialize_from(doc, &automerge::ROOT)
}

/// Materialize from a specific parent object (for embedding in larger docs).
pub fn materialize_from(doc: &automerge::AutoCommit, parent: &automerge::ObjId) -> Result<seaglass_types::pipeline::pipeline::Pipeline, crate::common::error::DocumentError> {
    debug_assert!(!super::schema::VERSION.is_empty(), "version key must not be empty");
    debug_assert!(!super::schema::PIPELINE.is_empty(), "pipeline key must not be empty");

    let version_str = get_string(doc, parent, super::schema::VERSION)?.unwrap_or_else(|| "0.1.0".to_string());
    let version = parse_version(&version_str)?;

    let metadata = match get_map(doc, parent, super::schema::METADATA)? {
        Some(obj) => materialize_metadata(doc, &obj)?,
        None => default_metadata(),
    };

    let io = match get_map(doc, parent, super::schema::IO)? {
        Some(obj) => materialize_io_config(doc, &obj)?,
        None => default_io_config(),
    };

    let execution = match get_map(doc, parent, super::schema::EXECUTION)? {
        Some(obj) => materialize_execution_config(doc, &obj)?,
        None => default_execution_config(),
    };

    let validation = match get_map(doc, parent, super::schema::VALIDATION)? {
        Some(obj) => materialize_validation_config(doc, &obj)?,
        None => default_validation_config(),
    };

    let nodes = match get_list(doc, parent, super::schema::PIPELINE)? {
        Some(list) => materialize_nodes(doc, &list)?,
        None => Vec::new(),
    };

    let mut pipeline = seaglass_types::pipeline::pipeline::Pipeline::create_pipeline(metadata.created_at.clone());
    pipeline.version = version;
    pipeline.metadata = metadata;
    pipeline.io = io;
    pipeline.execution = execution;
    pipeline.validation = validation;
    pipeline.pipeline = nodes;
    pipeline.force_rebuild_index();

    Ok(pipeline)
}

fn default_metadata() -> seaglass_types::pipeline::config::Metadata {
    seaglass_types::pipeline::config::Metadata {
        created_at: String::new(),
        description: String::new(),
        author: String::new(),
        tags: Vec::new(),
    }
}

fn default_io_config() -> seaglass_types::pipeline::config::IoConfig {
    seaglass_types::pipeline::config::IoConfig {
        input_files: Vec::new(),
        output_file: None,
        input_format: seaglass_types::parsed::ParsedFileFormat::Csv,
        output_format: seaglass_types::parsed::ParsedFileFormat::Csv,
        delimiter: ",".to_string(),
        excel_sheet_name: None,
        has_header: true,
    }
}

fn default_execution_config() -> seaglass_types::pipeline::config::ExecutionConfig {
    seaglass_types::pipeline::config::ExecutionConfig {
        parallel: false,
        batch_size_rows: 1000,
        log_level: "info".to_string(),
        cache_enabled: false,
        memory_limit_mb: 512,
        timeout_secs: 300,
        validate_input: true,
        validate_output: true,
        enable_type_inference: false,
    }
}

fn default_validation_config() -> seaglass_types::pipeline::config::ValidationConfig {
    seaglass_types::pipeline::config::ValidationConfig {
        enabled: true,
        stop_on_error: false,
        max_errors_count: 100,
        max_warnings_count: 1000,
        validate_types: true,
        validate_ranges: true,
        validate_formats: true,
        validate_business_rules: true,
        validate_references: true,
    }
}

fn materialize_metadata(doc: &automerge::AutoCommit, obj: &automerge::ObjId) -> Result<seaglass_types::pipeline::config::Metadata, crate::common::error::DocumentError> {
    Ok(seaglass_types::pipeline::config::Metadata {
        created_at: get_string(doc, obj, super::schema::CREATED_AT)?.unwrap_or_default(),
        description: get_string(doc, obj, super::schema::DESCRIPTION)?.unwrap_or_default(),
        author: get_string(doc, obj, super::schema::AUTHOR)?.unwrap_or_default(),
        tags: materialize_string_list(doc, obj, super::schema::TAGS)?,
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
enum PipelineSection {
    Io,
    Execution,
    Validation,
}

impl PipelineSection {
    const fn name(&self) -> &'static str {
        match self {
            Self::Io => "io",
            Self::Execution => "execution",
            Self::Validation => "validation",
        }
    }
}

enum SectionFieldKind {
    String,
    Bool,
    U64,
}

impl SectionFieldKind {
    const fn name(&self) -> &'static str {
        match self {
            Self::String => "a string",
            Self::Bool => "a bool",
            Self::U64 => "a u64",
        }
    }
}

fn required_section_field_error(
    section: PipelineSection,
    field: &str,
    kind: SectionFieldKind,
) -> crate::common::error::DocumentError {
    crate::common::error::DocumentError::MaterializeError(format!(
        "pipeline {} {field} must be {}",
        section.name(),
        kind.name()
    ))
}

fn require_section_string(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    section: PipelineSection,
    field: &str,
) -> Result<String, crate::common::error::DocumentError> {
    get_string(doc, obj, field)?
        .ok_or_else(|| required_section_field_error(section, field, SectionFieldKind::String))
}

fn require_section_bool(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    section: PipelineSection,
    field: &str,
) -> Result<bool, crate::common::error::DocumentError> {
    get_bool(doc, obj, field)?
        .ok_or_else(|| required_section_field_error(section, field, SectionFieldKind::Bool))
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn require_present_u64(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    field: &str,
    error: crate::common::error::DocumentError,
) -> Result<u64, crate::common::error::DocumentError> {
    match doc.get(obj, field) {
        Ok(Some((automerge::Value::Scalar(scalar), _))) => match scalar.as_ref() {
            automerge::ScalarValue::Uint(value) => Ok(*value),
            _ => Err(error),
        },
        Ok(Some((_, _))) | Ok(None) => Err(error),
        Err(err) => Err(crate::common::error::DocumentError::MaterializeError(format!(
            "get '{field}': {err}"
        ))),
    }
}

fn require_section_u64(
    doc: &automerge::AutoCommit,
    obj: &automerge::ObjId,
    section: PipelineSection,
    field: &str,
) -> Result<u64, crate::common::error::DocumentError> {
    require_present_u64(
        doc,
        obj,
        field,
        required_section_field_error(section, field, SectionFieldKind::U64),
    )
}
