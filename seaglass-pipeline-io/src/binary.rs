//! Automerge-backed `.sg` pipeline document codec adapter.

use crate::interchange::PipelineDocumentCodec;

/// Bytes of the content digest used as the Automerge actor id.
const ACTOR_ID_BYTES: usize = 16;

/// Compatibility adapter for the current Automerge `.sg` document format.
#[derive(Debug, Default, Clone, Copy)]
pub struct AutomergePipelineDocumentCodec;

impl PipelineDocumentCodec for AutomergePipelineDocumentCodec {
    fn encode(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Result<Vec<u8>, crate::interchange::PipelineFormatError> {
        // Derive the Automerge actor from the durable pipeline content so converting
        // the same pipeline twice yields identical bytes. Distinct pipelines get
        // distinct actors, so later merges cannot mis-attribute operations.
        let behavior = crate::interchange::serialize_pipeline_spec_json(&pipeline.durable_spec())
            .map_err(|error| {
                crate::interchange::PipelineFormatError::DataLoading(format!(
                    "Failed to serialize pipeline identity: {error}"
                ))
            })?;
        let digest = blake3::hash(&behavior);
        let mut document =
            seaglass_document::project::ProjectDocument::try_from_pipeline_with_actor(
                pipeline,
                &digest.as_bytes()[..ACTOR_ID_BYTES],
            )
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
    use super::{
        decode_project_pipeline, AutomergePipelineDocumentCodec, ProjectPipelineDecodeError,
    };
    use crate::interchange::{PipelineDocumentCodec, PipelineFormatError};

    #[test]
    fn project_pipeline_decode_retains_materialized_nodes() {
        let pipeline = seaglass_types::pipeline::Pipeline::with_nodes(vec![
            seaglass_types::pipeline::Node::new(
                "source".try_into().expect("valid fixture ID"),
                "Source",
            ),
        ]);
        let mut document = seaglass_document::project::ProjectDocument::try_from_pipeline(&pipeline)
            .expect("create project document");
        let bytes = document.save();

        let decoded = decode_project_pipeline(&bytes).expect("decode project pipeline");

        assert_eq!(decoded.pipeline[0].id, "source");
    }

    #[test]
    fn codec_rejects_pipeline_with_unavailable_source_port_before_writing_bytes() {
        use seaglass_types::pipeline::{InputSource, Node, Pipeline};

        let source = Node::new(("source").try_into().expect("valid fixture ID"), "Source");
        let mut target = Node::new(("target").try_into().expect("valid fixture ID"), "Target");
        target.input_source = InputSource::NodeUnmatched(
            ("source".to_string()).try_into().expect("valid fixture ID"),
        );
        let pipeline = Pipeline::with_nodes(vec![source, target]);

        let error = AutomergePipelineDocumentCodec
            .encode(&pipeline)
            .expect_err("unmatched output does not exist");
        assert!(matches!(
            error,
            PipelineFormatError::DataLoading(message)
                if message.contains("source") && message.contains("unmatched")
        ));
    }

    #[test]
    fn codec_preserves_join_and_unmatched_references_to_real_source_ports() {
        use seaglass_types::pipeline::{InputSource, Node, Pipeline, Transformation};

        let mut split = Node::new(
            ("node_split").try_into().expect("valid fixture ID"),
            "Split",
        );
        split
            .transformations
            .push(Transformation::new("ConditionalSplit", "", "Split rows"));
        let reserved = Node::new(
            ("original").try_into().expect("valid fixture ID"),
            "Reserved source",
        );
        let mut joined = Node::new(("node_join").try_into().expect("valid fixture ID"), "Join");
        joined.input_source = InputSource::Node(
            ("original".to_string())
                .try_into()
                .expect("valid fixture ID"),
        );
        joined.join_source = Some(InputSource::NodeUnmatched(
            ("node_split".to_string())
                .try_into()
                .expect("valid fixture ID"),
        ));
        joined
            .transformations
            .push(Transformation::new("Join", "", "Join rows"));
        let pipeline = Pipeline::with_nodes(vec![split, reserved, joined]);

        let bytes = AutomergePipelineDocumentCodec
            .encode(&pipeline)
            .expect("valid joined split pipeline should encode");
        let restored = AutomergePipelineDocumentCodec
            .decode(
                &bytes,
                crate::interchange::PipelineDocumentCodecLimits::default(),
            )
            .expect("saved joined split pipeline should decode");
        let joined = &restored.pipeline[2];
        assert_eq!(
            joined.input_source,
            InputSource::Node("original".try_into().expect("valid fixture ID"))
        );
        assert_eq!(
            joined.join_source,
            Some(InputSource::NodeUnmatched(
                "node_split".try_into().expect("valid fixture ID")
            ))
        );
        assert_eq!(
            seaglass_types::pipeline::editor_graph::EditorGraph::try_from_pipeline(&restored)
                .expect("restored references must still describe executable graph")
                .edge_count(),
            2
        );
    }

    #[test]
    fn project_pipeline_decode_distinguishes_document_load_failure() {
        let error = decode_project_pipeline(b"not an Automerge document")
            .expect_err("malformed document must be rejected before materialization");

        assert!(matches!(error, ProjectPipelineDecodeError::Load(_)));
    }
}
