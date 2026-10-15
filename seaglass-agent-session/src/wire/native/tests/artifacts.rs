#[test]
fn rpc_get_artifacts_resolves_handles_from_observation() {
    let mut host = RecordingHost::default();
    let result = dispatch_rpc_call(
        &mut host,
        AgentRpcCall::GetArtifacts {
            handles: vec!["latest:node_a:output".to_string()],
            mode: AgentArtifactQueryMode::Metadata,
            row_limit: None,
            byte_limit: None,
            cursor: None,
        },
    )
    .expect("resolve artifact");

    let AgentRpcSuccess::Artifacts(artifacts) = result else {
        panic!("expected artifact result");
    };
    assert_eq!(artifacts.len(), 1);
    assert_eq!(artifacts[0].handle, "latest:node_a:output");
    assert!(!artifacts[0].content_available);
}

#[test]
fn rpc_get_artifacts_accepts_empty_handles_without_observation() {
    let mut host = RecordingHost::default();
    let result = dispatch_rpc_call(
        &mut host,
        AgentRpcCall::GetArtifacts {
            handles: Vec::new(),
            mode: AgentArtifactQueryMode::Metadata,
            row_limit: None,
            byte_limit: None,
            cursor: None,
        },
    )
    .expect("empty artifact query should succeed");

    assert!(matches!(result, AgentRpcSuccess::Artifacts(artifacts) if artifacts.is_empty()));
    assert_eq!(
        host.observe_calls
            .load(std::sync::atomic::Ordering::Relaxed),
        0
    );
}

#[test]
fn rpc_get_artifacts_rejects_zero_limits() {
    let invalid_limits = [(Some(0), None, "row_limit"), (None, Some(0), "byte_limit")];

    for (row_limit, byte_limit, field) in invalid_limits {
        let error = dispatch_rpc_call(
            &mut RecordingHost::default(),
            AgentRpcCall::GetArtifacts {
                handles: Vec::new(),
                mode: AgentArtifactQueryMode::Metadata,
                row_limit,
                byte_limit,
                cursor: None,
            },
        )
        .expect_err("present zero limit must not use a default");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some(field));
        assert!(!error.retryable);
    }
}

#[test]
fn rpc_get_artifacts_rejects_malformed_cursor() {
    let error = dispatch_rpc_call(
        &mut RecordingHost::default(),
        AgentRpcCall::GetArtifacts {
            handles: Vec::new(),
            mode: AgentArtifactQueryMode::Page,
            row_limit: None,
            byte_limit: None,
            cursor: Some("not-a-page".to_string()),
        },
    )
    .expect_err("malformed cursor must fail closed");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("cursor"));
    assert!(!error.retryable);
}

#[test]
fn rpc_reply_serializes_structured_errors() {
    let mut host = RecordingHost::default();
    let reply = dispatch_rpc_request(
        &mut host,
        AgentRpcRequest {
            request_id: "req-3".to_string(),
            protocol_version: 999,
            call: AgentRpcCall::Observe,
        },
    );

    let value = serde_json::to_value(&reply).expect("serialize reply");
    assert_eq!(value["request_id"], "req-3");
    assert_eq!(value["outcome"]["status"], "error");
    assert_eq!(value["outcome"]["error"]["kind"], "UnsupportedOperation");
}

#[test]
fn rpc_success_payload_serializes_as_typed_result() {
    let mut host = RecordingHost::default();
    let reply = dispatch_rpc_request(
        &mut host,
        AgentRpcRequest::new("req-4", AgentRpcCall::Observe),
    );
    let value: serde_json::Value = serde_json::to_value(&reply).expect("serialize reply");
    assert_eq!(value["outcome"]["status"], "ok");
    assert_eq!(value["outcome"]["result"]["type"], "observation");
    assert_eq!(
        value["outcome"]["result"]["payload"]["pipeline"]["node_count"],
        1
    );
}

fn sample_observation() -> AgentObservation {
    AgentObservation {
        session: AgentSessionObservation::default(),
        project: None,
        selected_node: None,
        selected_node_id: Some("node_a".to_string()),
        graph: GraphObservation {
            node_count: 1,
            edge_count: 0,
            nodes: vec![NodeObservation {
                id: "node_a".to_string(),
                name: Some("Node A".to_string()),
                kind: Some("input".to_string()),
                transformation_count: 0,
                validation_count: 0,
            }],
        },
        pipeline: PipelineObservation {
            node_count: 1,
            dirty_node_count: 0,
            has_input_data: true,
            summary: Some("1 node".to_string()),
        },
        latest_validation: None,
        latest_run: Some(RunObservation {
            status: RunStatus::Succeeded,
            run_id: None,
            summary: Some("ok".to_string()),
            scope: None,
            progress: None,
            artifact_count: 1,
            artifacts: vec![AgentArtifactObservation {
                handle: "latest:node_a:output".to_string(),
                kind: "node_output".to_string(),
                summary: Some("node_a output".to_string()),
                node_id: Some("node_a".to_string()),
                mime_type: Some("application/json".to_string()),
                row_count: None,
                byte_count: None,
            }],
        }),
        denied_actions: Vec::new(),
        available_actions: vec![AgentAvailableAction {
            kind: AgentActionKind::Observe,
            reason: None,
        }],
        policy: AgentPolicy {
            permissions: vec![AgentPermission::Observe],
            trust_mode: AgentTrustMode::ReadOnly,
        },
        audit: AuditObservation::default(),
        event_cursor: None,
    }
}

fn event(kind: AgentEventKind) -> AgentEvent {
    AgentEvent {
        kind,
        message: "ok".to_string(),
        affected_entities: vec![AgentChangedEntity {
            entity_type: "node".to_string(),
            entity_id: "node_a".to_string(),
            change: "updated".to_string(),
        }],
        sequence: None,
        revision: None,
    }
}
