//! HTTP routes for host-authorized process-port lifecycle, catalog listing, and live preview.

/// `GET /process-ports` — list attached provider manifests, endpoints, capabilities, and columns.
pub async fn list_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
) -> axum::Json<crate::ports::ProviderCatalogResponse> {
    axum::Json(crate::ports::list_session_service(&state).await)
}

/// `POST /process-ports/attach` — attach host-authorized process-port config paths.
pub async fn attach_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
    axum::Json(request): axum::Json<crate::ports::AttachSessionRequest>,
) -> Result<axum::Json<crate::ports::ProviderCatalogResponse>, crate::errors::DaemonError> {
    let catalog = crate::ports::attach_session_service(&state, request)
        .await
        .map_err(agent_error_to_daemon)?;
    Ok(axum::Json(catalog))
}

/// `DELETE /process-ports` and `POST /process-ports/detach` — detach active process ports.
pub async fn detach_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
) -> Result<axum::Json<crate::ports::DetachSessionResponse>, crate::errors::DaemonError> {
    let detached = crate::ports::detach_session_service(&state)
        .await
        .map_err(agent_error_to_daemon)?;
    Ok(axum::Json(detached))
}

/// `GET /process-ports/discover` — discover host-authorized descriptors and live attestation status.
pub async fn discover_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
) -> Result<axum::Json<crate::ports::DiscoverProcessPortsResponse>, crate::errors::DaemonError> {
    let discovered = crate::ports::discover_session_service(&state)
        .await
        .map_err(agent_error_to_daemon)?;
    Ok(axum::Json(discovered))
}

/// `POST /process-ports/reload` — atomically reload attached host-authorized process ports.
pub async fn reload_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
) -> Result<axum::Json<crate::ports::ReloadProcessPortsResponse>, crate::errors::DaemonError> {
    let reloaded = crate::ports::reload_session_service(&state)
        .await
        .map_err(agent_error_to_daemon)?;
    Ok(axum::Json(reloaded))
}

/// `POST /preview` — run live preview returning bounded rows and cell-pinned redacted diagnostics.
pub async fn preview_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
    axum::Json(request): axum::Json<crate::ports::LivePreviewRequest>,
) -> Result<axum::Json<crate::ports::LivePreviewResponse>, crate::errors::DaemonError> {
    let response = crate::ports::evaluate_live_preview_service(&state, request)
        .await
        .map_err(agent_error_to_daemon)?;
    Ok(axum::Json(response))
}

pub(crate) fn agent_error_to_daemon(
    error: seaglass_agent_session::model_owner::AgentError,
) -> crate::errors::DaemonError {
    match error.kind {
        seaglass_agent_session::model_owner::AgentErrorKind::PermissionDenied => {
            crate::errors::DaemonError::Forbidden(error.message)
        }
        seaglass_agent_session::model_owner::AgentErrorKind::Validation => {
            map_validation_error(error.path.as_deref(), error.message)
        }
        seaglass_agent_session::model_owner::AgentErrorKind::Serialization => {
            crate::errors::DaemonError::DataParsing(error.message)
        }
        seaglass_agent_session::model_owner::AgentErrorKind::StaleState
        | seaglass_agent_session::model_owner::AgentErrorKind::Internal
        | seaglass_agent_session::model_owner::AgentErrorKind::UnsupportedOperation
        | seaglass_agent_session::model_owner::AgentErrorKind::Execution => {
            crate::errors::DaemonError::Execution(error.message)
        }
    }
}

pub(crate) fn map_validation_error(
    path: Option<&str>,
    message: String,
) -> crate::errors::DaemonError {
    if path == Some("config_paths") {
        return crate::errors::DaemonError::ProcessPortConfig(message);
    }
    if message.contains("no pipeline loaded") {
        return crate::errors::DaemonError::NoPipeline;
    }
    if path == Some("pipeline_source") {
        return crate::errors::DaemonError::PipelineEvaluation(message);
    }
    crate::errors::DaemonError::DataParsing(message)
}
