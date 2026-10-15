//! Pipeline format re-exports.
//!
//! Canonical definitions live in `seaglass_pipeline_io::pipeline_format`.
//! This module re-exports everything for existing internal consumers.

use super::ExecutorError;
use seaglass_types::pipeline::Pipeline;

pub use seaglass_pipeline_io::pipeline_format::{
    deserialize_pipeline as deserialize_pipeline_pipeline_io,
    deserialize_pipeline_str as deserialize_pipeline_str_pipeline_io, nickel_to_pipeline,
    pipeline_to_nickel, pipeline_to_nickel_styled,
    serialize_pipeline as serialize_pipeline_pipeline_io, PipelineFormat, PipelineFormatError,
    ALL_FORMATS,
};

// ---------------------------------------------------------------------------
// ExecutorError-returning wrappers for internal pipeline consumers
// ---------------------------------------------------------------------------

pub fn serialize_pipeline(
    pipeline: &Pipeline,
    format: PipelineFormat,
) -> Result<Vec<u8>, ExecutorError> {
    serialize_pipeline_pipeline_io(pipeline, format)
        .map_err(|e| ExecutorError::DataLoading(e.to_string()))
}

pub fn deserialize_pipeline(
    bytes: &[u8],
    format: PipelineFormat,
) -> Result<Pipeline, ExecutorError> {
    deserialize_pipeline_pipeline_io(bytes, format)
        .map_err(|e| ExecutorError::DataLoading(e.to_string()))
}

pub fn deserialize_pipeline_str(
    text: &str,
    format: PipelineFormat,
) -> Result<Pipeline, ExecutorError> {
    deserialize_pipeline_str_pipeline_io(text, format)
        .map_err(|e| ExecutorError::DataLoading(e.to_string()))
}
