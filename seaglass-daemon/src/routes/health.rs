//! GET /health — daemon status.

use std::sync::Arc;

use axum::extract::State;
use axum::Json;

use crate::state::AppState;

/// Health check response.
#[derive(serde::Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub node_id: String,
    pub uptime_secs: u64,
    #[serde(rename = "pipeline_loaded")]
    pub is_pipeline_loaded: bool,
    pub requests_processed: u64,
}

/// GET /health handler.
pub async fn health_handler(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    let is_pipeline_loaded = state.pipeline.read().await.is_some();

    Json(HealthResponse {
        status: "ok",
        node_id: state.node_id.clone(),
        uptime_secs: state.uptime_secs(),
        is_pipeline_loaded,
        requests_processed: state.request_count(),
    })
}
