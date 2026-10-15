#[test]
fn dispatch_tool_uses_default_run_request_for_null_arguments() {
    let mut host = RecordingHost::default();
    let response = dispatch_tool(
        &mut host,
        McpToolCall {
            name: TOOL_UI_RUN_PIPELINE.to_string(),
            arguments: serde_json::json!(null),
        },
    )
    .expect("default run dispatch");

    assert_eq!(response.content["kind"], serde_json::json!("PipelineRun"));
}

#[test]
fn dispatch_tool_rejects_malformed_run_arguments_without_panicking() {
    let mut host = RecordingHost::default();
    let error = dispatch_tool(
        &mut host,
        McpToolCall {
            name: TOOL_UI_RUN_PIPELINE.to_string(),
            arguments: serde_json::json!("not a request"),
        },
    )
    .expect_err("malformed run args should be a structured error");

    assert_eq!(error.kind, AgentErrorKind::Serialization);
    assert_eq!(error.path.as_deref(), Some("params"));
}

#[test]
fn dispatch_tool_rejects_artifact_call_without_handles() {
    let mut host = RecordingHost::default();
    let error = dispatch_tool(
        &mut host,
        McpToolCall {
            name: TOOL_UI_GET_ARTIFACTS.to_string(),
            arguments: serde_json::json!({}),
        },
    )
    .expect_err("missing handles should be a structured error");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("handles"));
}

#[test]
fn dispatch_tool_rejects_non_object_artifact_args_without_panicking() {
    let mut host = RecordingHost::default();
    let error = dispatch_tool(
        &mut host,
        McpToolCall {
            name: TOOL_UI_GET_ARTIFACTS.to_string(),
            arguments: serde_json::json!(null),
        },
    )
    .expect_err("non-object artifact args should be a structured error");

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("handles"));
}

#[test]
fn read_resource_extracts_observation_subtrees() {
    let observation = sample_observation();
    let graph = read_resource(&observation, RESOURCE_GRAPH).expect("graph resource");
    assert_eq!(graph.content["node_count"], 1);

    let selected = read_resource(&observation, RESOURCE_SELECTED_NODE).expect("selected resource");
    assert_eq!(selected.content["selected_node_id"], "node_a");
    assert_eq!(selected.content["node"]["id"], "node_a");
}

#[test]
fn render_prompt_returns_deterministic_workflow_guidance() {
    let prompt = render_prompt(McpPromptRequest {
        name: PROMPT_SAFE_PATCH_REVIEW.to_string(),
    })
    .expect("prompt render");

    assert_eq!(prompt.name, PROMPT_SAFE_PATCH_REVIEW);
    assert!(prompt
        .messages
        .iter()
        .any(|message| message.contains("AgentPatch")));
}

#[test]
fn catalogs_serialize_with_mcp_wire_field_names() {
    let tool = serde_json::to_value(&session_control_tools()[0]).expect("serialize tool");
    assert!(tool.get("inputSchema").is_some());
    assert!(tool.get("input_schema").is_none());

    let resource = serde_json::to_value(&session_resources()[0]).expect("serialize resource");
    assert_eq!(resource["mimeType"], "application/json");
    assert!(resource.get("mime_type").is_none());
}

#[test]
fn tool_resource_and_prompt_results_use_mcp_content_shape() {
    let mut host = RecordingHost::default();
    let tool_result = dispatch_tool_result(
        &mut host,
        McpToolCall {
            name: TOOL_UI_OBSERVE.to_string(),
            arguments: serde_json::json!({}),
        },
    )
    .expect("wire tool result");
    assert!(!tool_result.is_error);
    assert_eq!(tool_result.content[0].content_type, "text");
    let tool_json: serde_json::Value =
        serde_json::from_str(&tool_result.content[0].text).expect("tool JSON text");
    assert_eq!(tool_json["pipeline"]["node_count"], 1);

    let observation = sample_observation();
    let resource =
        read_resource_result(&observation, RESOURCE_PIPELINE).expect("wire resource result");
    assert_eq!(resource.contents[0].uri, RESOURCE_PIPELINE);
    assert_eq!(resource.contents[0].mime_type, "application/json");
    let resource_json: serde_json::Value =
        serde_json::from_str(&resource.contents[0].text).expect("resource JSON text");
    assert_eq!(resource_json["node_count"], 1);

    let prompt = render_prompt_result(McpPromptRequest {
        name: PROMPT_SAFE_PATCH_REVIEW.to_string(),
    })
    .expect("wire prompt result");
    assert_eq!(prompt.messages[0].role, "user");
    assert_eq!(prompt.messages[0].content.content_type, "text");
    assert!(prompt.messages[0].content.text.contains("AgentPatch"));
}
