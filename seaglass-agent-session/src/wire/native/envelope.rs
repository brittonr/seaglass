/// Suggested ALPN label for native Seaglass agent-session RPC over iroh streams.
pub const IROH_AGENT_RPC_ALPN: &str = "seaglass-agent-rpc/1";

/// Stable protocol version for the native agent-session RPC envelope.
pub const AGENT_RPC_PROTOCOL_VERSION: u32 = 1;

const RPC_REQUEST_PAYLOAD_PATH: &str = "request";

/// Request envelope carried by a native RPC transport.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentRpcRequest {
    pub request_id: String,
    pub protocol_version: u32,
    pub call: AgentRpcCall,
}

impl AgentRpcRequest {
    /// Parse a JSON request envelope and map codec failures to structured agent errors.
    pub fn from_json(payload: &str) -> crate::AgentResult<Self> {
        parse_rpc_request_json(payload)
    }

    /// Construct a versioned request envelope.
    pub fn new(request_id: impl Into<String>, call: AgentRpcCall) -> Self {
        Self {
            request_id: request_id.into(),
            protocol_version: AGENT_RPC_PROTOCOL_VERSION,
            call,
        }
    }

    /// Validate envelope fields before dispatch.
    pub fn validate(&self) -> crate::AgentResult<()> {
        if self.request_id.trim().is_empty() {
            return Err(crate::AgentError::validation(
                "agent RPC request_id must not be empty",
                Some("request_id"),
            ));
        }
        if self.protocol_version != AGENT_RPC_PROTOCOL_VERSION {
            return Err(crate::AgentError {
                kind: crate::AgentErrorKind::UnsupportedOperation,
                message: format!(
                    "unsupported agent RPC protocol version {}; expected {}",
                    self.protocol_version, AGENT_RPC_PROTOCOL_VERSION
                ),
                path: Some("protocol_version".to_string()),
                entity: None,
                retryable: false,
            });
        }
        Ok(())
    }
}

/// Parse a JSON request envelope and map codec failures to structured agent errors.
pub fn parse_rpc_request_json(payload: &str) -> crate::AgentResult<AgentRpcRequest> {
    let mut deserializer = serde_json::Deserializer::from_str(payload);
    serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        let field_path = rpc_artifact_query_field(error.path().to_string().as_str())
            .unwrap_or(RPC_REQUEST_PAYLOAD_PATH);
        rpc_request_parse_error(error.into_inner(), field_path)
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "path component iteration is not available through a stable const API"
    )
)]
fn rpc_artifact_query_field(path: &str) -> Option<&'static str> {
    match path.rsplit('.').next() {
        Some("row_limit") => Some("row_limit"),
        Some("byte_limit") => Some("byte_limit"),
        Some("cursor") => Some("cursor"),
        Some(_) | None => None,
    }
}

fn rpc_request_parse_error(error: serde_json::Error, path: &str) -> crate::AgentError {
    crate::AgentError {
        kind: crate::AgentErrorKind::Serialization,
        message: format!("invalid agent RPC request JSON: {error}"),
        path: Some(path.to_string()),
        entity: None,
        retryable: false,
    }
}

/// Semantic call set for native agent-session RPC transports.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum AgentRpcCall {
    Observe,
    ApplyCommand {
        command: crate::AgentCommand,
    },
    PreviewPatch {
        patch: crate::AgentPatch,
    },
    CommitPatch {
        patch_id: crate::AgentPatchId,
    },
    DiscardPatch {
        patch_id: crate::AgentPatchId,
    },
    RollbackTransaction {
        transaction_id: crate::AgentTransactionId,
    },
    RunValidation,
    RunPipeline,
    PlanRun {
        request: crate::AgentRunRequest,
    },
    StartRun {
        request: crate::AgentRunRequest,
    },
    GetArtifacts {
        handles: Vec<String>,
        #[serde(default)]
        mode: crate::AgentArtifactQueryMode,
        #[serde(default)]
        row_limit: Option<u32>,
        #[serde(default)]
        byte_limit: Option<u64>,
        #[serde(default)]
        cursor: Option<String>,
    },
}

/// Reply envelope produced by dispatching a native RPC request.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentRpcReply {
    pub request_id: String,
    pub protocol_version: u32,
    pub outcome: AgentRpcOutcome,
}

impl AgentRpcReply {
    fn ok(request_id: String, result: AgentRpcSuccess) -> Self {
        Self {
            request_id,
            protocol_version: AGENT_RPC_PROTOCOL_VERSION,
            outcome: AgentRpcOutcome::Ok {
                result: Box::new(result),
            },
        }
    }

    fn error(request_id: String, error: crate::AgentError) -> Self {
        Self {
            request_id,
            protocol_version: AGENT_RPC_PROTOCOL_VERSION,
            outcome: AgentRpcOutcome::Error { error },
        }
    }
}

/// Success or error outcome for a native RPC reply.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AgentRpcOutcome {
    Ok { result: Box<AgentRpcSuccess> },
    Error { error: crate::AgentError },
}

/// Typed successful payloads returned by agent-session RPC calls.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum AgentRpcSuccess {
    Observation(Box<crate::AgentObservation>),
    Event(crate::AgentEvent),
    PatchPreview(Box<crate::AgentPatchPreview>),
    RunPlan(Box<crate::AgentRunPlan>),
    Artifacts(Vec<crate::AgentArtifactPayload>),
}

/// Dispatch a request into an [`crate::AgentHost`] and return a typed success payload.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new RPC calls must fail compilation until an explicit host capability dispatch is defined"
    )
)]
pub fn dispatch_rpc_call<H>(host: &mut H, call: AgentRpcCall) -> crate::AgentResult<AgentRpcSuccess>
where
    H: crate::AgentHost,
{
    match call {
        AgentRpcCall::Observe => Ok(AgentRpcSuccess::Observation(Box::new(host.observe()?))),
        AgentRpcCall::ApplyCommand { command } => {
            Ok(AgentRpcSuccess::Event(host.apply_command(command)?))
        }
        AgentRpcCall::PreviewPatch { patch } => Ok(AgentRpcSuccess::PatchPreview(Box::new(
            host.preview_patch(patch)?,
        ))),
        AgentRpcCall::CommitPatch { patch_id } => {
            Ok(AgentRpcSuccess::Event(host.commit_patch(&patch_id)?))
        }
        AgentRpcCall::DiscardPatch { patch_id } => {
            Ok(AgentRpcSuccess::Event(host.discard_patch(&patch_id)?))
        }
        AgentRpcCall::RollbackTransaction { transaction_id } => Ok(AgentRpcSuccess::Event(
            host.rollback_transaction(&transaction_id)?,
        )),
        AgentRpcCall::RunValidation => Ok(AgentRpcSuccess::Event(host.run_validation()?)),
        AgentRpcCall::RunPipeline => Ok(AgentRpcSuccess::Event(host.run_pipeline()?)),
        AgentRpcCall::PlanRun { request } => {
            Ok(AgentRpcSuccess::RunPlan(Box::new(host.plan_run(request)?)))
        }
        AgentRpcCall::StartRun { request } => Ok(AgentRpcSuccess::Event(host.start_run(request)?)),
        AgentRpcCall::GetArtifacts {
            handles,
            mode,
            row_limit,
            byte_limit,
            cursor,
        } => {
            let default = crate::AgentArtifactQuery::default();
            let query = crate::AgentArtifactQuery {
                handles,
                mode,
                maximum_row_count: row_limit.unwrap_or(default.maximum_row_count),
                byte_limit_bytes: byte_limit.unwrap_or(default.byte_limit_bytes),
                cursor,
            };
            query.validate_bounds()?;
            Ok(AgentRpcSuccess::Artifacts(host.query_artifacts(query)?))
        }
    }
}

/// Dispatch a request envelope into an [`crate::AgentHost`], serializing failures into
/// the reply envelope so native transports can return structured errors.
pub fn dispatch_rpc_request<H>(host: &mut H, request: AgentRpcRequest) -> AgentRpcReply
where
    H: crate::AgentHost,
{
    let request_id = request.request_id.clone();
    match request
        .validate()
        .and_then(|()| dispatch_rpc_call(host, request.call))
    {
        Ok(result) => AgentRpcReply::ok(request_id, result),
        Err(error) => AgentRpcReply::error(request_id, error),
    }
}
