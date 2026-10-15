//! Automerge-backed `.sg` pipeline document codec adapter.

use crate::interchange::PipelineDocumentCodec;

/// Compatibility adapter for the current Automerge `.sg` document format.
#[derive(Debug, Default, Clone, Copy)]
pub struct AutomergePipelineDocumentCodec;

impl PipelineDocumentCodec for AutomergePipelineDocumentCodec {
    fn encode(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Result<Vec<u8>, crate::interchange::PipelineFormatError> {
        let mut document = seaglass_document::project::ProjectDocument::try_from_pipeline(pipeline)
            .map_err(|error| {
                crate::interchange::PipelineFormatError::DataLoading(format!(
                    "Failed to create Automerge document: {error}"
                ))
            })?;
        Ok(document.save())
    }

    fn decode(
        &self,
        bytes: &[u8],
        limits: crate::interchange::PipelineDocumentCodecLimits,
    ) -> Result<seaglass_types::pipeline::Pipeline, crate::interchange::PipelineFormatError> {
        let mut document = seaglass_document::project::ProjectDocument::from_bytes_with_limits(
            bytes,
            automerge_limits(limits),
        )
        .map_err(|error| {
            crate::interchange::PipelineFormatError::DataLoading(format!(
                "Failed to load Automerge document: {error}"
            ))
        })?;
        let snapshot = document.materialize().map_err(|error| {
            crate::interchange::PipelineFormatError::DataLoading(format!(
                "Failed to materialize Automerge document: {error}"
            ))
        })?;
        let mut pipeline = snapshot.pipeline.clone();
        pipeline.force_rebuild_index();
        Ok(pipeline)
    }
}

/// The materialization phase is kept distinct so shells can report the failing
/// operation without parsing a flattened codec error message.
#[derive(Debug, thiserror::Error)]
pub enum ProjectPipelineDecodeError {
    #[error(transparent)]
    Load(seaglass_document::common::error::DocumentError),
    #[error(transparent)]
    Materialize(seaglass_document::common::error::DocumentError),
}

/// Decode the project document and its pipeline without discarding phase-specific errors.
pub fn decode_project_pipeline(
    bytes: &[u8],
) -> Result<seaglass_types::pipeline::Pipeline, ProjectPipelineDecodeError> {
    let document = seaglass_document::project::ProjectDocument::from_bytes(bytes)
        .map_err(ProjectPipelineDecodeError::Load)?;
    let snapshot = document
        .materialize_fresh()
        .map_err(ProjectPipelineDecodeError::Materialize)?;
    Ok(snapshot.pipeline)
}

const fn automerge_limits(
    limits: crate::interchange::PipelineDocumentCodecLimits,
) -> seaglass_document::common::persistence::DocumentLoadLimits {
    seaglass_document::common::persistence::DocumentLoadLimits {
        max_bytes: limits.max_bytes,
        max_heads: limits.max_heads,
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_project_pipeline, ProjectPipelineDecodeError};

    #[test]
    fn project_pipeline_decode_retains_materialized_nodes() {
        let pipeline = seaglass_types::pipeline::Pipeline::with_nodes(vec![
            seaglass_types::pipeline::Node::new("source", "Source"),
        ]);
        let mut document = seaglass_document::project::ProjectDocument::try_from_pipeline(&pipeline)
            .expect("create project document");
        let bytes = document.save();

        let decoded = decode_project_pipeline(&bytes).expect("decode project pipeline");

        assert_eq!(decoded.pipeline[0].id, "source");
    }

    #[test]
    fn project_pipeline_decode_distinguishes_document_load_failure() {
        let error = decode_project_pipeline(b"not an Automerge document")
            .expect_err("malformed document must be rejected before materialization");

        assert!(matches!(error, ProjectPipelineDecodeError::Load(_)));
    }
}
