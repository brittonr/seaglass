// Durable JSON PipelineSpec codec
// ---------------------------------------------------------------------------

pub fn serialize_pipeline_spec_json(
    pipeline_spec: &seaglass_kernel::pipeline::PipelineSpec,
) -> Result<Vec<u8>, PipelineFormatError> {
    serde_json::to_string_pretty(pipeline_spec)
        .map(|json| json.into_bytes())
        .map_err(json_serialization_error)
}

pub fn deserialize_pipeline_spec_json(
    bytes: &[u8],
    limits: PipelineDeserializeLimits,
) -> Result<seaglass_kernel::pipeline::PipelineSpec, PipelineFormatError> {
    validate_pipeline_payload_bytes(bytes, limits)?;
    let text = std::str::from_utf8(bytes).map_err(|error| {
        PipelineFormatError::DataLoading(format!("JSON content is not valid UTF-8: {error}"))
    })?;
    deserialize_pipeline_spec_json_str_with_limits(text, limits)
}

pub fn deserialize_pipeline_spec_json_str(
    text: &str,
) -> Result<seaglass_kernel::pipeline::PipelineSpec, PipelineFormatError> {
    deserialize_pipeline_spec_json_str_with_limits(text, PipelineDeserializeLimits::default())
}

pub fn deserialize_pipeline_spec_json_str_with_limits(
    text: &str,
    limits: PipelineDeserializeLimits,
) -> Result<seaglass_kernel::pipeline::PipelineSpec, PipelineFormatError> {
    validate_pipeline_text_complexity(text, limits)?;
    parse_pipeline_spec_json_str(text)
}

fn parse_pipeline_spec_json_str(
    text: &str,
) -> Result<seaglass_kernel::pipeline::PipelineSpec, PipelineFormatError> {
    serde_json::from_str(text).map_err(json_deserialization_error)
}

fn json_serialization_error(error: serde_json::Error) -> PipelineFormatError {
    PipelineFormatError::DataLoading(format!("{JSON_SERIALIZATION_FAILURE}: {error}"))
}

fn json_deserialization_error(error: serde_json::Error) -> PipelineFormatError {
    PipelineFormatError::DataLoading(format!("{JSON_DESERIALIZATION_FAILURE}: {error}"))
}

pub fn serialize_pipeline_spec_preserves(
    pipeline_spec: &seaglass_kernel::pipeline::PipelineSpec,
) -> Result<seaglass_preserves::CanonicalPreservesArtifact, PipelineFormatError> {
    seaglass_preserves::encode_preserves(
        pipeline_spec,
        preserves_pipeline_profile(),
        seaglass_preserves::PreservesLimits::standard(),
    )
    .map_err(preserves_pipeline_error)
}

pub fn deserialize_pipeline_spec_preserves(
    bytes: &[u8],
    syntax: seaglass_preserves::PreservesSyntax,
    limits: PipelineDeserializeLimits,
) -> Result<seaglass_kernel::pipeline::PipelineSpec, PipelineFormatError> {
    validate_pipeline_payload_bytes(bytes, limits)?;
    seaglass_preserves::decode_preserves(
        bytes,
        syntax,
        preserves_pipeline_profile(),
        preserves_limits(limits),
    )
    .map_err(preserves_pipeline_error)
}

const fn preserves_pipeline_profile() -> seaglass_preserves::PreservesProfile<'static> {
    seaglass_preserves::PreservesProfile {
        schema_version: PRESERVES_PIPELINE_SCHEMA_VERSION,
        kind: PRESERVES_PIPELINE_KIND,
    }
}

fn preserves_limits(limits: PipelineDeserializeLimits) -> seaglass_preserves::PreservesLimits {
    let standard = seaglass_preserves::PreservesLimits::standard();
    seaglass_preserves::PreservesLimits {
        max_input_bytes: limits.max_payload_bytes,
        max_output_bytes: limits.max_payload_bytes,
        max_depth: limits.max_text_nesting,
        max_collection_items: standard.max_collection_items,
        max_atom_bytes: standard.max_atom_bytes,
        max_values: limits.max_text_structural_tokens,
    }
}

fn preserves_pipeline_error(error: seaglass_preserves::PreservesError) -> PipelineFormatError {
    PipelineFormatError::DataLoading(format!("Preserves pipeline codec failed: {error}"))
}

// ---------------------------------------------------------------------------
