//! Daemon pipeline source loading core.
//!
//! This module classifies pipeline source bytes, delegates source evaluation
//! through a narrow adapter, and derives stored metadata plus route response
//! facts without Axum, Tokio locks, filesystem access, network transports,
//! clocks, process state, or daemon-global mutation. HTTP handlers and startup
//! file loading remain the imperative shells that own request bodies,
//! filesystem reads, state locks, logging, and response wrapping.

use std::str;

use seaglass_types::pipeline::Pipeline;

use crate::state::PipelineMetadata;

const BYTES_PER_MEBIBYTE: usize = 1_024;

/// Maximum accepted HTTP pipeline source size.
pub const PIPELINE_SOURCE_MAX_BYTES: usize = BYTES_PER_MEBIBYTE * BYTES_PER_MEBIBYTE;

/// Explicit source byte request for daemon HTTP pipeline loading.
pub struct PipelineSourceBytes<'a> {
    bytes: &'a [u8],
    max_bytes: usize,
}

impl<'a> PipelineSourceBytes<'a> {
    /// Build a byte classification request from shell-owned facts.
    pub fn new(bytes: &'a [u8], max_bytes: usize) -> Self {
        debug_assert!(max_bytes > 0, "max pipeline bytes must be positive");
        Self { bytes, max_bytes }
    }
}

/// UTF-8 pipeline source accepted by the source classifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineSourceText {
    source: String,
}

impl PipelineSourceText {
    /// Build source text when the caller already owns validated UTF-8 text.
    pub fn new(source: String) -> Self {
        Self { source }
    }

    /// Borrow the accepted source text.
    pub fn as_str(&self) -> &str {
        &self.source
    }

    /// Consume the accepted source text.
    pub fn into_string(self) -> String {
        self.source
    }
}

/// Backend-neutral response facts for a successful pipeline load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineResponseFacts {
    pub node_count: u32,
    pub input_columns: Vec<String>,
    pub output_columns: Vec<String>,
}

/// Metadata and response facts derived from one loaded pipeline.
#[derive(Debug, Clone)]
pub struct PipelineMetadataPlan {
    pub metadata: PipelineMetadata,
    pub response: PipelineResponseFacts,
}

/// Complete pure load plan produced before the shell mutates daemon state.
pub struct PipelineLoadPlan {
    pub pipeline: Pipeline,
    pub source: String,
    pub metadata: PipelineMetadata,
    pub response: PipelineResponseFacts,
}

/// Errors produced by source classification, evaluation, or metadata planning.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PipelineSourceError {
    #[error("request body too large (max {max_bytes} bytes)")]
    BodyTooLarge { max_bytes: usize },

    #[error("invalid UTF-8: {message}")]
    InvalidUtf8 { message: String },

    #[error("pipeline evaluation failed: {message}")]
    Evaluation { message: String },

    #[error("pipeline node count {node_count} exceeds response limit {max_nodes}")]
    NodeCountTooLarge { node_count: usize, max_nodes: u32 },
}

/// Narrow adapter seam for concrete pipeline source evaluation.
pub trait PipelineEvaluator {
    fn evaluate_pipeline(&self, source: &str) -> Result<Pipeline, String>;
}

/// Concrete Nickel-backed evaluator used by daemon shells.
pub struct NickelPipelineEvaluator;

impl PipelineEvaluator for NickelPipelineEvaluator {
    fn evaluate_pipeline(&self, source: &str) -> Result<Pipeline, String> {
        seaglass_config_nickel::evaluate_pipeline_strict_str(source)
            .map_err(|error| error.to_string())
    }
}

/// Classify route-owned source bytes into accepted UTF-8 source text.
pub fn classify_source_bytes(
    request: PipelineSourceBytes<'_>,
) -> Result<PipelineSourceText, PipelineSourceError> {
    if request.bytes.len() > request.max_bytes {
        return Err(PipelineSourceError::BodyTooLarge {
            max_bytes: request.max_bytes,
        });
    }

    let source = str::from_utf8(request.bytes)
        .map_err(|error| PipelineSourceError::InvalidUtf8 {
            message: error.to_string(),
        })?
        .to_owned();

    Ok(PipelineSourceText::new(source))
}

/// Evaluate accepted source text and derive storage/response facts.
pub fn load_source_text<E>(
    source: PipelineSourceText,
    evaluator: &E,
) -> Result<PipelineLoadPlan, PipelineSourceError>
where
    E: PipelineEvaluator,
{
    let pipeline = evaluator
        .evaluate_pipeline(source.as_str())
        .map_err(|message| PipelineSourceError::Evaluation { message })?;
    let metadata_plan = plan_pipeline_metadata(&pipeline)?;

    Ok(PipelineLoadPlan {
        pipeline,
        source: source.into_string(),
        metadata: metadata_plan.metadata,
        response: metadata_plan.response,
    })
}

/// Classify source bytes, evaluate the accepted text, and plan load metadata.
pub fn load_source_bytes<E>(
    request: PipelineSourceBytes<'_>,
    evaluator: &E,
) -> Result<PipelineLoadPlan, PipelineSourceError>
where
    E: PipelineEvaluator,
{
    let source = classify_source_bytes(request)?;
    load_source_text(source, evaluator)
}

/// Derive stored metadata and route response facts through one helper.
pub fn plan_pipeline_metadata(
    pipeline: &Pipeline,
) -> Result<PipelineMetadataPlan, PipelineSourceError> {
    let node_count = u32::try_from(pipeline.pipeline.len()).map_err(|_error| {
        PipelineSourceError::NodeCountTooLarge {
            node_count: pipeline.pipeline.len(),
            max_nodes: u32::MAX,
        }
    })?;
    let input_columns = Vec::new();
    let output_columns = Vec::new();

    let metadata = PipelineMetadata {
        node_count,
        input_columns,
        output_columns,
    };
    let response = PipelineResponseFacts {
        node_count: metadata.node_count,
        input_columns: metadata.input_columns.clone(),
        output_columns: metadata.output_columns.clone(),
    };

    Ok(PipelineMetadataPlan { metadata, response })
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_types::pipeline::Node;

    const ACCEPTED_SOURCE: &str = "pipeline source";
    const INVALID_UTF8_BYTES: &[u8] = &[0xFF];
    const NODE_A_ID: &str = "node_a";
    const NODE_A_NAME: &str = "Node A";
    const NODE_B_ID: &str = "node_b";
    const NODE_B_NAME: &str = "Node B";
    const TEST_MAX_BYTES: usize = 64;
    const OVERSIZED_MAX_BYTES: usize = 4;
    const EXPECTED_ONE_NODE_COUNT: u32 = 1;
    const EXPECTED_TWO_NODE_COUNT: u32 = 2;

    struct FakeEvaluator {
        outcome: Result<Pipeline, String>,
    }

    impl PipelineEvaluator for FakeEvaluator {
        fn evaluate_pipeline(&self, _source: &str) -> Result<Pipeline, String> {
            self.outcome.clone()
        }
    }

    fn pipeline_with_nodes(nodes: &[(&str, &str)]) -> Pipeline {
        let mut pipeline = Pipeline::new();
        for (id, name) in nodes {
            pipeline.pipeline.push(Node::new(
                (*id).try_into().expect("valid fixture ID"),
                *name,
            ));
        }
        pipeline
    }

    fn one_node_pipeline() -> Pipeline {
        pipeline_with_nodes(&[(NODE_A_ID, NODE_A_NAME)])
    }

    fn two_node_pipeline() -> Pipeline {
        pipeline_with_nodes(&[(NODE_A_ID, NODE_A_NAME), (NODE_B_ID, NODE_B_NAME)])
    }

    fn accepted_request(source: &str) -> PipelineSourceBytes<'_> {
        PipelineSourceBytes::new(source.as_bytes(), TEST_MAX_BYTES)
    }

    #[test]
    fn source_bytes_within_limit_classify_to_utf8_text() {
        let text = classify_source_bytes(accepted_request(ACCEPTED_SOURCE))
            .expect("valid source bytes classify");

        assert_eq!(text.as_str(), ACCEPTED_SOURCE);
    }

    #[test]
    fn oversized_source_bytes_are_rejected_before_utf8_decode() {
        let request = PipelineSourceBytes::new(ACCEPTED_SOURCE.as_bytes(), OVERSIZED_MAX_BYTES);
        let error = classify_source_bytes(request).expect_err("oversized body is rejected");

        assert_eq!(
            error,
            PipelineSourceError::BodyTooLarge {
                max_bytes: OVERSIZED_MAX_BYTES,
            }
        );
    }

    #[test]
    fn invalid_utf8_bytes_are_rejected_explicitly() {
        let request = PipelineSourceBytes::new(INVALID_UTF8_BYTES, TEST_MAX_BYTES);
        let error = classify_source_bytes(request).expect_err("invalid UTF-8 is rejected");

        assert!(matches!(error, PipelineSourceError::InvalidUtf8 { .. }));
        assert!(error.to_string().contains("invalid UTF-8"));
    }

    #[test]
    fn fake_evaluator_success_builds_load_plan() {
        let evaluator = FakeEvaluator {
            outcome: Ok(one_node_pipeline()),
        };
        let plan = load_source_bytes(accepted_request(ACCEPTED_SOURCE), &evaluator)
            .expect("fake evaluator succeeds");

        assert_eq!(plan.source, ACCEPTED_SOURCE);
        assert_eq!(plan.metadata.node_count, EXPECTED_ONE_NODE_COUNT);
        assert_eq!(plan.response.node_count, EXPECTED_ONE_NODE_COUNT);
        assert_eq!(plan.metadata.input_columns.len(), 0);
        assert_eq!(plan.response.output_columns.len(), 0);
    }

    #[test]
    fn fake_evaluator_failure_returns_typed_evaluation_error() {
        let evaluator = FakeEvaluator {
            outcome: Err("malformed source".to_string()),
        };
        let error = match load_source_bytes(accepted_request(ACCEPTED_SOURCE), &evaluator) {
            Ok(_) => {
                assert!(false, "fake evaluator failure should be surfaced");
                std::process::abort();
            }
            Err(error) => error,
        };

        assert_eq!(
            error,
            PipelineSourceError::Evaluation {
                message: "malformed source".to_string(),
            }
        );
    }

    #[test]
    fn metadata_and_response_facts_share_node_count_and_columns() {
        let metadata_plan = plan_pipeline_metadata(&two_node_pipeline())
            .expect("representative pipeline metadata plans");

        assert_eq!(metadata_plan.metadata.node_count, EXPECTED_TWO_NODE_COUNT);
        assert_eq!(metadata_plan.response.node_count, EXPECTED_TWO_NODE_COUNT);
        assert_eq!(
            metadata_plan.response.input_columns,
            metadata_plan.metadata.input_columns
        );
        assert_eq!(
            metadata_plan.response.output_columns,
            metadata_plan.metadata.output_columns
        );
    }
}
