const SAMPLE_POSITION_X: f64 = 1.0;
const SAMPLE_POSITION_Y: f64 = 2.0;
const SAMPLE_NODE_ID: &str = "n1";
const SAMPLE_PROJECT_ID: &str = "project-1";
const SAMPLE_REVISION_ID: &str = "rev-1";
const SAMPLE_RUN_ID: &str = "run-1";
const SAMPLE_ARTIFACT_HANDLE: &str = "run-1:n1:output";

fn valid_position() -> AgentPosition {
    AgentPosition {
        x: SAMPLE_POSITION_X,
        y: SAMPLE_POSITION_Y,
    }
}

fn valid_node(id: &str) -> AgentNodeSpec {
    AgentNodeSpec {
        id: id.to_string(),
        name: "Node".to_string(),
        kind: Some("transform".to_string()),
        position: valid_position(),
    }
}

fn valid_transformation() -> AgentTransformationSpec {
    AgentTransformationSpec {
        type_name: "UpperCase".to_string(),
        parameters: vec![AgentParameter {
            key: "column".to_string(),
            value: "name".to_string(),
        }],
        enabled: true,
    }
}

#[test]
fn command_round_trips_through_json() {
    let command = AgentCommand::UpdateTransformation {
        node_id: SAMPLE_NODE_ID.to_string(),
        transformation_index: 0,
        transformation: valid_transformation(),
    };

    let encoded = serde_json::to_string(&command).expect("serialize command");
    let decoded: AgentCommand = serde_json::from_str(&encoded).expect("deserialize command");

    assert_eq!(command, decoded);
}

fn editable_approval_policy() -> AgentPolicy {
    AgentPolicy {
        permissions: vec![
            AgentPermission::Observe,
            AgentPermission::PreviewPatch,
            AgentPermission::Edit,
        ],
        trust_mode: AgentTrustMode::ApprovalRequired,
    }
}

fn sample_project_observation() -> ProjectObservation {
    ProjectObservation {
        id: SAMPLE_PROJECT_ID.to_string(),
        name: Some("Demo".to_string()),
        revision: Some(SAMPLE_REVISION_ID.to_string()),
    }
}

fn sample_node_observation() -> NodeObservation {
    NodeObservation {
        id: SAMPLE_NODE_ID.to_string(),
        name: Some("Input".to_string()),
        kind: Some("source".to_string()),
        transformation_count: 0,
        validation_count: 0,
    }
}

fn sample_graph_observation() -> GraphObservation {
    GraphObservation {
        node_count: 1,
        edge_count: 0,
        nodes: vec![sample_node_observation()],
    }
}

fn sample_pipeline_observation() -> PipelineObservation {
    PipelineObservation {
        node_count: 1,
        dirty_node_count: 0,
        has_input_data: true,
        summary: Some("one node".to_string()),
    }
}

fn passing_validation_observation() -> ValidationObservation {
    ValidationObservation {
        status: ValidationStatus::Passed,
        error_count: 0,
        warning_count: 0,
        summary: Some("valid".to_string()),
    }
}

fn sample_artifact_observation() -> AgentArtifactObservation {
    AgentArtifactObservation {
        handle: SAMPLE_ARTIFACT_HANDLE.to_string(),
        kind: "node_output".to_string(),
        summary: Some("n1 output".to_string()),
        node_id: Some(SAMPLE_NODE_ID.to_string()),
        mime_type: Some("application/json".to_string()),
        row_count: None,
        byte_count: None,
    }
}

fn sample_run_observation() -> RunObservation {
    RunObservation {
        status: RunStatus::Succeeded,
        run_id: Some(SAMPLE_RUN_ID.to_string()),
        summary: Some("ok".to_string()),
        scope: None,
        progress: None,
        artifact_count: 1,
        artifacts: vec![sample_artifact_observation()],
    }
}

fn sample_audit_observation() -> AuditObservation {
    AuditObservation {
        recent_events: vec![AgentEventSummary {
            kind: AgentEventKind::Observed,
            message: "observed".to_string(),
        }],
        has_more: false,
    }
}

fn sample_observation() -> AgentObservation {
    let policy = editable_approval_policy();
    AgentObservation {
        session: AgentSessionObservation::default(),
        project: Some(sample_project_observation()),
        selected_node: None,
        selected_node_id: Some(SAMPLE_NODE_ID.to_string()),
        graph: sample_graph_observation(),
        pipeline: sample_pipeline_observation(),
        latest_validation: Some(passing_validation_observation()),
        latest_run: Some(sample_run_observation()),
        available_actions: policy.available_actions(),
        denied_actions: Vec::new(),
        policy,
        audit: sample_audit_observation(),
        event_cursor: None,
    }
}

#[test]
fn observation_round_trips_through_json() {
    let observation = sample_observation();
    let encoded = serde_json::to_string(&observation).expect("serialize observation");
    let decoded: AgentObservation =
        serde_json::from_str(&encoded).expect("deserialize observation");

    assert_eq!(observation, decoded);
    assert_eq!(
        decoded.available_actions,
        decoded.policy.available_actions()
    );
}

#[test]
fn patch_and_transaction_types_round_trip_through_json() {
    let patch = AgentPatch {
        summary: "add node".to_string(),
        base_revision: None,
        commands: vec![AgentCommand::AddNode {
            node: valid_node("n2"),
        }],
    };
    let preview = AgentPatchPreview {
        patch_id: AgentPatchId("patch-1".to_string()),
        summary: patch.summary.clone(),
        changed_entities: vec![AgentChangedEntity {
            entity_type: "node".to_string(),
            entity_id: "n2".to_string(),
            change: "added".to_string(),
        }],
        semantic_diffs: Vec::new(),
        validation: None,
        execution_impact: None,
        expected_artifact_changes: Vec::new(),
        base_revision: None,
        conflict: None,
        blocking_errors: Vec::new(),
    };
    let transaction = AgentTransaction {
        transaction_id: AgentTransactionId("tx-1".to_string()),
        patches: vec![preview.patch_id.clone()],
        state: AgentTransactionState::Previewed,
    };

    let patch_json = serde_json::to_string(&patch).expect("serialize patch");
    let preview_json = serde_json::to_string(&preview).expect("serialize preview");
    let tx_json = serde_json::to_string(&transaction).expect("serialize transaction");

    assert_eq!(
        patch,
        serde_json::from_str(&patch_json).expect("patch json")
    );
    assert_eq!(
        preview,
        serde_json::from_str(&preview_json).expect("preview json")
    );
    assert_eq!(
        transaction,
        serde_json::from_str(&tx_json).expect("transaction json")
    );
}
