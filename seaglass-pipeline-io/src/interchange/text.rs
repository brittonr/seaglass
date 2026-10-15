// ---------------------------------------------------------------------------
// Format-specific helpers
// ---------------------------------------------------------------------------

pub fn pipeline_to_nickel(
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> Result<String, PipelineFormatError> {
    pipeline_to_nickel_with_codec(
        pipeline,
        default_nickel_codec().ok_or_else(missing_nickel_codec_error)?,
    )
}

pub fn pipeline_to_nickel_with_codec(
    pipeline: &seaglass_types::pipeline::Pipeline,
    nickel_codec: &dyn PipelineNickelCodec,
) -> Result<String, PipelineFormatError> {
    nickel_codec.encode(pipeline)
}

pub fn pipeline_to_nickel_styled(
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> Result<String, PipelineFormatError> {
    pipeline_to_nickel_styled_with_codec(
        pipeline,
        default_nickel_codec().ok_or_else(missing_nickel_codec_error)?,
    )
}

pub fn pipeline_to_nickel_styled_with_codec(
    pipeline: &seaglass_types::pipeline::Pipeline,
    nickel_codec: &dyn PipelineNickelCodec,
) -> Result<String, PipelineFormatError> {
    nickel_codec.encode_styled(pipeline)
}

pub fn nickel_to_pipeline(
    ncl_str: &str,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError> {
    nickel_to_pipeline_with_codec(
        ncl_str,
        default_nickel_codec().ok_or_else(missing_nickel_codec_error)?,
    )
}

pub fn nickel_to_pipeline_with_codec(
    text: &str,
    nickel_codec: &dyn PipelineNickelCodec,
) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError> {
    nickel_codec.decode(text)
}
