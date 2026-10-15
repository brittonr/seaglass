//! Nickel pipeline codec adapter.

use crate::interchange::PipelineNickelCodec;

/// Compatibility adapter for the current Nickel pipeline evaluator and serializer.
#[derive(Debug, Default, Clone, Copy)]
pub struct NickelPipelineCodec;

impl PipelineNickelCodec for NickelPipelineCodec {
    fn encode(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Result<String, crate::interchange::PipelineFormatError> {
        seaglass_config_nickel::to_nickel(pipeline).map_err(|error| {
            crate::interchange::PipelineFormatError::DataLoading(format!(
                "Failed to serialize pipeline to Nickel: {error}"
            ))
        })
    }

    fn encode_styled(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Result<String, crate::interchange::PipelineFormatError> {
        seaglass_config_nickel::pipeline_to_nickel_with_stdlib(pipeline).map_err(|error| {
            crate::interchange::PipelineFormatError::DataLoading(format!(
                "Failed to serialize pipeline to Nickel: {error}"
            ))
        })
    }

    fn decode(
        &self,
        text: &str,
    ) -> Result<seaglass_types::pipeline::Pipeline, crate::interchange::PipelineFormatError> {
        seaglass_config_nickel::validate_nickel_source_depth(text).map_err(|error| {
            crate::interchange::PipelineFormatError::DataLoading(format!(
                "Nickel source depth preflight failed: {error}"
            ))
        })?;
        let mut pipeline: seaglass_types::pipeline::Pipeline =
            seaglass_config_nickel::evaluate_pipeline_str(text).map_err(|error| {
                crate::interchange::PipelineFormatError::DataLoading(format!(
                    "Failed to deserialize pipeline from Nickel: {error}"
                ))
            })?;
        pipeline.force_rebuild_index();
        Ok(pipeline)
    }
}
