#[test]
fn mcp_tools_include_all_session_control_entrypoints() {
    let tools = session_control_tools();
    let names: std::collections::BTreeSet<_> =
        tools.iter().map(|tool| tool.name.as_str()).collect();

    assert_eq!(tools.len(), 8);
    assert!(names.contains(TOOL_UI_OBSERVE));
    assert!(names.contains(TOOL_UI_APPLY_COMMAND));
    assert!(names.contains(TOOL_UI_PREVIEW_PATCH));
    assert!(names.contains(TOOL_UI_COMMIT_PATCH));
    assert!(names.contains(TOOL_UI_DISCARD_PATCH));
    assert!(names.contains(TOOL_UI_RUN_VALIDATION));
    assert!(names.contains(TOOL_UI_RUN_PIPELINE));
    assert!(names.contains(TOOL_UI_GET_ARTIFACTS));
    assert!(tools
        .iter()
        .all(|tool| tool.name.starts_with("seaglass_ui_")));
}

#[test]
fn mcp_resource_and_prompt_catalogs_cover_observation_context() {
    let resources = session_resources();
    let resource_uris: std::collections::BTreeSet<_> = resources
        .iter()
        .map(|resource| resource.uri.as_str())
        .collect();
    assert!(resource_uris.contains(RESOURCE_SESSION_STATE));
    assert!(resource_uris.contains(RESOURCE_PIPELINE));
    assert!(resource_uris.contains(RESOURCE_GRAPH));
    assert!(resource_uris.contains(RESOURCE_SELECTED_NODE));
    assert!(resource_uris.contains(RESOURCE_VALIDATION_REPORT));
    assert!(resource_uris.contains(RESOURCE_LATEST_RUN));
    assert!(resource_uris.contains(RESOURCE_ARTIFACTS));

    let prompts = session_prompts();
    let prompt_names: std::collections::BTreeSet<_> =
        prompts.iter().map(|prompt| prompt.name.as_str()).collect();
    assert!(prompt_names.contains(PROMPT_PIPELINE_REVIEW));
    assert!(prompt_names.contains(PROMPT_FAILED_RUN_DEBUGGING));
    assert!(prompt_names.contains(PROMPT_VALIDATION_RULE_GENERATION));
    assert!(prompt_names.contains(PROMPT_TRANSFORMATION_SUGGESTION));
    assert!(prompt_names.contains(PROMPT_SAFE_PATCH_REVIEW));
}

#[test]
fn mcp_error_conversion_preserves_agent_error_structure() {
    let error = AgentError {
        kind: AgentErrorKind::PermissionDenied,
        message: "denied".to_string(),
        path: Some("command.node_id".to_string()),
        entity: Some("node_a".to_string()),
        retryable: true,
    };

    let converted = McpAgentError::from(error);

    assert_eq!(converted.kind, AgentErrorKind::PermissionDenied);
    assert_eq!(converted.message, "denied");
    assert_eq!(converted.path.as_deref(), Some("command.node_id"));
    assert_eq!(converted.entity.as_deref(), Some("node_a"));
    assert!(converted.retryable);
}

#[test]
fn dispatch_tool_routes_observe_and_apply_command_into_host() {
    let mut host = RecordingHost::default();
    let observe = dispatch_tool(
        &mut host,
        McpToolCall {
            name: TOOL_UI_OBSERVE.to_string(),
            arguments: serde_json::json!({}),
        },
    )
    .expect("observe dispatch");
    assert_eq!(observe.content["pipeline"]["node_count"], 1);

    let command = AgentCommand::MoveNode {
        node_id: "node_a".to_string(),
        position: AgentPosition { x: 1.0, y: 2.0 },
    };
    let applied = dispatch_tool(
        &mut host,
        McpToolCall {
            name: TOOL_UI_APPLY_COMMAND.to_string(),
            arguments: serde_json::json!({ "command": command }),
        },
    )
    .expect("apply dispatch");

    assert_eq!(applied.content["kind"], serde_json::json!("CommandApplied"));
    assert!(host.applied_command.is_some());
}

#[test]
fn dispatch_tool_resolves_artifact_handles_from_observation() {
    let mut host = RecordingHost::default();
    let response = dispatch_tool(
        &mut host,
        McpToolCall {
            name: TOOL_UI_GET_ARTIFACTS.to_string(),
            arguments: serde_json::json!({ "handles": ["latest:node_a:output"] }),
        },
    )
    .expect("artifact dispatch");

    assert_eq!(response.content[0]["handle"], "latest:node_a:output");
    assert_eq!(response.content[0]["content_available"], false);
}

#[test]
fn dispatch_tool_accepts_empty_artifact_handles_without_observation() {
    let mut host = RecordingHost::default();
    let response = dispatch_tool(
        &mut host,
        McpToolCall {
            name: TOOL_UI_GET_ARTIFACTS.to_string(),
            arguments: serde_json::json!({ "handles": [] }),
        },
    )
    .expect("empty artifact query should succeed");

    assert_eq!(response.content, serde_json::json!([]));
    assert_eq!(
        host.observe_calls
            .load(std::sync::atomic::Ordering::Relaxed),
        0
    );
}

#[test]
fn artifact_query_decoder_applies_only_omitted_defaults() {
    let query = decode_artifact_query_arguments(&serde_json::json!({ "handles": [] }))
        .expect("omitted optional fields should use defaults");

    assert_eq!(query, AgentArtifactQuery::default());
}

#[test]
fn artifact_query_decoder_rejects_malformed_present_fields() {
    let overflowing_row_count = u64::from(u32::MAX).saturating_add(1);
    let malformed = [
        (
            serde_json::json!({ "handles": [], "row_limit": "2" }),
            "row_limit",
        ),
        (
            serde_json::json!({ "handles": [], "row_limit": overflowing_row_count }),
            "row_limit",
        ),
        (
            serde_json::json!({ "handles": [], "byte_limit": -1 }),
            "byte_limit",
        ),
        (
            serde_json::json!({ "handles": [], "byte_limit": "1024" }),
            "byte_limit",
        ),
        (serde_json::json!({ "handles": [], "cursor": 1 }), "cursor"),
    ];

    for (arguments, field) in malformed {
        let error = decode_artifact_query_arguments(&arguments)
            .expect_err("malformed present field must not use a default");

        assert_eq!(error.kind, AgentErrorKind::Serialization);
        assert_eq!(error.path.as_deref(), Some(field));
        assert!(!error.retryable);
    }
}

#[test]
fn artifact_query_decoder_rejects_zero_limits_and_invalid_cursor() {
    let malformed = [
        (
            serde_json::json!({ "handles": [], "row_limit": 0 }),
            "row_limit",
        ),
        (
            serde_json::json!({ "handles": [], "byte_limit": 0 }),
            "byte_limit",
        ),
        (
            serde_json::json!({ "handles": [], "mode": "page", "cursor": " 1" }),
            "cursor",
        ),
    ];

    for (arguments, field) in malformed {
        let error = decode_artifact_query_arguments(&arguments)
            .expect_err("invalid query field must fail validation");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some(field));
        assert!(!error.retryable);
    }
}

include!("core/interaction.rs");
