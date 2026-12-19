//! Daemon error types with axum IntoResponse conversion.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

/// Errors produced by daemon request handlers.
#[derive(Debug, thiserror::Error)]
pub enum DaemonError {
    #[error("No pipeline loaded")]
    NoPipeline,

    #[error("Unsupported content type: {0}")]
    UnsupportedContentType(String),

    #[error("Pipeline evaluation failed: {0}")]
    PipelineEvaluation(String),

    #[error("Data parsing failed: {0}")]
    DataParsing(String),

    #[error("Pipeline execution failed: {0}")]
    Execution(String),

    #[error("Serialization failed: {0}")]
    Serialization(String),

    #[error("Request body too large (max {max_bytes} bytes)")]
    BodyTooLarge { max_bytes: usize },

    #[error("Forbidden: {0}")]
    Forbidden(String),

    #[error("Process-port configuration failed: {0}")]
    ProcessPortConfig(String),
}

impl IntoResponse for DaemonError {
    fn into_response(self) -> Response {
        let status = match &self {
            DaemonError::NoPipeline => StatusCode::BAD_REQUEST,
            DaemonError::UnsupportedContentType(_) => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            DaemonError::PipelineEvaluation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            DaemonError::DataParsing(_) => StatusCode::UNPROCESSABLE_ENTITY,
            DaemonError::Execution(_) => StatusCode::UNPROCESSABLE_ENTITY,
            DaemonError::Serialization(_) => StatusCode::INTERNAL_SERVER_ERROR,
            DaemonError::BodyTooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,
            DaemonError::Forbidden(_) => StatusCode::FORBIDDEN,
            DaemonError::ProcessPortConfig(_) => StatusCode::UNPROCESSABLE_ENTITY,
        };

        let body = serde_json::json!({
            "error": self.to_string(),
        });

        (status, axum::Json(body)).into_response()
    }
}
