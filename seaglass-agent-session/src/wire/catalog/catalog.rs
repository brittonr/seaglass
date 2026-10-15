pub fn session_control_tools() -> Vec<McpToolSpec> {
    vec![
        tool(ToolSpecParts {
            name: TOOL_UI_OBSERVE,
            description:
                "Read a bounded crate::AgentObservation snapshot without mutating UI state.",
            input_schema: empty_schema(),
        }),
        tool(ToolSpecParts {
            name: TOOL_UI_APPLY_COMMAND,
            description:
                "Apply one semantic crate::AgentCommand through the crate::AgentHost command path.",
            input_schema: required_schema(RequiredSchema {
                field: "command",
                description: "crate::AgentCommand JSON payload.",
            }),
        }),
        tool(ToolSpecParts {
            name: TOOL_UI_PREVIEW_PATCH,
            description: "Preview an crate::AgentPatch without mutating UI state.",
            input_schema: required_schema(RequiredSchema {
                field: "patch",
                description: "crate::AgentPatch JSON payload.",
            }),
        }),
        tool(ToolSpecParts {
            name: TOOL_UI_COMMIT_PATCH,
            description: "Commit a previously previewed crate::AgentPatch by patch id.",
            input_schema: required_schema(RequiredSchema {
                field: "patch_id",
                description: "crate::AgentPatchId string.",
            }),
        }),
        tool(ToolSpecParts {
            name: TOOL_UI_DISCARD_PATCH,
            description: "Discard a previously previewed crate::AgentPatch by patch id.",
            input_schema: required_schema(RequiredSchema {
                field: "patch_id",
                description: "crate::AgentPatchId string.",
            }),
        }),
        tool(ToolSpecParts {
            name: TOOL_UI_RUN_VALIDATION,
            description: "Run host validation and return an AgentEvent/observation update.",
            input_schema: empty_schema(),
        }),
        tool(ToolSpecParts {
            name: TOOL_UI_RUN_PIPELINE,
            description: "Run or dry-plan the current pipeline through a scoped host runtime path.",
            input_schema: run_request_schema(),
        }),
        tool(ToolSpecParts {
            name: TOOL_UI_GET_ARTIFACTS,
            description:
                "Resolve one or more artifact handles with bounded schema/sample/stats/page modes.",
            input_schema: artifact_query_schema(),
        }),
    ]
}

/// Complete MCP resource catalog for the current Seaglass session.
pub fn session_resources() -> Vec<McpResourceSpec> {
    vec![
        resource(ResourceSpecParts {
            uri: RESOURCE_SESSION_STATE,
            name: "Session state",
            description: "Current bounded crate::AgentObservation snapshot.",
        }),
        resource(ResourceSpecParts {
            uri: RESOURCE_PIPELINE,
            name: "Pipeline",
            description: "Current pipeline summary and dirty/validation counts.",
        }),
        resource(ResourceSpecParts {
            uri: RESOURCE_GRAPH,
            name: "Graph",
            description: "Current graph nodes and edges.",
        }),
        resource(ResourceSpecParts {
            uri: RESOURCE_SELECTED_NODE,
            name: "Selected node",
            description: "Current selected node id and related node observation.",
        }),
        resource(ResourceSpecParts {
            uri: RESOURCE_VALIDATION_REPORT,
            name: "Validation report",
            description: "Latest validation status and finding counts.",
        }),
        resource(ResourceSpecParts {
            uri: RESOURCE_LATEST_RUN,
            name: "Latest run",
            description: "Latest run status, summary, and artifact handles.",
        }),
        resource(ResourceSpecParts {
            uri: RESOURCE_ARTIFACTS,
            name: "Artifacts",
            description: "Artifact handle namespace rooted at the latest run observation.",
        }),
        resource(ResourceSpecParts {
            uri: RESOURCE_CONTEXT_BUNDLES,
            name: "Context bundles",
            description: "Prompt-bound context bundle metadata for common agent workflows.",
        }),
        resource(ResourceSpecParts {
            uri: RESOURCE_EVENT_CURSOR,
            name: "Session events",
            description: "Current event cursor and revision metadata for reactive agents.",
        }),
    ]
}

/// Complete MCP prompt catalog for agent-assisted Seaglass workflows.
pub fn session_prompts() -> Vec<McpPromptSpec> {
    vec![
        prompt(PromptSpecParts {
            name: PROMPT_PIPELINE_REVIEW,
            description: "Review pipeline structure, validation status, and risky transformations.",
        }),
        prompt(PromptSpecParts {
            name: PROMPT_FAILED_RUN_DEBUGGING,
            description: "Debug the latest failed run using observation, validation, and artifact context.",
        }),
        prompt(PromptSpecParts {
            name: PROMPT_VALIDATION_RULE_GENERATION,
            description: "Suggest validation rules from pipeline schema and sampled artifacts.",
        }),
        prompt(PromptSpecParts {
            name: PROMPT_TRANSFORMATION_SUGGESTION,
            description: "Suggest safe transformations using current graph and selected node context.",
        }),
        prompt(PromptSpecParts {
            name: PROMPT_SAFE_PATCH_REVIEW,
            description: "Review a proposed crate::AgentPatch before commit.",
        }),
        prompt(PromptSpecParts {
            name: PROMPT_PIPELINE_SIMPLIFICATION,
            description: "Suggest safe simplifications for the current pipeline graph.",
        }),
        prompt(PromptSpecParts {
            name: PROMPT_PATCH_EXPLANATION,
            description: "Explain a patch preview's semantic diff, validation impact, and run impact.",
        }),
        prompt(PromptSpecParts {
            name: PROMPT_SELECTED_NODE_REVIEW,
            description: "Review the selected node using selected-node, artifact, validation, and graph context.",
        }),
    ]
}
