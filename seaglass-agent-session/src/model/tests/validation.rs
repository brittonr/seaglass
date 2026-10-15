#[test]
fn read_only_policy_excludes_mutating_actions() {
    let actions: std::collections::BTreeSet<_> = AgentPolicy::read_only()
        .available_actions()
        .into_iter()
        .map(|action| action.kind)
        .collect();

    assert!(actions.contains(&AgentActionKind::Observe));
    assert!(!actions.contains(&AgentActionKind::AddNode));
    assert!(!actions.contains(&AgentActionKind::CommitPatch));
}

#[test]
fn rejects_empty_node_id() {
    let command = AgentCommand::SelectNode {
        node_id: String::new(),
    };

    let error = command.validate().expect_err("empty node id rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("node_id"));
}

#[test]
fn rejects_control_character_node_id() {
    let command = AgentCommand::SelectNode {
        node_id: "node\u{7}".to_string(),
    };

    let error = command
        .validate()
        .expect_err("control character id rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("node_id"));
    assert!(error.message.contains("control characters"));
}

#[test]
fn rejects_duplicate_node_id_against_context() {
    let command = AgentCommand::AddNode {
        node: valid_node("n1"),
    };
    let context = AgentValidationContext::new(["n1"]);

    let error = command
        .validate_with_context(&context)
        .expect_err("duplicate node rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert!(error.message.contains("already exists"));
}

#[test]
fn rejects_unknown_node_id_against_context() {
    let command = AgentCommand::MoveNode {
        node_id: "missing".to_string(),
        position: valid_position(),
    };
    let context = AgentValidationContext::new(["n1"]);

    let error = command
        .validate_with_context(&context)
        .expect_err("unknown node rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert!(error.message.contains("does not exist"));
}

#[test]
fn rejects_non_finite_position() {
    let command = AgentCommand::MoveNode {
        node_id: "n1".to_string(),
        position: AgentPosition {
            x: f64::INFINITY,
            y: 0.0,
        },
    };

    let error = command.validate().expect_err("infinite position rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("position.x"));
}

#[test]
fn rejects_self_connection() {
    let command = AgentCommand::ConnectNodes {
        from_node_id: "n1".to_string(),
        to_node_id: "n1".to_string(),
    };

    let error = command.validate().expect_err("self connection rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("to_node_id"));
}

#[test]
fn rejects_duplicate_parameter_keys() {
    let command = AgentCommand::UpdateTransformation {
        node_id: "n1".to_string(),
        transformation_index: 0,
        transformation: AgentTransformationSpec {
            type_name: "Rename".to_string(),
            parameters: vec![
                AgentParameter {
                    key: "column".to_string(),
                    value: "a".to_string(),
                },
                AgentParameter {
                    key: "column".to_string(),
                    value: "b".to_string(),
                },
            ],
            enabled: true,
        },
    };

    let error = command
        .validate()
        .expect_err("duplicate parameter rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("parameters"));
}

#[test]
fn rejects_empty_patch() {
    let patch = AgentPatch {
        summary: "noop".to_string(),
        base_revision: None,
        commands: Vec::new(),
    };

    let error = patch.validate().expect_err("empty patch rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("commands"));
}

#[test]
fn resolves_artifact_query_with_positive_bounds() {
    let observation = sample_observation();
    let query = AgentArtifactQuery {
        handles: vec![SAMPLE_ARTIFACT_HANDLE.to_string()],
        ..AgentArtifactQuery::default()
    };

    let artifacts = resolve_observation_artifacts(&observation, &query)
        .expect("positive query bounds should resolve artifacts");

    assert_eq!(artifacts.len(), 1);
    assert_eq!(artifacts[0].handle, SAMPLE_ARTIFACT_HANDLE);
}

#[test]
fn rejects_zero_artifact_row_limit_without_panicking() {
    let observation = sample_observation();
    let query = AgentArtifactQuery {
        maximum_row_count: 0,
        ..AgentArtifactQuery::default()
    };

    let error = resolve_observation_artifacts(&observation, &query)
        .expect_err("zero row limit should be rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("row_limit"));
}

#[test]
fn rejects_zero_artifact_byte_limit_without_panicking() {
    let observation = sample_observation();
    let query = AgentArtifactQuery {
        byte_limit_bytes: 0,
        ..AgentArtifactQuery::default()
    };

    let error = resolve_observation_artifacts(&observation, &query)
        .expect_err("zero byte limit should be rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("byte_limit"));
}

#[test]
fn validates_canonical_artifact_page_cursor() {
    const EXPECTED_PAGE_INDEX: u64 = 12;

    let query = AgentArtifactQuery {
        mode: AgentArtifactQueryMode::Page,
        cursor: Some(EXPECTED_PAGE_INDEX.to_string()),
        ..AgentArtifactQuery::default()
    };

    let validated = query.validate().expect("canonical cursor should validate");

    assert_eq!(validated.page_index(), EXPECTED_PAGE_INDEX);
    assert_eq!(validated.mode(), AgentArtifactQueryMode::Page);
    assert!(validated.handles().is_empty());
}

// r[verify mcp-integration.agent-artifact-query-contract-completion.scenario.failure-tests]
#[test]
fn rejects_malformed_artifact_page_cursors() {
    let overflow = format!("{}0", usize::MAX);
    let malformed = ["", "-1", "+1", " 1", "1 ", "01", "1.0", &overflow];

    for cursor in malformed {
        let error = AgentArtifactQuery {
            mode: AgentArtifactQueryMode::Page,
            cursor: Some(cursor.to_string()),
            ..AgentArtifactQuery::default()
        }
        .validate()
        .expect_err("malformed cursor must fail closed");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some("cursor"));
        assert!(!error.retryable);
    }
}

#[test]
fn rejects_empty_artifact_handle_value() {
    let error = AgentArtifactQuery {
        handles: vec![String::new()],
        ..AgentArtifactQuery::default()
    }
    .validate()
    .expect_err("empty artifact handle value must fail");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("handles"));
    assert!(!error.retryable);
}

include!("validation/querypolicy.rs");
