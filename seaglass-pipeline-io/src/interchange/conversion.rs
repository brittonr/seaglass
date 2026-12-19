// Serialization
// ---------------------------------------------------------------------------

/// Serialize a mutable `Pipeline` through the format compatibility API.
///
/// The JSON branch projects to `PipelineSpec` before serialization. Nickel and
/// `.sg` remain mutable compatibility codecs until their durable-spec slices are
/// migrated.
pub fn serialize_pipeline(
    pipeline: &seaglass_types::pipeline::Pipeline,
    format: PipelineFormat,
) -> Result<Vec<u8>, PipelineFormatError> {
    serialize_pipeline_with_codecs(pipeline, format, default_pipeline_codecs())
}

pub fn serialize_pipeline_with_document_codec<C: PipelineDocumentCodec>(
    pipeline: &seaglass_types::pipeline::Pipeline,
    format: PipelineFormat,
    document_codec: &C,
) -> Result<Vec<u8>, PipelineFormatError> {
    serialize_pipeline_with_codecs(
        pipeline,
        format,
        codecs_with_document_and_default_nickel(document_codec),
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new durable formats must fail compilation until their serialization route is defined"
    )
)]
pub fn serialize_pipeline_with_codecs(
    pipeline: &seaglass_types::pipeline::Pipeline,
    format: PipelineFormat,
    codecs: PipelineCodecSet<'_>,
) -> Result<Vec<u8>, PipelineFormatError> {
    match format {
        PipelineFormat::Nickel => {
            codecs.nickel_codec()?.encode(pipeline).map(|s| s.into_bytes())
        }
        PipelineFormat::Json => serialize_pipeline_spec_json(&pipeline.durable_spec()),
        PipelineFormat::SeaglassBinary => codecs.document_codec()?.encode(pipeline),
        PipelineFormat::PreservesText => {
            serialize_pipeline_spec_preserves(&pipeline.durable_spec())
                .map(|artifact| artifact.text_projection.into_bytes())
        }
        PipelineFormat::PreservesBinary => {
            serialize_pipeline_spec_preserves(&pipeline.durable_spec())
                .map(|artifact| artifact.packed_bytes)
        }
    }
}

// ---------------------------------------------------------------------------
// Deserialization
// ---------------------------------------------------------------------------

/// Deserialize through the mutable `Pipeline` compatibility API.
///
/// The JSON branch parses a durable `PipelineSpec` first, then reconstructs the
/// mutable wrapper. Nickel and `.sg` retain their existing compatibility codecs.
pub fn deserialize_pipeline(
    bytes: &[u8],
    format: PipelineFormat,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError> {
    deserialize_pipeline_with_limits(bytes, format, PipelineDeserializeLimits::default())
}

pub fn deserialize_pipeline_with_limits(
    bytes: &[u8],
    format: PipelineFormat,
    limits: PipelineDeserializeLimits,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError> {
    deserialize_pipeline_with_limits_and_codecs(bytes, format, limits, default_pipeline_codecs())
}

pub fn deserialize_pipeline_with_limits_and_document_codec<C: PipelineDocumentCodec>(
    bytes: &[u8],
    format: PipelineFormat,
    limits: PipelineDeserializeLimits,
    document_codec: &C,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError> {
    deserialize_pipeline_with_limits_and_codecs(
        bytes,
        format,
        limits,
        codecs_with_document_and_default_nickel(document_codec),
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new durable formats must fail compilation until their byte deserialization route is defined"
    )
)]
pub fn deserialize_pipeline_with_limits_and_codecs(
    bytes: &[u8],
    format: PipelineFormat,
    limits: PipelineDeserializeLimits,
    codecs: PipelineCodecSet<'_>,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError> {
    debug_assert!(limits.max_payload_bytes > 0);
    debug_assert!(limits.max_text_nesting > 0);
    validate_pipeline_payload_bytes(bytes, limits)?;

    match format {
        PipelineFormat::Nickel => {
            let text = std::str::from_utf8(bytes).map_err(|e| {
                PipelineFormatError::DataLoading(format!("Nickel content is not valid UTF-8: {e}"))
            })?;
            deserialize_pipeline_str_with_limits_and_nickel_codec(
                text,
                format,
                limits,
                codecs.nickel_codec()?,
            )
        }
        PipelineFormat::Json => {
            let text = std::str::from_utf8(bytes).map_err(|e| {
                PipelineFormatError::DataLoading(format!("JSON content is not valid UTF-8: {e}"))
            })?;
            deserialize_pipeline_str_with_limits(text, format, limits)
        }
        PipelineFormat::SeaglassBinary => codecs.document_codec()?.decode(bytes, limits.document_codec),
        PipelineFormat::PreservesText => deserialize_pipeline_spec_preserves(
            bytes,
            seaglass_preserves::PreservesSyntax::Text,
            limits,
        )
        .and_then(|spec| {
            seaglass_types::pipeline::Pipeline::from_durable_spec(&spec)
                .map_err(PipelineFormatError::from)
        }),
        PipelineFormat::PreservesBinary => deserialize_pipeline_spec_preserves(
            bytes,
            seaglass_preserves::PreservesSyntax::Packed,
            limits,
        )
        .and_then(|spec| {
            seaglass_types::pipeline::Pipeline::from_durable_spec(&spec)
                .map_err(PipelineFormatError::from)
        }),
}
}

/// Deserialize text through the mutable `Pipeline` compatibility API.
///
/// JSON text is parsed as a durable `PipelineSpec` before mutable wrapper
/// reconstruction.
pub fn deserialize_pipeline_str(
    text: &str,
    format: PipelineFormat,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError> {
    deserialize_pipeline_str_with_limits(text, format, PipelineDeserializeLimits::default())
}

pub fn deserialize_pipeline_str_with_limits(
    text: &str,
    format: PipelineFormat,
    limits: PipelineDeserializeLimits,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError> {
    deserialize_pipeline_str_with_limits_and_codecs(text, format, limits, default_pipeline_codecs())
}

pub fn deserialize_pipeline_str_with_limits_and_nickel_codec(
    text: &str,
    format: PipelineFormat,
    limits: PipelineDeserializeLimits,
    nickel_codec: &dyn PipelineNickelCodec,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError> {
    deserialize_pipeline_str_with_limits_and_codecs(
        text,
        format,
        limits,
        PipelineCodecSet::with_nickel_codec(nickel_codec),
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new durable formats must fail compilation until their text deserialization route is defined"
    )
)]
pub fn deserialize_pipeline_str_with_limits_and_codecs(
    text: &str,
    format: PipelineFormat,
    limits: PipelineDeserializeLimits,
    codecs: PipelineCodecSet<'_>,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError> {
    debug_assert!(
        !format.is_binary(),
        "deserialize_pipeline_str called with binary format {:?}",
        format
    );

    validate_pipeline_text_complexity(text, limits)?;

    match format {
        PipelineFormat::Nickel => codecs.nickel_codec()?.decode(text),
        PipelineFormat::Json => {
            let spec = parse_pipeline_spec_json_str(text)?;
            seaglass_types::pipeline::Pipeline::from_durable_spec(&spec)
                .map_err(PipelineFormatError::from)
        }
        PipelineFormat::PreservesText => deserialize_pipeline_spec_preserves(
            text.as_bytes(),
            seaglass_preserves::PreservesSyntax::Text,
            limits,
        )
        .and_then(|spec| {
            seaglass_types::pipeline::Pipeline::from_durable_spec(&spec)
                .map_err(PipelineFormatError::from)
        }),
        PipelineFormat::SeaglassBinary | PipelineFormat::PreservesBinary => {
            Err(PipelineFormatError::DataLoading(format!(
                "{} is a binary format — use deserialize_pipeline(bytes, ..) instead",
                format.display_name()
            )))
        }
    }
}
