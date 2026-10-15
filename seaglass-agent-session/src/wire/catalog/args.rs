#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "resource rendering uses the non-const serde_json construction macro"
    )
)]
fn selected_node_resource(
    observation: &crate::AgentObservation,
) -> crate::AgentResult<serde_json::Value> {
    let selected_node_id = observation.selected_node_id.as_deref();
    let node =
        selected_node_id.and_then(|id| observation.graph.nodes.iter().find(|node| node.id == id));
    Ok(serde_json::json!({
        "selected_node_id": selected_node_id,
        "node": node,
        "detail": observation.selected_node,
    }))
}

fn context_bundles_resource(
    observation: &crate::AgentObservation,
) -> crate::AgentResult<serde_json::Value> {
    Ok(serde_json::json!({
        "selected_node_review": {
            "resources": [RESOURCE_SELECTED_NODE, RESOURCE_GRAPH, RESOURCE_VALIDATION_REPORT, RESOURCE_ARTIFACTS],
            "selected_node_id": observation.selected_node_id,
        },
        "failed_run_debugging": {
            "resources": [RESOURCE_LATEST_RUN, RESOURCE_VALIDATION_REPORT, RESOURCE_ARTIFACTS, RESOURCE_GRAPH],
            "latest_run_status": observation.latest_run.as_ref().map(|run| run.status),
        },
        "patch_review": {
            "resources": [RESOURCE_SESSION_STATE, RESOURCE_PIPELINE, RESOURCE_GRAPH],
            "revision": observation.session.revision,
        }
    }))
}

fn optional_run_request(
    arguments: &serde_json::Value,
) -> crate::AgentResult<crate::AgentRunRequest> {
    let default = crate::AgentRunRequest::default();

    if arguments.is_null()
        || arguments
            .as_object()
            .is_some_and(|object| object.is_empty())
    {
        return Ok(default);
    }
    decode_run_request(run_request_decode(arguments))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "JSON object lookup is not available through a stable const API"
    )
)]
fn run_request_decode(arguments: &serde_json::Value) -> RunRequestDecode<'_> {
    match arguments.get("request") {
        Some(request) => RunRequestDecode {
            value: request,
            path: "request",
            message: "invalid MCP argument 'request'",
        },
        None => RunRequestDecode {
            value: arguments,
            path: "params",
            message: "invalid MCP run request",
        },
    }
}

struct RunRequestDecode<'a> {
    value: &'a serde_json::Value,
    path: &'static str,
    message: &'static str,
}

fn decode_run_request(facts: RunRequestDecode<'_>) -> crate::AgentResult<crate::AgentRunRequest> {
    serde_json::from_value(facts.value.clone()).map_err(|error| crate::AgentError {
        kind: crate::AgentErrorKind::Serialization,
        message: format!("{}: {error}", facts.message),
        path: Some(facts.path.to_string()),
        entity: None,
        retryable: false,
    })
}

/// Decode one MCP artifact query without defaulting malformed present fields.
// r[impl mcp-integration.agent-artifact-query-contract-completion.scenario.transport-parity]
pub fn decode_artifact_query_arguments(
    arguments: &serde_json::Value,
) -> crate::AgentResult<crate::AgentArtifactQuery> {
    let handles: Vec<String> = required_argument(arguments, "handles")?;
    let default = crate::AgentArtifactQuery::default();
    let query = crate::AgentArtifactQuery {
        handles,
        mode: optional_argument(arguments, "mode")?
            .unwrap_or(crate::AgentArtifactQueryMode::Metadata),
        maximum_row_count: optional_argument(arguments, "row_limit")?
            .unwrap_or(default.maximum_row_count),
        byte_limit_bytes: optional_argument(arguments, "byte_limit")?
            .unwrap_or(default.byte_limit_bytes),
        cursor: optional_argument(arguments, "cursor")?,
    };
    query.validate_bounds()?;
    Ok(query)
}

fn optional_argument<T>(
    arguments: &serde_json::Value,
    field: &'static str,
) -> crate::AgentResult<Option<T>>
where
    T: for<'de> serde::Deserialize<'de>,
{
    arguments
        .get(field)
        .map(|value| {
            serde_json::from_value(value.clone()).map_err(|error| crate::AgentError {
                kind: crate::AgentErrorKind::Serialization,
                message: format!("invalid MCP argument '{field}': {error}"),
                path: Some(field.to_string()),
                entity: None,
                retryable: false,
            })
        })
        .transpose()
}

fn patch_id_argument(arguments: &serde_json::Value) -> crate::AgentResult<crate::AgentPatchId> {
    let raw: String = required_argument(arguments, "patch_id")?;
    Ok(crate::AgentPatchId(raw))
}

fn required_argument<T>(arguments: &serde_json::Value, field: &'static str) -> crate::AgentResult<T>
where
    T: for<'de> serde::Deserialize<'de>,
{
    let Some(value) = arguments.get(field) else {
        return Err(crate::AgentError::validation(
            format!("missing required MCP argument '{field}'"),
            Some(field),
        ));
    };
    serde_json::from_value(value.clone()).map_err(|err| crate::AgentError {
        kind: crate::AgentErrorKind::Serialization,
        message: format!("invalid MCP argument '{field}': {err}"),
        path: Some(field.to_string()),
        entity: None,
        retryable: false,
    })
}

fn to_value<T>(value: T) -> crate::AgentResult<serde_json::Value>
where
    T: serde::Serialize,
{
    serde_json::to_value(value).map_err(|err| crate::AgentError {
        kind: crate::AgentErrorKind::Serialization,
        message: format!("failed to serialize MCP payload: {err}"),
        path: None,
        entity: None,
        retryable: false,
    })
}

fn text_json(value: serde_json::Value) -> crate::AgentResult<McpTextContent> {
    Ok(McpTextContent {
        content_type: "text".to_string(),
        text: json_text(value)?,
    })
}

fn json_text(value: serde_json::Value) -> crate::AgentResult<String> {
    serde_json::to_string(&value).map_err(|err| crate::AgentError {
        kind: crate::AgentErrorKind::Serialization,
        message: format!("failed to serialize MCP JSON text: {err}"),
        path: None,
        entity: None,
        retryable: false,
    })
}

fn unsupported(message: String) -> crate::AgentError {
    crate::AgentError {
        kind: crate::AgentErrorKind::UnsupportedOperation,
        message,
        path: None,
        entity: None,
        retryable: false,
    }
}

struct ToolSpecParts {
    name: &'static str,
    description: &'static str,
    input_schema: serde_json::Value,
}

fn tool(parts: ToolSpecParts) -> McpToolSpec {
    McpToolSpec {
        name: parts.name.to_string(),
        description: parts.description.to_string(),
        input_schema: parts.input_schema,
    }
}

struct ResourceSpecParts {
    uri: &'static str,
    name: &'static str,
    description: &'static str,
}

fn resource(parts: ResourceSpecParts) -> McpResourceSpec {
    McpResourceSpec {
        uri: parts.uri.to_string(),
        name: parts.name.to_string(),
        description: parts.description.to_string(),
        mime_type: "application/json".to_string(),
    }
}

struct PromptSpecParts {
    name: &'static str,
    description: &'static str,
}

fn prompt(parts: PromptSpecParts) -> McpPromptSpec {
    McpPromptSpec {
        name: parts.name.to_string(),
        description: parts.description.to_string(),
    }
}

fn empty_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {}
    })
}

struct RequiredSchema {
    field: &'static str,
    description: &'static str,
}

fn required_schema(schema: RequiredSchema) -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "additionalProperties": false,
        "required": [schema.field],
        "properties": {
            schema.field: {
                "description": schema.description
            }
        }
    })
}

fn artifact_query_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["handles"],
        "properties": {
            "handles": { "type": "array", "items": { "type": "string" } },
            "mode": { "enum": ["metadata", "schema", "sample", "stats", "validation_findings", "page", "full_bounded"] },
            "row_limit": { "type": "integer", "minimum": 1 },
            "byte_limit": { "type": "integer", "minimum": 1 },
            "cursor": { "type": "string" }
        }
    })
}

fn run_request_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "additionalProperties": true,
        "properties": {
            "request": { "description": "Optional crate::AgentRunRequest payload with scope and dry_run." },
            "scope": { "description": "Optional inline AgentRunScope when not using request." },
            "dry_run": { "type": "boolean" }
        }
    })
}
