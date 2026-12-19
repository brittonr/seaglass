//! Typed agent-RPC and MCP-bridge wire envelopes for host-authorized process ports and preview.

/// MCP tool name for attaching host-authorized process-port configs.
pub const TOOL_PROCESS_PORTS_ATTACH: &str = "seaglass_process_ports_attach";
/// MCP tool name for detaching currently attached process-port workers.
pub const TOOL_PROCESS_PORTS_DETACH: &str = "seaglass_process_ports_detach";
/// MCP tool name for listing attached provider manifests, endpoints, capabilities, and schemas.
pub const TOOL_PROCESS_PORTS_LIST: &str = "seaglass_process_ports_list";
/// MCP tool name for discovering host-authorized process-port descriptors and live attestation status.
pub const TOOL_PROCESS_PORTS_DISCOVER: &str = "seaglass_process_ports_discover";
/// MCP tool name for atomically reloading currently attached host-authorized process-port configs.
pub const TOOL_PROCESS_PORTS_RELOAD: &str = "seaglass_process_ports_reload";
/// MCP tool name for evaluating a live preview with cell-pinned redacted diagnostics.
pub const TOOL_EVALUATE_LIVE_PREVIEW: &str = "seaglass_evaluate_live_preview";

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

/// Request payload for attaching host-authorized process-port config files.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AttachSessionRequest {
    #[serde(default = "default_empty_vec")]
    pub config_paths: Vec<String>,
}

/// Daemon process-port RPC call variants carried on the agent-RPC framing stream.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum DaemonSessionRpcCall {
    ProcessPortsAttach(AttachSessionRequest),
    ProcessPortsDetach,
    ProcessPortsList,
    ProcessPortsDiscover,
    ProcessPortsReload,
    EvaluateLivePreview(super::third::LivePreviewRequest),
    ProfileSchema(crate::workbench::SchemaProfileRequest),
    SynthesizePipeline(crate::workbench::SynthesizePipelineRequest),
    DiffTables(crate::workbench::TableDiffRequest),
}

/// Typed request envelope for daemon process-port and live-preview RPC calls.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DaemonSessionRpcRequest {
    pub request_id: String,
    pub protocol_version: u32,
    pub call: DaemonSessionRpcCall,
}

impl DaemonSessionRpcRequest {
    /// Construct a new protocol-versioned daemon process-port RPC request.
    pub fn new(request_id: impl Into<String>, call: DaemonSessionRpcCall) -> Self {
        Self {
            request_id: request_id.into(),
            protocol_version: seaglass_agent_session::native_wire_owner::AGENT_RPC_PROTOCOL_VERSION,
            call,
        }
    }
}

/// Typed success payload returned by daemon process-port RPC handlers.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum DaemonSessionRpcSuccess {
    ProviderCatalog(super::first::ProviderCatalogResponse),
    Detached(super::first::DetachSessionResponse),
    DiscoveredPorts(super::discover::DiscoverProcessPortsResponse),
    ReloadedPorts(super::discover::ReloadProcessPortsResponse),
    LivePreview(super::third::LivePreviewResponse),
    SchemaProfile(crate::workbench::SchemaProfileResponse),
    SynthesizedPipeline(crate::workbench::SynthesizePipelineResponse),
    TableDiff(crate::workbench::TableDiffResponse),
}

/// Success or error outcome for a daemon process-port RPC reply.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DaemonSessionRpcOutcome {
    Ok {
        result: Box<DaemonSessionRpcSuccess>,
    },
    Error {
        error: seaglass_agent_session::model_owner::AgentError,
    },
}

/// Typed reply envelope returned by daemon process-port RPC handlers.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DaemonSessionRpcReply {
    pub request_id: String,
    pub protocol_version: u32,
    pub outcome: DaemonSessionRpcOutcome,
}

impl DaemonSessionRpcReply {
    fn ok(request_id: String, result: DaemonSessionRpcSuccess) -> Self {
        Self {
            request_id,
            protocol_version: seaglass_agent_session::native_wire_owner::AGENT_RPC_PROTOCOL_VERSION,
            outcome: DaemonSessionRpcOutcome::Ok {
                result: Box::new(result),
            },
        }
    }

    fn err(request_id: String, error: seaglass_agent_session::model_owner::AgentError) -> Self {
        Self {
            request_id,
            protocol_version: seaglass_agent_session::native_wire_owner::AGENT_RPC_PROTOCOL_VERSION,
            outcome: DaemonSessionRpcOutcome::Error { error },
        }
    }
}

/// Inspect a raw JSON RPC frame and decode it if it targets a daemon process-port method.
pub fn try_decode_process_port_rpc_request(
    bytes: &[u8],
) -> Option<Result<DaemonSessionRpcRequest, seaglass_agent_session::model_owner::AgentError>> {
    debug_assert_ne!(TOOL_PROCESS_PORTS_ATTACH, "");
    debug_assert_ne!(TOOL_EVALUATE_LIVE_PREVIEW, "");
    let raw: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let method = raw.get("call")?.get("method")?.as_str()?;
    let is_port_method = matches!(
        method,
        "process_ports_attach"
            | "process_ports_detach"
            | "process_ports_list"
            | "process_ports_discover"
            | "process_ports_reload"
            | "evaluate_live_preview"
            | "profile_schema"
            | "synthesize_pipeline"
            | "diff_tables"
    );
    if !is_port_method {
        return None;
    }
    Some(serde_json::from_value(raw).map_err(|error| {
        seaglass_agent_session::model_owner::AgentError {
            kind: seaglass_agent_session::model_owner::AgentErrorKind::Serialization,
            message: format!("invalid process-port RPC request JSON: {error}"),
            path: None,
            entity: None,
            retryable: false,
        }
    }))
}

/// Execute a decoded daemon process-port RPC request against shared daemon state.
pub async fn handle_process_port_rpc(
    state: std::sync::Arc<crate::state::AppState>,
    request: DaemonSessionRpcRequest,
) -> DaemonSessionRpcReply {
    let request_id = request.request_id.clone();
    if request.request_id.trim().is_empty() {
        return DaemonSessionRpcReply::err(
            request_id,
            seaglass_agent_session::model_owner::AgentError::validation(
                "request_id must not be empty",
                Some("request_id"),
            ),
        );
    }
    let expected_version = seaglass_agent_session::native_wire_owner::AGENT_RPC_PROTOCOL_VERSION;
    if request.protocol_version != expected_version {
        return DaemonSessionRpcReply::err(
            request_id,
            seaglass_agent_session::model_owner::AgentError::validation(
                format!(
                    "unsupported protocol_version {} (expected {expected_version})",
                    request.protocol_version
                ),
                Some("protocol_version"),
            ),
        );
    }
    debug_assert_ne!(request_id.trim(), "");
    debug_assert_eq!(request.protocol_version, expected_version);
    match dispatch_session_call(&state, request.call).await {
        Ok(result) => DaemonSessionRpcReply::ok(request_id, result),
        Err(error) => DaemonSessionRpcReply::err(request_id, error),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every daemon process-port RPC call must fail compilation until dispatched"
    )
)]
async fn dispatch_session_call(
    state: &std::sync::Arc<crate::state::AppState>,
    call: DaemonSessionRpcCall,
) -> Result<DaemonSessionRpcSuccess, seaglass_agent_session::model_owner::AgentError> {
    match call {
        DaemonSessionRpcCall::ProcessPortsAttach(payload) => {
            super::fourth::attach_session_service(state, payload)
                .await
                .map(DaemonSessionRpcSuccess::ProviderCatalog)
        }
        DaemonSessionRpcCall::ProcessPortsDetach => super::fourth::detach_session_service(state)
            .await
            .map(DaemonSessionRpcSuccess::Detached),
        DaemonSessionRpcCall::ProcessPortsList => Ok(DaemonSessionRpcSuccess::ProviderCatalog(
            super::fourth::list_session_service(state).await,
        )),
        DaemonSessionRpcCall::ProcessPortsDiscover => {
            super::discover::discover_session_service(state)
                .await
                .map(DaemonSessionRpcSuccess::DiscoveredPorts)
        }
        DaemonSessionRpcCall::ProcessPortsReload => super::discover::reload_session_service(state)
            .await
            .map(DaemonSessionRpcSuccess::ReloadedPorts),
        DaemonSessionRpcCall::EvaluateLivePreview(payload) => {
            super::fourth::evaluate_live_preview_service(state, payload)
                .await
                .map(DaemonSessionRpcSuccess::LivePreview)
        }
        DaemonSessionRpcCall::ProfileSchema(payload) => {
            crate::workbench::profile_schema_service(payload)
                .await
                .map(DaemonSessionRpcSuccess::SchemaProfile)
        }
        DaemonSessionRpcCall::SynthesizePipeline(payload) => {
            crate::workbench::synthesize_pipeline_service(payload)
                .await
                .map(DaemonSessionRpcSuccess::SynthesizedPipeline)
        }
        DaemonSessionRpcCall::DiffTables(payload) => crate::workbench::diff_tables_service(payload)
            .await
            .map(DaemonSessionRpcSuccess::TableDiff),
    }
}
