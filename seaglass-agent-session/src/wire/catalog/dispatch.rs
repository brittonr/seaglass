pub fn dispatch_tool<H>(host: &mut H, call: McpToolCall) -> crate::AgentResult<McpToolResponse>
where
    H: crate::AgentHost,
{
    dispatch_tool_content(host, &call).map(|content| McpToolResponse { content })
}

fn dispatch_tool_content<H>(
    host: &mut H,
    call: &McpToolCall,
) -> crate::AgentResult<serde_json::Value>
where
    H: crate::AgentHost,
{
    match call.name.as_str() {
        TOOL_UI_OBSERVE => to_value(host.observe()?),
        TOOL_UI_APPLY_COMMAND => apply_command_content(host, &call.arguments),
        TOOL_UI_PREVIEW_PATCH => preview_patch_content(host, &call.arguments),
        TOOL_UI_COMMIT_PATCH => commit_patch_content(host, &call.arguments),
        TOOL_UI_DISCARD_PATCH => discard_patch_content(host, &call.arguments),
        TOOL_UI_RUN_VALIDATION => to_value(host.run_validation()?),
        TOOL_UI_RUN_PIPELINE => run_content(host, &call.arguments),
        TOOL_UI_GET_ARTIFACTS => artifact_content(host, &call.arguments),
        _ => Err(unsupported(format!("unknown MCP tool '{}'", call.name))),
    }
}

fn apply_command_content<H: crate::AgentHost>(
    host: &mut H,
    arguments: &serde_json::Value,
) -> crate::AgentResult<serde_json::Value> {
    let command: crate::AgentCommand = required_argument(arguments, "command")?;
    to_value(host.apply_command(command)?)
}

fn preview_patch_content<H: crate::AgentHost>(
    host: &mut H,
    arguments: &serde_json::Value,
) -> crate::AgentResult<serde_json::Value> {
    let patch: crate::AgentPatch = required_argument(arguments, "patch")?;
    to_value(host.preview_patch(patch)?)
}

fn commit_patch_content<H: crate::AgentHost>(
    host: &mut H,
    arguments: &serde_json::Value,
) -> crate::AgentResult<serde_json::Value> {
    let patch_id = patch_id_argument(arguments)?;
    to_value(host.commit_patch(&patch_id)?)
}

fn discard_patch_content<H: crate::AgentHost>(
    host: &mut H,
    arguments: &serde_json::Value,
) -> crate::AgentResult<serde_json::Value> {
    let patch_id = patch_id_argument(arguments)?;
    to_value(host.discard_patch(&patch_id)?)
}

fn run_content<H: crate::AgentHost>(
    host: &mut H,
    arguments: &serde_json::Value,
) -> crate::AgentResult<serde_json::Value> {
    let request = optional_run_request(arguments)?;
    if request.dry_run {
        return to_value(host.plan_run(request)?);
    }
    to_value(host.start_run(request)?)
}

fn artifact_content<H: crate::AgentHost>(
    host: &mut H,
    arguments: &serde_json::Value,
) -> crate::AgentResult<serde_json::Value> {
    let query = decode_artifact_query_arguments(arguments)?;
    to_value(host.query_artifacts(query)?)
}

/// Route a tool call into an [`crate::AgentHost`] and wrap the response in MCP wire shape.
pub fn dispatch_tool_result<H>(host: &mut H, call: McpToolCall) -> crate::AgentResult<McpToolResult>
where
    H: crate::AgentHost,
{
    let response = dispatch_tool(host, call)?;
    Ok(McpToolResult {
        content: vec![text_json(response.content)?],
        is_error: false,
    })
}

/// Resolve a resource URI from the current observation.
pub fn read_resource(
    observation: &crate::AgentObservation,
    uri: &str,
) -> crate::AgentResult<McpResourceResponse> {
    let content = match uri {
        RESOURCE_SESSION_STATE => to_value(observation)?,
        RESOURCE_PIPELINE => to_value(&observation.pipeline)?,
        RESOURCE_GRAPH => to_value(&observation.graph)?,
        RESOURCE_SELECTED_NODE => selected_node_resource(observation)?,
        RESOURCE_VALIDATION_REPORT => to_value(&observation.latest_validation)?,
        RESOURCE_LATEST_RUN => to_value(&observation.latest_run)?,
        RESOURCE_ARTIFACTS => to_value(observation.latest_run.as_ref().map(|run| &run.artifacts))?,
        RESOURCE_CONTEXT_BUNDLES => context_bundles_resource(observation)?,
        RESOURCE_EVENT_CURSOR => to_value(&observation.event_cursor)?,
        _ => return Err(unsupported(format!("unknown MCP resource '{uri}'"))),
    };

    Ok(McpResourceResponse {
        uri: uri.to_string(),
        mime_type: "application/json".to_string(),
        content,
    })
}

/// Resolve a resource URI and wrap it in MCP wire shape.
pub fn read_resource_result(
    observation: &crate::AgentObservation,
    uri: &str,
) -> crate::AgentResult<McpResourceResult> {
    let response = read_resource(observation, uri)?;
    Ok(McpResourceResult {
        contents: vec![McpResourceContents {
            uri: response.uri,
            mime_type: response.mime_type,
            text: json_text(response.content)?,
        }],
    })
}

const PIPELINE_REVIEW_MESSAGES: &[&str] = &[
    "Review the current Seaglass pipeline using seaglass_ui_observe and session resources.",
    "Identify risky transformations, validation failures, stale nodes, and safe next edits.",
];
const FAILED_RUN_MESSAGES: &[&str] = &[
    "Use seaglass://session/latest-run, validation-report, graph, and artifacts to debug the latest failed run.",
    "Prefer semantic seaglass_ui_preview_patch proposals before applying fixes.",
];
const VALIDATION_RULE_MESSAGES: &[&str] = &[
    "Inspect pipeline structure and artifact handles, then suggest validation rules as semantic agent commands.",
];
const TRANSFORMATION_MESSAGES: &[&str] = &[
    "Use selected-node and graph context to suggest safe transformation edits.",
    "Preview patches before requesting commit unless trust mode explicitly permits autonomous edits.",
];
const SAFE_PATCH_MESSAGES: &[&str] = &[
    "Review the proposed AgentPatch for scope, validation impact, run impact, and rollback safety.",
    "Do not approve patches that require direct DOM, Automerge, radio, or localStorage mutation.",
];
const SIMPLIFICATION_MESSAGES: &[&str] = &[
    "Use seaglass://session/pipeline and graph context to suggest safe pipeline simplifications.",
    "Prefer preview_patch with semantic diffs before proposing commits.",
];
const PATCH_EXPLANATION_MESSAGES: &[&str] = &[
    "Explain the patch preview's changed entities, semantic diffs, validation impact, conflict state, and expected artifact changes.",
];
const SELECTED_NODE_MESSAGES: &[&str] = &[
    "Review seaglass://session/selected-node together with artifacts, validation, and graph neighbors.",
];

/// Render a built-in MCP prompt into deterministic prompt text.
pub fn render_prompt(request: McpPromptRequest) -> crate::AgentResult<McpPromptResponse> {
    let messages = prompt_messages(&request.name)?
        .iter()
        .map(|message| (*message).to_string())
        .collect();
    Ok(McpPromptResponse {
        name: request.name,
        messages,
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "unknown prompt diagnostics allocate owned error text through non-const APIs"
    )
)]
fn prompt_messages(name: &str) -> crate::AgentResult<&'static [&'static str]> {
    match name {
        PROMPT_PIPELINE_REVIEW => Ok(PIPELINE_REVIEW_MESSAGES),
        PROMPT_FAILED_RUN_DEBUGGING => Ok(FAILED_RUN_MESSAGES),
        PROMPT_VALIDATION_RULE_GENERATION => Ok(VALIDATION_RULE_MESSAGES),
        PROMPT_TRANSFORMATION_SUGGESTION => Ok(TRANSFORMATION_MESSAGES),
        PROMPT_SAFE_PATCH_REVIEW => Ok(SAFE_PATCH_MESSAGES),
        PROMPT_PIPELINE_SIMPLIFICATION => Ok(SIMPLIFICATION_MESSAGES),
        PROMPT_PATCH_EXPLANATION => Ok(PATCH_EXPLANATION_MESSAGES),
        PROMPT_SELECTED_NODE_REVIEW => Ok(SELECTED_NODE_MESSAGES),
        _ => Err(unsupported(format!("unknown MCP prompt '{name}'"))),
    }
}

/// Render a built-in prompt and wrap it in MCP wire shape.
pub fn render_prompt_result(request: McpPromptRequest) -> crate::AgentResult<McpPromptResult> {
    let response = render_prompt(request)?;
    let messages = response
        .messages
        .into_iter()
        .map(|message| McpPromptMessage {
            role: "user".to_string(),
            content: McpPromptContent {
                content_type: "text".to_string(),
                text: message,
            },
        })
        .collect();

    Ok(McpPromptResult { messages })
}
