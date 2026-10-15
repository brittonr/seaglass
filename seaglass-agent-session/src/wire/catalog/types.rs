pub const TOOL_UI_OBSERVE: &str = "seaglass_ui_observe";
/// MCP tool name for applying one semantic agent command.
pub const TOOL_UI_APPLY_COMMAND: &str = "seaglass_ui_apply_command";
/// MCP tool name for non-mutating preview of an agent patch.
pub const TOOL_UI_PREVIEW_PATCH: &str = "seaglass_ui_preview_patch";
/// MCP tool name for committing a previously previewed patch.
pub const TOOL_UI_COMMIT_PATCH: &str = "seaglass_ui_commit_patch";
/// MCP tool name for discarding a previously previewed patch.
pub const TOOL_UI_DISCARD_PATCH: &str = "seaglass_ui_discard_patch";
/// MCP tool name for running host validation.
pub const TOOL_UI_RUN_VALIDATION: &str = "seaglass_ui_run_validation";
/// MCP tool name for running the pipeline through the host runtime path.
pub const TOOL_UI_RUN_PIPELINE: &str = "seaglass_ui_run_pipeline";
/// MCP tool name for resolving observation artifact handles.
pub const TOOL_UI_GET_ARTIFACTS: &str = "seaglass_ui_get_artifacts";

/// MCP resource for the current bounded observation snapshot.
pub const RESOURCE_SESSION_STATE: &str = "seaglass://session/state";
/// MCP resource for current pipeline-level metadata.
pub const RESOURCE_PIPELINE: &str = "seaglass://session/pipeline";
/// MCP resource for current graph topology.
pub const RESOURCE_GRAPH: &str = "seaglass://session/graph";
/// MCP resource for selected node details.
pub const RESOURCE_SELECTED_NODE: &str = "seaglass://session/selected-node";
/// MCP resource for latest validation findings.
pub const RESOURCE_VALIDATION_REPORT: &str = "seaglass://session/validation-report";
/// MCP resource for latest run status/log summary.
pub const RESOURCE_LATEST_RUN: &str = "seaglass://session/latest-run";
/// MCP resource namespace for artifacts.
pub const RESOURCE_ARTIFACTS: &str = "seaglass://session/artifacts";
/// MCP resource namespace for prompt-bound context bundles.
pub const RESOURCE_CONTEXT_BUNDLES: &str = "seaglass://session/context-bundles";
/// MCP resource for event cursor metadata.
pub const RESOURCE_EVENT_CURSOR: &str = "seaglass://session/events";

/// MCP prompt for reviewing a pipeline.
pub const PROMPT_PIPELINE_REVIEW: &str = "seaglass_pipeline_review";
/// MCP prompt for debugging failed runs.
pub const PROMPT_FAILED_RUN_DEBUGGING: &str = "seaglass_failed_run_debugging";
/// MCP prompt for validation-rule generation.
pub const PROMPT_VALIDATION_RULE_GENERATION: &str = "seaglass_validation_rule_generation";
/// MCP prompt for transformation suggestions.
pub const PROMPT_TRANSFORMATION_SUGGESTION: &str = "seaglass_transformation_suggestion";
/// MCP prompt for safe patch review.
pub const PROMPT_SAFE_PATCH_REVIEW: &str = "seaglass_safe_patch_review";
/// MCP prompt for simplifying a pipeline.
pub const PROMPT_PIPELINE_SIMPLIFICATION: &str = "seaglass_pipeline_simplification";
/// MCP prompt for explaining a previewed patch.
pub const PROMPT_PATCH_EXPLANATION: &str = "seaglass_patch_explanation";
/// MCP prompt for reviewing the selected node.
pub const PROMPT_SELECTED_NODE_REVIEW: &str = "seaglass_selected_node_review";

/// Transport-neutral MCP tool invocation.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct McpToolCall {
    pub name: String,
    #[serde(default = "default_arguments")]
    pub arguments: serde_json::Value,
}

/// Transport-neutral MCP tool response payload.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct McpToolResponse {
    pub content: serde_json::Value,
}

/// Transport-neutral MCP resource read request.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpResourceRead {
    pub uri: String,
}

/// Transport-neutral MCP resource response payload.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct McpResourceResponse {
    pub uri: String,
    pub mime_type: String,
    pub content: serde_json::Value,
}

/// Transport-neutral MCP prompt request.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpPromptRequest {
    pub name: String,
}

/// Transport-neutral MCP prompt response.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpPromptResponse {
    pub name: String,
    pub messages: Vec<String>,
}

/// Transport-neutral MCP tool descriptor.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct McpToolSpec {
    pub name: String,
    pub description: String,
    #[serde(rename = "inputSchema")]
    pub input_schema: serde_json::Value,
}

/// Transport-neutral MCP resource descriptor.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpResourceSpec {
    pub uri: String,
    pub name: String,
    pub description: String,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
}

/// Transport-neutral MCP prompt descriptor.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpPromptSpec {
    pub name: String,
    pub description: String,
}

/// Structured MCP-facing error converted from an agent-session failure.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpAgentError {
    pub kind: crate::AgentErrorKind,
    pub message: String,
    pub path: Option<String>,
    pub entity: Option<String>,
    pub retryable: bool,
}

/// MCP wire content block for text JSON payloads.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpTextContent {
    #[serde(rename = "type")]
    pub content_type: String,
    pub text: String,
}

/// MCP wire-shaped tool call result.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpToolResult {
    pub content: Vec<McpTextContent>,
    #[serde(rename = "isError")]
    pub is_error: bool,
}

/// MCP wire-shaped resource contents item.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpResourceContents {
    pub uri: String,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
    pub text: String,
}

/// MCP wire-shaped resource read result.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpResourceResult {
    pub contents: Vec<McpResourceContents>,
}

/// MCP wire-shaped prompt content block.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpPromptContent {
    #[serde(rename = "type")]
    pub content_type: String,
    pub text: String,
}

/// MCP wire-shaped prompt message.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpPromptMessage {
    pub role: String,
    pub content: McpPromptContent,
}

/// MCP wire-shaped prompt result.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct McpPromptResult {
    pub messages: Vec<McpPromptMessage>,
}

fn default_arguments() -> serde_json::Value {
    serde_json::json!({})
}

impl From<crate::AgentError> for McpAgentError {
    fn from(error: crate::AgentError) -> Self {
        Self {
            kind: error.kind,
            message: error.message,
            path: error.path,
            entity: error.entity,
            retryable: error.retryable,
        }
    }
}
