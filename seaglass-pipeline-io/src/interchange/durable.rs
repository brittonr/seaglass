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
    // A UTF-8 BOM is legal in a text file and common from Windows editors; serde_json
    // rejects it as the first JSON token, so strip exactly one before parsing.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // Track the path so an error names the object it is in (`pipeline[0].transformations[1]`),
    // not only a line and column.
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let spec = serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        let path = error.path().to_string();
        let located = json_deserialization_error(error.into_inner());
        match located {
            PipelineFormatError::DataLoading(message) if path != "." && !path.is_empty() => {
                PipelineFormatError::DataLoading(format!("{message} (in `{path}`)"))
            }
            other => other,
        }
    })?;
    deserializer.end().map_err(json_deserialization_error)?;
    validate_durable_pipeline_spec(spec)
}

fn validate_durable_pipeline_spec(
    spec: seaglass_kernel::pipeline::PipelineSpec,
) -> Result<seaglass_kernel::pipeline::PipelineSpec, PipelineFormatError> {
    seaglass_types::pipeline::Pipeline::validate_durable_spec(&spec)?;
    Ok(spec)
}

/// Keys of a JSON pipeline that the durable `PipelineSpec` does not read, as dotted paths
/// (`pipline`, `pipeline.0.transformation`, `pipeline.0.transformations.1.enable`).
///
/// The JSON loader ignores unknown keys outside `io` so older documents keep loading, which
/// also lets a misspelled key load as if it were absent. Shells report these paths so the
/// mistake is visible; this does not change what loads.
pub fn ignored_pipeline_json_keys(text: &str) -> Result<Vec<String>, PipelineFormatError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut ignored = Vec::new();
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let _spec: seaglass_kernel::pipeline::PipelineSpec =
        serde_ignored::deserialize(&mut deserializer, |path| ignored.push(path.to_string()))
            .map_err(json_deserialization_error)?;
    deserializer.end().map_err(json_deserialization_error)?;
    Ok(ignored)
}


fn json_serialization_error(error: serde_json::Error) -> PipelineFormatError {
    PipelineFormatError::DataLoading(format!("{JSON_SERIALIZATION_FAILURE}: {error}"))
}

fn json_deserialization_error(error: serde_json::Error) -> PipelineFormatError {
    let message = error.to_string();
    // Nickel pipelines order transformations and validations with `index`; the JSON form
    // of the same field is `order`, so a hand-written JSON pipeline often has the wrong name.
    let hint = if message.starts_with("missing field `order`") {
        "; JSON pipelines order each transformation and validation with `order` (the Nickel \
         field is `index`)"
    } else {
        ""
    };
    PipelineFormatError::DataLoading(format!("{JSON_DESERIALIZATION_FAILURE}: {message}{hint}"))
}

pub fn serialize_pipeline_spec_preserves(
    pipeline_spec: &seaglass_kernel::pipeline::PipelineSpec,
) -> Result<seaglass_preserves::CanonicalPreservesArtifact, PipelineFormatError> {
    let projection = serde_json::to_value(pipeline_spec).map_err(json_serialization_error)?;
    seaglass_preserves::encode_json_preserves(
        &projection,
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
    // Preserves text is a UTF-8 text file; ignore the same leading BOM as the JSON and
    // Nickel pipeline loaders. Packed Preserves is a binary encoding, so its bytes are
    // never reinterpreted this way.
    let bytes = if syntax == seaglass_preserves::PreservesSyntax::Text {
        bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)
    } else {
        bytes
    };
    validate_pipeline_payload_bytes(bytes, limits)?;
    let projection = seaglass_preserves::decode_json_preserves(
        bytes,
        syntax,
        preserves_pipeline_profile(),
        preserves_limits(limits),
    )
    .map_err(preserves_pipeline_error)?;
    let spec = serde_json::from_value(projection).map_err(json_deserialization_error)?;
    validate_durable_pipeline_spec(spec)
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
