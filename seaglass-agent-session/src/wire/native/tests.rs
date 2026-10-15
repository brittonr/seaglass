#[derive(Default)]
struct RecordingHost {
    applied_command: Option<AgentCommand>,
    observe_calls: std::sync::atomic::AtomicUsize,
}

impl AgentObservationHost for RecordingHost {
    fn observe(&self) -> AgentResult<AgentObservation> {
        self.observe_calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(sample_observation())
    }
}

impl AgentMutationHost for RecordingHost {
    fn apply_command(&mut self, command: AgentCommand) -> AgentResult<AgentEvent> {
        self.applied_command = Some(command);
        Ok(event(AgentEventKind::CommandApplied))
    }

    fn preview_patch(&mut self, patch: AgentPatch) -> AgentResult<AgentPatchPreview> {
        Ok(AgentPatchPreview {
            patch_id: AgentPatchId("patch-1".to_string()),
            summary: patch.summary,
            changed_entities: Vec::new(),
            semantic_diffs: Vec::new(),
            validation: None,
            execution_impact: None,
            expected_artifact_changes: Vec::new(),
            base_revision: None,
            conflict: None,
            blocking_errors: Vec::new(),
        })
    }

    fn commit_patch(&mut self, _patch_id: &AgentPatchId) -> AgentResult<AgentEvent> {
        Ok(event(AgentEventKind::PatchCommitted))
    }

    fn discard_patch(&mut self, _patch_id: &AgentPatchId) -> AgentResult<AgentEvent> {
        Ok(event(AgentEventKind::PatchDiscarded))
    }

    fn rollback_transaction(
        &mut self,
        _transaction_id: &AgentTransactionId,
    ) -> AgentResult<AgentEvent> {
        Ok(event(AgentEventKind::TransactionRolledBack))
    }
}

impl AgentExecutionHost for RecordingHost {
    fn run_validation(&mut self) -> AgentResult<AgentEvent> {
        Ok(event(AgentEventKind::ValidationRun))
    }

    fn run_pipeline(&mut self) -> AgentResult<AgentEvent> {
        Ok(event(AgentEventKind::PipelineRun))
    }
}

impl AgentArtifactHost for RecordingHost {}
impl AgentRunHost for RecordingHost {}

#[test]
fn rpc_envelope_uses_stable_iroh_contract_shape() {
    let request = AgentRpcRequest::new("req-1", AgentRpcCall::Observe);
    let value = serde_json::to_value(&request).expect("serialize request");
    assert_eq!(value["request_id"], "req-1");
    assert_eq!(value["protocol_version"], AGENT_RPC_PROTOCOL_VERSION);
    assert_eq!(value["call"]["method"], "observe");
    assert_eq!(IROH_AGENT_RPC_ALPN, "seaglass-agent-rpc/1");
}

#[test]
fn rpc_request_json_decode_preserves_valid_envelope() {
    let request = AgentRpcRequest::new("req-json", AgentRpcCall::Observe);
    let payload = serde_json::to_string(&request).expect("serialize request");

    let parsed = parse_rpc_request_json(&payload).expect("parse request");

    assert_eq!(parsed, request);
}

#[test]
fn rpc_request_json_decode_rejects_malformed_payload() {
    let error = parse_rpc_request_json("{").expect_err("malformed JSON must fail");

    assert_eq!(error.kind, AgentErrorKind::Serialization);
    assert_eq!(error.path.as_deref(), Some("request"));
    assert!(error.message.contains("invalid agent RPC request JSON"));
}

#[test]
fn rpc_request_json_decode_rejects_missing_required_fields() {
    let error = parse_rpc_request_json(r#"{"request_id":"req-missing"}"#)
        .expect_err("missing call must fail");

    assert_eq!(error.kind, AgentErrorKind::Serialization);
    assert_eq!(error.path.as_deref(), Some("request"));
    assert!(error.message.contains("missing field"));
}

#[test]
fn rpc_request_json_decode_preserves_artifact_field_paths() {
    let overflowing_row_count = u64::from(u32::MAX).saturating_add(1);
    let malformed = [
        (
            serde_json::json!({
                "request_id": "bad-row-type",
                "protocol_version": AGENT_RPC_PROTOCOL_VERSION,
                "call": { "method": "get_artifacts", "params": {
                    "handles": [], "row_limit": "2"
                }}
            }),
            "row_limit",
        ),
        (
            serde_json::json!({
                "request_id": "bad-row-range",
                "protocol_version": AGENT_RPC_PROTOCOL_VERSION,
                "call": { "method": "get_artifacts", "params": {
                    "handles": [], "row_limit": overflowing_row_count
                }}
            }),
            "row_limit",
        ),
        (
            serde_json::json!({
                "request_id": "bad-byte-type",
                "protocol_version": AGENT_RPC_PROTOCOL_VERSION,
                "call": { "method": "get_artifacts", "params": {
                    "handles": [], "byte_limit": -1
                }}
            }),
            "byte_limit",
        ),
        (
            serde_json::json!({
                "request_id": "bad-cursor-type",
                "protocol_version": AGENT_RPC_PROTOCOL_VERSION,
                "call": { "method": "get_artifacts", "params": {
                    "handles": [], "cursor": 1
                }}
            }),
            "cursor",
        ),
    ];

    for (request, field) in malformed {
        let error = parse_rpc_request_json(request.to_string().as_str())
            .expect_err("malformed native artifact field must fail decoding");

        assert_eq!(error.kind, AgentErrorKind::Serialization);
        assert_eq!(error.path.as_deref(), Some(field));
        assert!(!error.retryable);
    }
}

#[test]
fn rpc_dispatch_routes_semantic_calls_into_host() {
    let mut host = RecordingHost::default();
    let request = AgentRpcRequest::new(
        "req-2",
        AgentRpcCall::ApplyCommand {
            command: AgentCommand::MoveNode {
                node_id: "node_a".to_string(),
                position: AgentPosition { x: 1.0, y: 2.0 },
            },
        },
    );

    let reply = dispatch_rpc_request(&mut host, request);
    let AgentRpcOutcome::Ok { result } = reply.outcome else {
        panic!("expected ok reply");
    };
    assert!(matches!(
        *result,
        AgentRpcSuccess::Event(AgentEvent {
            kind: AgentEventKind::CommandApplied,
            ..
        })
    ));
    assert!(matches!(
        host.applied_command,
        Some(AgentCommand::MoveNode { .. })
    ));
}

include!("tests/artifacts.rs");
