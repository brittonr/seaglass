#[test]
fn rejects_artifact_cursor_for_metadata_mode() {
    let error = AgentArtifactQuery {
        mode: AgentArtifactQueryMode::Metadata,
        cursor: Some("1".to_string()),
        ..AgentArtifactQuery::default()
    }
    .validate()
    .expect_err("metadata cursor must be rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("cursor"));
    assert!(!error.retryable);
}

#[test]
fn resolves_empty_artifact_query_without_latest_run() {
    let mut observation = sample_observation();
    observation.latest_run = None;

    let artifacts = resolve_observation_artifacts(&observation, &AgentArtifactQuery::default())
        .expect("empty query should not require artifact state");

    assert!(artifacts.is_empty());
}

#[test]
fn run_plan_accepts_observation_with_consistent_counts() {
    let observation = sample_observation();

    let plan = plan_from_observation(&observation, AgentRunRequest::default());

    assert!(plan.blocking_errors.is_empty());
    assert_eq!(plan.affected_node_ids, vec![SAMPLE_NODE_ID.to_string()]);
}

#[test]
fn run_plan_reports_inconsistent_observation_counts_without_panicking() {
    const EXPECTED_COUNT_ERRORS: usize = 2;

    let mut observation = sample_observation();
    observation.graph.node_count = 0;
    observation.pipeline.node_count = 0;

    let plan = plan_from_observation(&observation, AgentRunRequest::default());
    let paths: std::collections::BTreeSet<_> = plan
        .blocking_errors
        .iter()
        .filter_map(|error| error.path.as_deref())
        .collect();

    assert_eq!(plan.blocking_errors.len(), EXPECTED_COUNT_ERRORS);
    assert!(paths.contains("graph.node_count"));
    assert!(paths.contains("pipeline.node_count"));
}

#[test]
fn rejects_duplicate_added_nodes_inside_patch() {
    let patch = AgentPatch {
        summary: "duplicate add".to_string(),
        base_revision: None,
        commands: vec![
            AgentCommand::AddNode {
                node: valid_node("n2"),
            },
            AgentCommand::AddNode {
                node: valid_node("n2"),
            },
        ],
    };
    let context = AgentValidationContext::new(["n1"]);

    let error = patch
        .validate_with_context(&context)
        .expect_err("duplicate patch add rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert!(error.message.contains("more than once"));
}

#[test]
fn rejects_invalid_transformation_index_against_context() {
    let command = AgentCommand::UpdateTransformation {
        node_id: "n1".to_string(),
        transformation_index: 2,
        transformation: valid_transformation(),
    };
    let context = AgentValidationContext::with_transformation_counts(["n1"], [("n1", 1)]);

    let error = command
        .validate_with_context(&context)
        .expect_err("invalid transformation index rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("transformation_index"));
    assert!(error.message.contains("out of range"));
}

#[test]
fn rejects_reserved_transformation_index_hint() {
    let command = AgentCommand::UpdateTransformation {
        node_id: "n1".to_string(),
        transformation_index: u32::MAX,
        transformation: valid_transformation(),
    };

    let error = command
        .validate()
        .expect_err("reserved transformation index rejected");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("transformation_index"));
}

#[test]
fn policy_rejects_unsupported_command_without_permission() {
    let policy = AgentPolicy::read_only();
    let command = AgentCommand::RunPipeline;

    let error = policy
        .authorize_command(&command)
        .expect_err("run pipeline needs permission");

    assert_eq!(error.kind, AgentErrorKind::PermissionDenied);
    assert!(error.message.contains("RunPipeline"));
}

#[test]
fn read_only_trust_mode_rejects_mutating_command_even_with_edit_permission() {
    let policy = AgentPolicy {
        permissions: vec![AgentPermission::Observe, AgentPermission::Edit],
        trust_mode: AgentTrustMode::ReadOnly,
    };
    let command = AgentCommand::AddNode {
        node: valid_node("n2"),
    };

    let error = policy
        .authorize_command(&command)
        .expect_err("read-only mode rejects mutation");

    assert_eq!(error.kind, AgentErrorKind::PermissionDenied);
    assert!(error.message.contains("read-only"));
}
