//! Native agent-session RPC shell for the daemon.
//!
//! Iroh stream serving should feed one length-prefixed [`AgentRpcRequest`] into
//! this module and write the length-prefixed [`AgentRpcReply`] back to the peer.
//! The shell deliberately dispatches through `AgentHost` instead of mutating
//! daemon state directly.

use std::sync::Arc;

use seaglass_agent_session::model_owner::{
    AgentActionKind, AgentArtifactHost, AgentArtifactObservation, AgentAvailableAction,
    AgentChangedEntity, AgentCommand, AgentError, AgentErrorKind, AgentEvent, AgentEventCursor,
    AgentEventKind, AgentEventSummary, AgentExecutionHost, AgentMutationHost, AgentObservation,
    AgentObservationHost, AgentObservationOmitted, AgentPatch, AgentPatchId, AgentPatchPreview,
    AgentPermission, AgentPolicy, AgentResult, AgentRunHost, AgentSessionObservation,
    AgentTransactionId, AgentTrustMode, AgentValidationContext, AuditObservation, GraphObservation,
    NodeObservation, PipelineObservation, RunObservation, RunStatus,
};
use seaglass_agent_session::native_wire_owner::{
    dispatch_rpc_request, AgentRpcReply, AgentRpcRequest,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::state::{AppState, LoadedPipeline};

/// Maximum accepted agent RPC frame size (1 MiB).
const MAX_AGENT_RPC_FRAME_BYTES: usize = 1_048_576;
const READ_ONLY_REASON: &str = "daemon agent RPC shell is currently observation-only";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentRpcFrameDirection {
    Request,
    Reply,
}

/// Pure protocol-core admission check for length-prefixed agent RPC frames.
pub fn validate_agent_rpc_frame_len(
    len: usize,
    direction: AgentRpcFrameDirection,
) -> AgentResult<()> {
    if len > MAX_AGENT_RPC_FRAME_BYTES {
        return Err(agent_rpc_frame_too_large(len, direction));
    }
    Ok(())
}

fn agent_rpc_frame_too_large(len: usize, direction: AgentRpcFrameDirection) -> AgentError {
    let label = match direction {
        AgentRpcFrameDirection::Request => "frame",
        AgentRpcFrameDirection::Reply => "reply",
    };
    AgentError::validation(
        format!("agent RPC {label} length {len} exceeds maximum {MAX_AGENT_RPC_FRAME_BYTES}"),
        None,
    )
}

/// Handle a single length-prefixed agent RPC frame.
pub async fn handle_agent_rpc_stream<R, W>(
    state: Arc<AppState>,
    reader: &mut R,
    writer: &mut W,
) -> AgentResult<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let request_bytes = read_frame(reader).await?;
    let reply_bytes = handle_agent_rpc_bytes(state, &request_bytes).await?;
    write_frame(writer, &reply_bytes).await
}

/// Decode and handle a single JSON-encoded agent RPC request.
pub async fn handle_agent_rpc_bytes(state: Arc<AppState>, bytes: &[u8]) -> AgentResult<Vec<u8>> {
    if let Some(port_request) = crate::ports::try_decode_process_port_rpc_request(bytes) {
        let request = port_request?;
        let reply = crate::ports::handle_process_port_rpc(state, request).await;
        return encode_process_port_reply(&reply);
    }
    let request = decode_request(bytes)?;
    let request_count = state.request_count();
    let mut pipeline_guard = state.pipeline.write().await;
    let mut host = DaemonAgentHost {
        loaded: &mut pipeline_guard,
        request_count,
    };
    let reply = dispatch_rpc_request(&mut host, request);
    encode_reply(&reply)
}

fn encode_process_port_reply(reply: &crate::ports::DaemonSessionRpcReply) -> AgentResult<Vec<u8>> {
    serde_json::to_vec(reply).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("failed to encode process-port RPC reply: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })
}

fn decode_request(bytes: &[u8]) -> AgentResult<AgentRpcRequest> {
    serde_json::from_slice(bytes).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("invalid agent RPC request JSON: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })
}

fn encode_reply(reply: &AgentRpcReply) -> AgentResult<Vec<u8>> {
    serde_json::to_vec(reply).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("failed to encode agent RPC reply: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })
}

async fn read_frame<R>(reader: &mut R) -> AgentResult<Vec<u8>>
where
    R: AsyncRead + Unpin,
{
    let len = reader.read_u32().await.map_err(io_error)?;
    let len = usize::try_from(len).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("agent RPC frame length does not fit usize: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })?;
    validate_agent_rpc_frame_len(len, AgentRpcFrameDirection::Request)?;

    let mut buf = vec![0_u8; len];
    reader.read_exact(&mut buf).await.map_err(io_error)?;
    Ok(buf)
}

async fn write_frame<W>(writer: &mut W, bytes: &[u8]) -> AgentResult<()>
where
    W: AsyncWrite + Unpin,
{
    validate_agent_rpc_frame_len(bytes.len(), AgentRpcFrameDirection::Reply)?;
    assert!(bytes.len() <= MAX_AGENT_RPC_FRAME_BYTES);
    assert!(u32::try_from(bytes.len()).is_ok());
    let len = u32::try_from(bytes.len()).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("agent RPC reply length does not fit u32: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })?;
    writer.write_u32(len).await.map_err(io_error)?;
    writer.write_all(bytes).await.map_err(io_error)?;
    writer.flush().await.map_err(io_error)
}

fn io_error(error: std::io::Error) -> AgentError {
    AgentError {
        kind: AgentErrorKind::Execution,
        message: format!("agent RPC stream I/O failed: {error}"),
        path: None,
        entity: None,
        retryable: true,
    }
}

fn observation_from_loaded(
    loaded: Option<&LoadedPipeline>,
    request_count: u64,
) -> AgentObservation {
    let graph = graph_observation(loaded);
    let pipeline = pipeline_observation(loaded);
    let policy = daemon_policy();
    assert_eq!(graph.node_count, pipeline.node_count);
    assert_eq!(policy.trust_mode, AgentTrustMode::ReadOnly);
    AgentObservation {
        session: AgentSessionObservation {
            session_id: None,
            revision: None,
            command_watermark: Some(request_count.to_string()),
            dirty: pipeline.dirty_node_count > 0,
            summary: pipeline.summary.clone(),
            omitted: empty_observation_omitted(),
        },
        project: None,
        selected_node_id: loaded.and_then(|loaded| loaded.pipeline.selected_node_id.clone()),
        selected_node: None,
        graph,
        pipeline,
        latest_validation: None,
        latest_run: latest_run_observation(loaded),
        available_actions: daemon_available_actions(),
        denied_actions: Vec::new(),
        policy,
        audit: AuditObservation {
            recent_events: vec![AgentEventSummary {
                kind: AgentEventKind::Observed,
                message: format!("daemon has processed {} HTTP requests", request_count),
            }],
            has_more: false,
        },
        event_cursor: Some(AgentEventCursor {
            next_sequence: request_count,
            has_more: false,
        }),
    }
}

fn graph_observation(loaded: Option<&LoadedPipeline>) -> GraphObservation {
    let Some(loaded) = loaded else {
        return empty_graph_observation();
    };
    let nodes: Vec<NodeObservation> = loaded
        .pipeline
        .pipeline
        .iter()
        .map(|node| NodeObservation {
            id: node.id.to_string(),
            name: Some(node.name.clone()),
            kind: None,
            transformation_count: count_u32(node.transformations.len()),
            validation_count: count_u32(node.validations.len()),
        })
        .collect();
    assert_eq!(nodes.len(), loaded.pipeline.pipeline.len());
    assert!(loaded.metadata.node_count >= count_u32(nodes.len()));
    GraphObservation {
        node_count: loaded.metadata.node_count,
        edge_count: 0,
        nodes,
    }
}

fn pipeline_observation(loaded: Option<&LoadedPipeline>) -> PipelineObservation {
    let Some(loaded) = loaded else {
        return empty_pipeline_observation();
    };
    let dirty_node_count = loaded
        .pipeline
        .pipeline
        .iter()
        .filter(|node| node.dirty)
        .count();
    assert!(dirty_node_count <= loaded.pipeline.pipeline.len());
    assert!(loaded.metadata.node_count >= count_u32(dirty_node_count));
    PipelineObservation {
        node_count: loaded.metadata.node_count,
        dirty_node_count: count_u32(dirty_node_count),
        has_input_data: loaded.pipeline.file_loaded,
        summary: Some(format!(
            "{} loaded pipeline nodes",
            loaded.metadata.node_count
        )),
    }
}

fn latest_run_observation(loaded: Option<&LoadedPipeline>) -> Option<RunObservation> {
    let loaded = loaded?;
    let artifacts: Vec<AgentArtifactObservation> = loaded
        .pipeline
        .pipeline
        .iter()
        .filter(|node| node.output_df.is_some())
        .map(|node| AgentArtifactObservation {
            handle: format!("latest:{}:output", node.id),
            kind: "node_output".to_string(),
            summary: Some(format!("output for node '{}'", node.id)),
            node_id: Some(node.id.to_string()),
            mime_type: Some("application/vnd.seaglass.dataframe+json".to_string()),
            row_count: node.output_df.as_ref().map(|df| df.height() as u64),
            byte_count: None,
        })
        .collect();
    assert!(artifacts.len() <= loaded.pipeline.pipeline.len());
    assert!(u32::try_from(artifacts.len()).is_ok());
    Some(RunObservation {
        status: RunStatus::NotStarted,
        run_id: None,
        summary: Some("daemon has not run this pipeline through agent RPC".to_string()),
        scope: None,
        progress: None,
        artifact_count: count_u32(artifacts.len()),
        artifacts,
    })
}

fn daemon_policy() -> AgentPolicy {
    AgentPolicy {
        permissions: vec![
            AgentPermission::Observe,
            AgentPermission::Select,
            AgentPermission::ReadArtifacts,
        ],
        trust_mode: AgentTrustMode::ReadOnly,
    }
}

fn daemon_available_actions() -> Vec<AgentAvailableAction> {
    vec![
        AgentAvailableAction {
            kind: AgentActionKind::Observe,
            reason: Some("observation is always available".to_string()),
        },
        AgentAvailableAction {
            kind: AgentActionKind::SelectNode,
            reason: Some("daemon agent RPC allows selecting loaded pipeline nodes".to_string()),
        },
        AgentAvailableAction {
            kind: AgentActionKind::ReadArtifacts,
            reason: Some("bounded artifact metadata is available from observations".to_string()),
        },
    ]
}

fn count_u32(value: usize) -> u32 {
    match u32::try_from(value) {
        Ok(count) => count,
        Err(_) => 0,
    }
}

fn empty_observation_omitted() -> AgentObservationOmitted {
    AgentObservationOmitted {
        graph_nodes: 0,
        audit_events: 0,
        artifacts: 0,
        bytes: 0,
    }
}

fn empty_graph_observation() -> GraphObservation {
    GraphObservation {
        node_count: 0,
        edge_count: 0,
        nodes: Vec::new(),
    }
}

fn empty_pipeline_observation() -> PipelineObservation {
    PipelineObservation {
        node_count: 0,
        dirty_node_count: 0,
        has_input_data: false,
        summary: None,
    }
}

struct DaemonAgentHost<'a> {
    loaded: &'a mut Option<LoadedPipeline>,
    request_count: u64,
}

impl AgentObservationHost for DaemonAgentHost<'_> {
    fn observe(&self) -> AgentResult<AgentObservation> {
        Ok(observation_from_loaded(
            self.loaded.as_ref(),
            self.request_count,
        ))
    }
}

impl AgentMutationHost for DaemonAgentHost<'_> {
    fn apply_command(&mut self, command: AgentCommand) -> AgentResult<AgentEvent> {
        daemon_policy().authorize_command(&command)?;
        command.validate_with_context(&validation_context(self.loaded.as_ref()))?;
        match command {
            AgentCommand::SelectNode { node_id } => self.select_node(node_id),
            AgentCommand::ClearSelection => self.clear_selection(),
            AgentCommand::RunValidation => self.run_validation(),
            AgentCommand::RunPipeline => self.run_pipeline(),
            AgentCommand::AddNode { .. }
            | AgentCommand::DeleteNode { .. }
            | AgentCommand::MoveNode { .. }
            | AgentCommand::ConnectNodes { .. }
            | AgentCommand::UpdateTransformation { .. }
            | AgentCommand::AddValidation { .. } => Err(read_only_error()),
        }
    }

    fn preview_patch(&mut self, _patch: AgentPatch) -> AgentResult<AgentPatchPreview> {
        Err(read_only_error())
    }

    fn commit_patch(&mut self, _patch_id: &AgentPatchId) -> AgentResult<AgentEvent> {
        Err(read_only_error())
    }

    fn discard_patch(&mut self, _patch_id: &AgentPatchId) -> AgentResult<AgentEvent> {
        Err(read_only_error())
    }

    fn rollback_transaction(
        &mut self,
        _transaction_id: &AgentTransactionId,
    ) -> AgentResult<AgentEvent> {
        Err(read_only_error())
    }
}

impl AgentExecutionHost for DaemonAgentHost<'_> {
    fn run_validation(&mut self) -> AgentResult<AgentEvent> {
        Err(read_only_error())
    }

    fn run_pipeline(&mut self) -> AgentResult<AgentEvent> {
        Err(read_only_error())
    }
}

impl AgentArtifactHost for DaemonAgentHost<'_> {}
impl AgentRunHost for DaemonAgentHost<'_> {}

impl DaemonAgentHost<'_> {
    fn select_node(&mut self, node_id: String) -> AgentResult<AgentEvent> {
        let Some(loaded) = self.loaded.as_mut() else {
            return Err(AgentError::validation(
                "cannot select a node before a pipeline is loaded",
                Some("node_id"),
            ));
        };
        if !loaded.pipeline.select_node(&node_id) {
            return Err(AgentError::validation(
                format!("node '{node_id}' does not exist"),
                Some("node_id"),
            ));
        }
        Ok(command_event(
            format!("selected node '{node_id}'"),
            "node",
            node_id,
            "selected",
        ))
    }

    fn clear_selection(&mut self) -> AgentResult<AgentEvent> {
        if let Some(loaded) = self.loaded.as_mut() {
            loaded.pipeline.clear_selection();
        }
        Ok(AgentEvent {
            kind: AgentEventKind::CommandApplied,
            message: "cleared selected node".to_string(),
            affected_entities: Vec::new(),
            sequence: None,
            revision: None,
        })
    }
}

fn validation_context(loaded: Option<&LoadedPipeline>) -> AgentValidationContext {
    let Some(loaded) = loaded else {
        return AgentValidationContext::new(Vec::<String>::new());
    };
    AgentValidationContext::with_transformation_counts(
        loaded
            .pipeline
            .pipeline
            .iter()
            .map(|node| node.id.to_string()),
        loaded
            .pipeline
            .pipeline
            .iter()
            .map(|node| (node.id.to_string(), count_u32(node.transformations.len()))),
    )
}

fn command_event(
    message: String,
    entity_type: &str,
    entity_id: String,
    change: &str,
) -> AgentEvent {
    AgentEvent {
        kind: AgentEventKind::CommandApplied,
        message,
        affected_entities: vec![AgentChangedEntity {
            entity_type: entity_type.to_string(),
            entity_id,
            change: change.to_string(),
        }],
        sequence: None,
        revision: None,
    }
}

fn read_only_error() -> AgentError {
    AgentError::permission_denied(READ_ONLY_REASON)
}

#[cfg(test)]
#[allow(
    ambient_clock,
    no_panic,
    no_unwrap,
    reason = "daemon RPC unit tests use panic-style assertions for protocol fixtures"
)]
mod tests {
    use super::*;
    use seaglass_agent_session::model_owner::AgentTrustMode;
    use seaglass_agent_session::native_wire_owner::{
        AgentRpcCall, AgentRpcOutcome, AgentRpcSuccess, AGENT_RPC_PROTOCOL_VERSION,
    };
    use seaglass_types::pipeline::Node;
    use tokio::io::{duplex, AsyncReadExt, AsyncWriteExt};
    use web_time::Instant;

    const TEST_NODE_ID: &str = "daemon-test-node";
    const INITIAL_REQUEST_COUNT: u64 = 0;

    fn build_state() -> Arc<AppState> {
        Arc::new(AppState::new_at(TEST_NODE_ID.to_string(), Instant::now()))
    }

    fn loaded_pipeline() -> LoadedPipeline {
        let mut pipeline = seaglass_types::pipeline::Pipeline::new();
        pipeline.pipeline.push(Node::new(
            ("node_a").try_into().expect("valid fixture ID"),
            "Node A",
        ));
        LoadedPipeline {
            pipeline,
            source: "pipeline source".to_string(),
            metadata: crate::state::PipelineMetadata {
                node_count: 1,
                input_columns: Vec::new(),
                output_columns: Vec::new(),
            },
        }
    }

    #[test]
    fn agent_rpc_frame_admission_accepts_limit_sized_request() {
        validate_agent_rpc_frame_len(MAX_AGENT_RPC_FRAME_BYTES, AgentRpcFrameDirection::Request)
            .expect("limit-sized request frame is accepted");
    }

    #[test]
    fn agent_rpc_frame_admission_rejects_oversized_reply() {
        const OVERSIZED_DELTA_BYTES: usize = 1;
        let oversized_len = MAX_AGENT_RPC_FRAME_BYTES
            .checked_add(OVERSIZED_DELTA_BYTES)
            .expect("oversized fixture length fits usize");

        let error = validate_agent_rpc_frame_len(oversized_len, AgentRpcFrameDirection::Reply)
            .expect_err("oversized reply frame is rejected");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert!(error.message.contains("agent RPC reply length"));
        assert!(error
            .message
            .contains(&MAX_AGENT_RPC_FRAME_BYTES.to_string()));
    }

    #[tokio::test]
    async fn agent_rpc_observe_reports_loaded_daemon_pipeline() {
        let state = build_state();
        *state.pipeline.write().await = Some(loaded_pipeline());
        let request = AgentRpcRequest::new("req-1", AgentRpcCall::Observe);
        let request_bytes = serde_json::to_vec(&request).expect("serialize request");

        let reply_bytes = handle_agent_rpc_bytes(state, &request_bytes)
            .await
            .expect("handle request");
        let reply: AgentRpcReply = serde_json::from_slice(&reply_bytes).expect("parse reply");

        assert_eq!(reply.request_id, "req-1");
        let AgentRpcOutcome::Ok { result } = reply.outcome else {
            panic!("expected successful reply");
        };
        let AgentRpcSuccess::Observation(observation) = *result else {
            panic!("expected observation payload");
        };
        assert_eq!(observation.graph.node_count, 1);
        assert_eq!(observation.graph.nodes[0].id, "node_a");
        assert_eq!(observation.policy.trust_mode, AgentTrustMode::ReadOnly);
    }

    #[tokio::test]
    async fn agent_rpc_stream_uses_length_prefixed_json_frames() {
        let state = build_state();
        let (mut client, server) = duplex(4096);
        let (mut server_read, mut server_write) = tokio::io::split(server);
        let server_task = tokio::spawn(async move {
            handle_agent_rpc_stream(state, &mut server_read, &mut server_write).await
        });

        let request = AgentRpcRequest::new("req-2", AgentRpcCall::Observe);
        let request_bytes = serde_json::to_vec(&request).expect("serialize request");
        client
            .write_u32(u32::try_from(request_bytes.len()).expect("request length fits"))
            .await
            .expect("write length");
        client
            .write_all(&request_bytes)
            .await
            .expect("write request");
        client.flush().await.expect("flush request");

        let reply_len = client.read_u32().await.expect("read reply length");
        let mut reply_bytes = vec![0_u8; usize::try_from(reply_len).expect("reply length fits")];
        client
            .read_exact(&mut reply_bytes)
            .await
            .expect("read reply");
        server_task
            .await
            .expect("server task joins")
            .expect("server ok");

        let reply: AgentRpcReply = serde_json::from_slice(&reply_bytes).expect("parse reply");
        assert_eq!(reply.request_id, "req-2");
        assert_eq!(reply.protocol_version, AGENT_RPC_PROTOCOL_VERSION);
    }

    #[tokio::test]
    async fn agent_rpc_select_node_updates_daemon_pipeline_state() {
        let state = build_state();
        *state.pipeline.write().await = Some(loaded_pipeline());
        let request = AgentRpcRequest::new(
            "req-3",
            AgentRpcCall::ApplyCommand {
                command: AgentCommand::SelectNode {
                    node_id: "node_a".to_string(),
                },
            },
        );
        let request_bytes = serde_json::to_vec(&request).expect("serialize request");

        let reply_bytes = handle_agent_rpc_bytes(Arc::clone(&state), &request_bytes)
            .await
            .expect("handle request");
        let reply: AgentRpcReply = serde_json::from_slice(&reply_bytes).expect("parse reply");

        let AgentRpcOutcome::Ok { result } = reply.outcome else {
            panic!("expected successful reply");
        };
        let AgentRpcSuccess::Event(event) = *result else {
            panic!("expected event payload");
        };
        assert_eq!(event.kind, AgentEventKind::CommandApplied);
        assert_eq!(
            state
                .pipeline
                .read()
                .await
                .as_ref()
                .and_then(|loaded| loaded.pipeline.selected_node_id.clone()),
            Some("node_a".to_string())
        );
    }

    #[tokio::test]
    async fn agent_rpc_clear_selection_updates_daemon_pipeline_state() {
        let state = build_state();
        let mut loaded = loaded_pipeline();
        loaded.pipeline.selected_node_id = Some("node_a".to_string());
        *state.pipeline.write().await = Some(loaded);
        let request = AgentRpcRequest::new(
            "req-4",
            AgentRpcCall::ApplyCommand {
                command: AgentCommand::ClearSelection,
            },
        );
        let request_bytes = serde_json::to_vec(&request).expect("serialize request");

        let reply_bytes = handle_agent_rpc_bytes(Arc::clone(&state), &request_bytes)
            .await
            .expect("handle request");
        let reply: AgentRpcReply = serde_json::from_slice(&reply_bytes).expect("parse reply");

        let AgentRpcOutcome::Ok { result } = reply.outcome else {
            panic!("expected successful reply");
        };
        let AgentRpcSuccess::Event(event) = *result else {
            panic!("expected event payload");
        };
        assert_eq!(event.kind, AgentEventKind::CommandApplied);
        assert_eq!(
            state
                .pipeline
                .read()
                .await
                .as_ref()
                .and_then(|loaded| loaded.pipeline.selected_node_id.clone()),
            None
        );
    }

    #[test]
    fn daemon_agent_host_select_node_requires_loaded_daemon_session() {
        let mut loaded = None;
        let mut host = DaemonAgentHost {
            loaded: &mut loaded,
            request_count: INITIAL_REQUEST_COUNT,
        };

        let error = host
            .select_node("node_a".to_string())
            .expect_err("selecting before load should fail");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some("node_id"));
        assert!(error.message.contains("before a pipeline is loaded"));
    }

    #[tokio::test]
    async fn agent_rpc_unsupported_mutations_still_fail_closed_in_daemon_shell() {
        let state = build_state();
        let request = AgentRpcRequest::new(
            "req-6",
            AgentRpcCall::ApplyCommand {
                command: AgentCommand::DeleteNode {
                    node_id: "missing".to_string(),
                },
            },
        );
        let request_bytes = serde_json::to_vec(&request).expect("serialize request");

        let reply_bytes = handle_agent_rpc_bytes(state, &request_bytes)
            .await
            .expect("handle request");
        let reply: AgentRpcReply = serde_json::from_slice(&reply_bytes).expect("parse reply");

        let AgentRpcOutcome::Error { error } = reply.outcome else {
            panic!("expected error reply");
        };
        assert_eq!(error.kind, AgentErrorKind::PermissionDenied);
        assert!(error.message.contains("Edit permission"));
    }
}
