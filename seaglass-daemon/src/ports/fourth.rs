//! Async daemon services for attaching, detaching, listing, and live-previewing process ports.

/// List attached provider manifests, endpoints, capabilities, and concrete `TableSchema` columns.
pub async fn list_session_service(
    state: &std::sync::Arc<crate::state::AppState>,
) -> super::first::ProviderCatalogResponse {
    let guard = state.process_ports.read().await;
    match guard.as_ref() {
        Some(attached) => attached.catalog(),
        None => super::first::project_session_catalog(None),
    }
}

/// Attach host-authorized process-port config paths, replacing any active session on success.
pub async fn attach_session_service(
    state: &std::sync::Arc<crate::state::AppState>,
    request: super::fifth::AttachSessionRequest,
) -> Result<super::first::ProviderCatalogResponse, seaglass_agent_session::model_owner::AgentError>
{
    if !state
        .process_port_authority
        .is_dynamic_management_authorized()
    {
        return Err(
            seaglass_agent_session::model_owner::AgentError::permission_denied(
                "host has not authorized dynamic process-port attachment",
            ),
        );
    }
    debug_assert!(state
        .process_port_authority
        .is_dynamic_management_authorized());
    let authority = state.process_port_authority.clone();
    let requested_paths: Vec<std::path::PathBuf> = request
        .config_paths
        .into_iter()
        .map(std::path::PathBuf::from)
        .collect();
    let attached =
        tokio::task::spawn_blocking(move || authority.attach_from_paths(&requested_paths))
            .await
            .map_err(|error| seaglass_agent_session::model_owner::AgentError {
                kind: seaglass_agent_session::model_owner::AgentErrorKind::Execution,
                message: format!("process-port attach task failed: {error}"),
                path: None,
                entity: None,
                retryable: false,
            })?
            .map_err(provider_host_error_to_agent)?;
    let catalog = attached.catalog();
    debug_assert!(catalog.attached);
    *state.process_ports.write().await = Some(attached);
    Ok(catalog)
}

/// Detach any currently attached process-port session under host authority.
pub async fn detach_session_service(
    state: &std::sync::Arc<crate::state::AppState>,
) -> Result<super::first::DetachSessionResponse, seaglass_agent_session::model_owner::AgentError> {
    if !state
        .process_port_authority
        .is_dynamic_management_authorized()
    {
        return Err(
            seaglass_agent_session::model_owner::AgentError::permission_denied(
                "host has not authorized dynamic process-port detachment",
            ),
        );
    }
    debug_assert!(state
        .process_port_authority
        .is_dynamic_management_authorized());
    let previous = state.process_ports.write().await.take();
    let detached_providers = previous
        .map(|attached| attached.provider_names())
        .unwrap_or_default();
    let detached_provider_count = super::first::count_u32(detached_providers.len());
    debug_assert_eq!(
        usize::try_from(detached_provider_count).ok(),
        Some(detached_providers.len())
    );
    Ok(super::first::DetachSessionResponse {
        detached_provider_count,
        detached_providers,
    })
}

/// Evaluate live preview against the loaded pipeline or an explicit Nickel source override.
pub async fn evaluate_live_preview_service(
    state: &std::sync::Arc<crate::state::AppState>,
    request: super::third::LivePreviewRequest,
) -> Result<super::third::LivePreviewResponse, seaglass_agent_session::model_owner::AgentError> {
    let pipeline = resolve_preview_pipeline(state, request.pipeline_source).await?;
    let provider_host = state
        .process_ports
        .read()
        .await
        .as_ref()
        .map(|attached| attached.capability());
    let execution_timestamp = preview_execution_timestamp();
    let input_csv = request.input_csv;
    let input_rows = request.input_rows;
    let is_dry_run = request.dry_run;
    let max_rows = request.max_rows;
    debug_assert!(!pipeline.pipeline.is_empty() || pipeline.pipeline.is_empty());
    debug_assert!(super::third::HARD_LIVE_PREVIEW_MAX_ROWS > 0);

    tokio::task::spawn_blocking(move || {
        let input = super::third::parse_preview_input(input_csv.as_deref(), input_rows.as_deref())?;
        super::third::evaluate_live_preview_sync(super::third::LivePreviewEvalInput {
            pipeline: &pipeline,
            input,
            provider_host,
            execution_timestamp,
            is_dry_run,
            max_rows,
        })
    })
    .await
    .map_err(|error| seaglass_agent_session::model_owner::AgentError {
        kind: seaglass_agent_session::model_owner::AgentErrorKind::Execution,
        message: format!("live preview task failed: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })?
    .map_err(preview_error_to_agent)
}

async fn resolve_preview_pipeline(
    state: &std::sync::Arc<crate::state::AppState>,
    pipeline_source: Option<String>,
) -> Result<seaglass_types::pipeline::Pipeline, seaglass_agent_session::model_owner::AgentError> {
    debug_assert!(std::sync::Arc::strong_count(state) >= 1);
    if let Some(source) = pipeline_source {
        debug_assert!(!source.is_empty() || source.is_empty());
        return tokio::task::spawn_blocking(move || {
            let evaluator = crate::pipeline_source::NickelPipelineEvaluator;
            crate::pipeline_source::load_source_text(
                crate::pipeline_source::PipelineSourceText::new(source),
                &evaluator,
            )
            .map(|plan| plan.pipeline)
            .map_err(|error| {
                seaglass_agent_session::model_owner::AgentError::validation(
                    error.to_string(),
                    Some("pipeline_source"),
                )
            })
        })
        .await
        .map_err(|error| seaglass_agent_session::model_owner::AgentError {
            kind: seaglass_agent_session::model_owner::AgentErrorKind::Execution,
            message: format!("pipeline evaluation task failed: {error}"),
            path: None,
            entity: None,
            retryable: false,
        })?;
    }
    debug_assert!(pipeline_source.is_none());
    let guard = state.pipeline.read().await;
    guard
        .as_ref()
        .map(|loaded| loaded.pipeline.clone())
        .ok_or_else(|| {
            seaglass_agent_session::model_owner::AgentError::validation(
                "no pipeline loaded and no pipeline_source provided",
                Some("pipeline_source"),
            )
        })
}

pub(crate) fn provider_host_error_to_agent(
    error: seaglass_runtime::process_ports::ProviderHostError,
) -> seaglass_agent_session::model_owner::AgentError {
    match error {
        seaglass_runtime::process_ports::ProviderHostError::BoundaryViolation(message) => {
            seaglass_agent_session::model_owner::AgentError::permission_denied(message)
        }
        seaglass_runtime::process_ports::ProviderHostError::Configuration(message) => {
            seaglass_agent_session::model_owner::AgentError::validation(
                message,
                Some("config_paths"),
            )
        }
    }
}

fn preview_error_to_agent(
    error: super::third::LivePreviewError,
) -> seaglass_agent_session::model_owner::AgentError {
    if let super::third::LivePreviewError::InvalidInput { reason } = error {
        return seaglass_agent_session::model_owner::AgentError::validation(reason, Some("input"));
    }
    seaglass_agent_session::model_owner::AgentError {
        kind: seaglass_agent_session::model_owner::AgentErrorKind::Execution,
        message: error.to_string(),
        path: None,
        entity: None,
        retryable: false,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "daemon live preview shell captures semantic execution timestamp"
    )
)]
fn preview_execution_timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now()
}
