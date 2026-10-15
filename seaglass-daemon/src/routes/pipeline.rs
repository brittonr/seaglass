//! PUT /pipeline — load or replace the active pipeline.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::Json;

use crate::errors::DaemonError;
use crate::pipeline_source::{
    load_source_bytes, NickelPipelineEvaluator, PipelineLoadPlan, PipelineResponseFacts,
    PipelineSourceBytes, PipelineSourceError, PIPELINE_SOURCE_MAX_BYTES,
};
use crate::state::{AppState, LoadedPipeline};

/// Response after successfully loading a pipeline.
#[derive(serde::Serialize)]
pub struct PipelineResponse {
    pub node_count: u32,
    pub input_columns: Vec<String>,
    pub output_columns: Vec<String>,
}

impl From<PipelineResponseFacts> for PipelineResponse {
    fn from(facts: PipelineResponseFacts) -> Self {
        Self {
            node_count: facts.node_count,
            input_columns: facts.input_columns,
            output_columns: facts.output_columns,
        }
    }
}

fn source_error_to_daemon_error(error: PipelineSourceError) -> DaemonError {
    match error {
        PipelineSourceError::BodyTooLarge { max_bytes } => DaemonError::BodyTooLarge { max_bytes },
        PipelineSourceError::InvalidUtf8 { message } => {
            DaemonError::PipelineEvaluation(format!("invalid UTF-8: {message}"))
        }
        PipelineSourceError::Evaluation { message } => DaemonError::PipelineEvaluation(message),
        PipelineSourceError::NodeCountTooLarge { .. } => {
            DaemonError::PipelineEvaluation(error.to_string())
        }
    }
}

/// PUT /pipeline handler.
pub async fn pipeline_handler(
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Result<Json<PipelineResponse>, DaemonError> {
    let evaluator = NickelPipelineEvaluator;
    let request = PipelineSourceBytes::new(body.as_ref(), PIPELINE_SOURCE_MAX_BYTES);
    let load_plan = load_source_bytes(request, &evaluator).map_err(source_error_to_daemon_error)?;
    let PipelineLoadPlan {
        pipeline,
        source,
        metadata,
        response,
    } = load_plan;

    let mut guard = state.pipeline.write().await;
    *guard = Some(LoadedPipeline {
        pipeline,
        source,
        metadata,
    });

    Ok(Json(PipelineResponse::from(response)))
}
