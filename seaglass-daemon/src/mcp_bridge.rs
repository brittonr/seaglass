//! Native MCP bridge helpers backed by Seaglass agent-session RPC.
//!
//! The bridge speaks MCP-shaped JSON-RPC at the host boundary, but routes live
//! session-control tool/resource calls through a Seaglass-owned agent-RPC
//! transport port. This keeps MCP catalog/protocol definitions transport
//! neutral while avoiding raw transport coupling in MCP hosts. JSON-RPC
//! planning remains a deterministic core; transport execution and reply mapping
//! stay in the imperative adapter.

use seaglass_agent_session::catalog_wire_owner::{
    decode_artifact_query_arguments, read_resource_result, render_prompt_result,
    session_control_tools, session_prompts, session_resources, McpAgentError, McpPromptRequest,
    McpResourceRead, McpTextContent, McpToolCall, McpToolResult, McpToolSpec,
    TOOL_UI_APPLY_COMMAND, TOOL_UI_COMMIT_PATCH, TOOL_UI_DISCARD_PATCH, TOOL_UI_GET_ARTIFACTS,
    TOOL_UI_OBSERVE, TOOL_UI_PREVIEW_PATCH, TOOL_UI_RUN_PIPELINE, TOOL_UI_RUN_VALIDATION,
};
use seaglass_agent_session::model_owner::{
    AgentError, AgentErrorKind, AgentObservation, AgentPatchId, AgentResult, AgentRunRequest,
    AgentRunScope,
};
use seaglass_agent_session::native_wire_owner::{
    AgentRpcCall, AgentRpcOutcome, AgentRpcReply, AgentRpcRequest, AgentRpcSuccess,
};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::agent_rpc_client::AgentRpcTransport;
use crate::ports::{
    AttachSessionRequest, DaemonSessionRpcCall, DaemonSessionRpcOutcome, DaemonSessionRpcReply,
    DaemonSessionRpcRequest, DaemonSessionRpcSuccess, LivePreviewRequest,
    TOOL_EVALUATE_LIVE_PREVIEW, TOOL_PROCESS_PORTS_ATTACH, TOOL_PROCESS_PORTS_DETACH,
    TOOL_PROCESS_PORTS_DISCOVER, TOOL_PROCESS_PORTS_LIST, TOOL_PROCESS_PORTS_RELOAD,
};

/// MCP JSON-RPC protocol version advertised by this native stdio bridge.
pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

const JSONRPC_INVALID_REQUEST_CODE: i64 = -32600;
const JSONRPC_METHOD_NOT_FOUND_CODE: i64 = -32601;
const JSONRPC_INVALID_PARAMS_CODE: i64 = -32602;
const REQUEST_COUNTER_INCREMENT: u64 = 1;

/// Deterministic request plan for one MCP JSON-RPC message.
#[derive(Debug, Clone)]
pub struct McpJsonRpcPlan {
    pub next_request_counter: u64,
    pub action: McpJsonRpcAction,
}

/// Effect boundary selected by the MCP protocol planner.
#[derive(Debug, Clone)]
pub enum McpJsonRpcAction {
    NoResponse,
    ImmediateResponse(Value),
    AgentRpcToolCall {
        id: Option<Value>,
        request: AgentRpcRequest,
    },
    ProcessPortRpcToolCall {
        id: Option<Value>,
        request: DaemonSessionRpcRequest,
    },
    AgentRpcResourceRead {
        id: Option<Value>,
        read: McpResourceRead,
        request: AgentRpcRequest,
    },
}

/// Pure protocol core: convert an MCP JSON-RPC message into a response or RPC request plan.
pub fn plan_mcp_jsonrpc_message(
    message: Value,
    request_counter: u64,
) -> AgentResult<McpJsonRpcPlan> {
    if !message.is_object() {
        return Ok(immediate_plan(
            request_counter,
            error_response(
                None,
                JSONRPC_INVALID_REQUEST_CODE,
                "MCP request must be a JSON object",
                None,
            ),
        ));
    }

    let id = message.get("id").cloned();
    if !is_valid_jsonrpc_id(&id) {
        return Ok(immediate_plan(
            request_counter,
            error_response(
                None,
                JSONRPC_INVALID_REQUEST_CODE,
                "MCP request id must be a string, number, or null",
                None,
            ),
        ));
    }

    let Some(method) = message.get("method").and_then(Value::as_str) else {
        return Ok(immediate_plan(
            request_counter,
            error_response(
                id,
                JSONRPC_INVALID_REQUEST_CODE,
                "MCP request is missing method",
                None,
            ),
        ));
    };
    if id.is_none() && method == "notifications/initialized" {
        return Ok(McpJsonRpcPlan {
            next_request_counter: request_counter,
            action: McpJsonRpcAction::NoResponse,
        });
    }

    let params = message.get("params").cloned().unwrap_or(Value::Null);
    match method {
        "initialize" => Ok(success_plan(request_counter, id, initialize_result())),
        "ping" => Ok(success_plan(request_counter, id, json!({}))),
        "tools/list" => Ok(success_plan(
            request_counter,
            id,
            json!({ "tools": daemon_mcp_tools() }),
        )),
        "resources/list" => Ok(success_plan(
            request_counter,
            id,
            json!({ "resources": session_resources() }),
        )),
        "prompts/list" => Ok(success_plan(
            request_counter,
            id,
            json!({ "prompts": session_prompts() }),
        )),
        "tools/call" => plan_tool_call(request_counter, id, params),
        "resources/read" => plan_resource_read(request_counter, id, params),
        "prompts/get" => plan_prompt_get(request_counter, id, params),
        _ => Ok(immediate_plan(
            request_counter,
            error_response(
                id,
                JSONRPC_METHOD_NOT_FOUND_CODE,
                format!("unsupported MCP method '{method}'"),
                None,
            ),
        )),
    }
}

/// Handle one MCP JSON-RPC message. Notifications return `Ok(None)`.
pub async fn handle_mcp_jsonrpc_message<T>(
    transport: &T,
    request_counter: &mut u64,
    message: Value,
) -> AgentResult<Option<Value>>
where
    T: AgentRpcTransport + ?Sized,
{
    let plan = plan_mcp_jsonrpc_message(message, *request_counter)?;
    *request_counter = plan.next_request_counter;
    execute_mcp_jsonrpc_plan(transport, plan.action).await
}

async fn execute_mcp_jsonrpc_plan<T>(
    transport: &T,
    action: McpJsonRpcAction,
) -> AgentResult<Option<Value>>
where
    T: AgentRpcTransport + ?Sized,
{
    match action {
        McpJsonRpcAction::NoResponse => Ok(None),
        McpJsonRpcAction::ImmediateResponse(response) => Ok(Some(response)),
        McpJsonRpcAction::AgentRpcToolCall { id, request } => {
            let reply = transport.send_agent_rpc_request(request).await?;
            let result = to_json(tool_result_from_reply(reply)?)?;
            Ok(Some(success_response(id, result)))
        }
        McpJsonRpcAction::ProcessPortRpcToolCall { id, request } => {
            let reply = transport.send_process_port_rpc_request(request).await?;
            let result = to_json(tool_result_from_process_port_reply(reply)?)?;
            Ok(Some(success_response(id, result)))
        }
        McpJsonRpcAction::AgentRpcResourceRead { id, read, request } => {
            let reply = transport.send_agent_rpc_request(request).await?;
            let observation = observation_from_reply(reply)?;
            match read_resource_result(&observation, &read.uri) {
                Ok(result) => Ok(Some(success_response(id, to_json(result)?))),
                Err(error) => Ok(Some(agent_error_response(
                    id,
                    JSONRPC_INVALID_PARAMS_CODE,
                    error,
                ))),
            }
        }
    }
}

fn plan_tool_call(
    request_counter: u64,
    id: Option<Value>,
    params: Value,
) -> AgentResult<McpJsonRpcPlan> {
    let call: McpToolCall = match from_params(params) {
        Ok(call) => call,
        Err(error) => {
            return Ok(agent_error_plan(
                request_counter,
                id,
                JSONRPC_INVALID_PARAMS_CODE,
                error,
            ));
        }
    };
    if let Some(port_call_result) = try_tool_to_process_port_rpc_call(&call) {
        let port_call = match port_call_result {
            Ok(port_call) => port_call,
            Err(error) => {
                return Ok(agent_error_plan(
                    request_counter,
                    id,
                    JSONRPC_INVALID_PARAMS_CODE,
                    error,
                ));
            }
        };
        let (next_request_counter, request_id) = next_agent_request_parts(request_counter, &id)?;
        return Ok(McpJsonRpcPlan {
            next_request_counter,
            action: McpJsonRpcAction::ProcessPortRpcToolCall {
                id,
                request: DaemonSessionRpcRequest::new(request_id, port_call),
            },
        });
    }
    let rpc_call = match tool_to_rpc_call(call) {
        Ok(rpc_call) => rpc_call,
        Err(error) => {
            return Ok(agent_error_plan(
                request_counter,
                id,
                JSONRPC_INVALID_PARAMS_CODE,
                error,
            ));
        }
    };
    let (next_request_counter, request_id) = next_agent_request_parts(request_counter, &id)?;
    Ok(McpJsonRpcPlan {
        next_request_counter,
        action: McpJsonRpcAction::AgentRpcToolCall {
            id,
            request: AgentRpcRequest::new(request_id, rpc_call),
        },
    })
}

fn plan_resource_read(
    request_counter: u64,
    id: Option<Value>,
    params: Value,
) -> AgentResult<McpJsonRpcPlan> {
    let read: McpResourceRead = match from_params(params) {
        Ok(read) => read,
        Err(error) => {
            return Ok(agent_error_plan(
                request_counter,
                id,
                JSONRPC_INVALID_PARAMS_CODE,
                error,
            ));
        }
    };
    let (next_request_counter, request_id) = next_agent_request_parts(request_counter, &id)?;
    Ok(McpJsonRpcPlan {
        next_request_counter,
        action: McpJsonRpcAction::AgentRpcResourceRead {
            id,
            read,
            request: AgentRpcRequest::new(request_id, AgentRpcCall::Observe),
        },
    })
}

fn plan_prompt_get(
    request_counter: u64,
    id: Option<Value>,
    params: Value,
) -> AgentResult<McpJsonRpcPlan> {
    let request: McpPromptRequest = match from_params(params) {
        Ok(request) => request,
        Err(error) => {
            return Ok(agent_error_plan(
                request_counter,
                id,
                JSONRPC_INVALID_PARAMS_CODE,
                error,
            ));
        }
    };
    match render_prompt_result(request) {
        Ok(result) => Ok(success_plan(request_counter, id, to_json(result)?)),
        Err(error) => Ok(agent_error_plan(
            request_counter,
            id,
            JSONRPC_INVALID_PARAMS_CODE,
            error,
        )),
    }
}

fn success_plan(request_counter: u64, id: Option<Value>, result: Value) -> McpJsonRpcPlan {
    immediate_plan(request_counter, success_response(id, result))
}

fn agent_error_plan(
    request_counter: u64,
    id: Option<Value>,
    code: i64,
    error: AgentError,
) -> McpJsonRpcPlan {
    immediate_plan(request_counter, agent_error_response(id, code, error))
}

fn immediate_plan(request_counter: u64, response: Value) -> McpJsonRpcPlan {
    McpJsonRpcPlan {
        next_request_counter: request_counter,
        action: McpJsonRpcAction::ImmediateResponse(response),
    }
}

/// Convert a transport-neutral MCP tool call into the native agent-RPC call set.
pub fn tool_to_rpc_call(call: McpToolCall) -> AgentResult<AgentRpcCall> {
    match call.name.as_str() {
        TOOL_UI_OBSERVE => Ok(AgentRpcCall::Observe),
        TOOL_UI_APPLY_COMMAND => Ok(AgentRpcCall::ApplyCommand {
            command: required_argument(&call.arguments, "command")?,
        }),
        TOOL_UI_PREVIEW_PATCH => Ok(AgentRpcCall::PreviewPatch {
            patch: required_argument(&call.arguments, "patch")?,
        }),
        TOOL_UI_COMMIT_PATCH => Ok(AgentRpcCall::CommitPatch {
            patch_id: AgentPatchId(required_argument(&call.arguments, "patch_id")?),
        }),
        TOOL_UI_DISCARD_PATCH => Ok(AgentRpcCall::DiscardPatch {
            patch_id: AgentPatchId(required_argument(&call.arguments, "patch_id")?),
        }),
        TOOL_UI_RUN_VALIDATION => Ok(AgentRpcCall::RunValidation),
        TOOL_UI_RUN_PIPELINE => {
            let request = optional_run_request(&call.arguments)?;
            if request.dry_run {
                Ok(AgentRpcCall::PlanRun { request })
            } else {
                Ok(AgentRpcCall::StartRun { request })
            }
        }
        TOOL_UI_GET_ARTIFACTS => {
            let query = decode_artifact_query_arguments(&call.arguments)?;
            Ok(AgentRpcCall::GetArtifacts {
                handles: query.handles,
                mode: query.mode,
                row_limit: Some(query.maximum_row_count),
                byte_limit: Some(query.byte_limit_bytes),
                cursor: query.cursor,
            })
        }
        _ => Err(unsupported(format!("unknown MCP tool '{}'", call.name))),
    }
}

/// Convert a native agent-RPC reply into MCP's `tools/call` result shape.
pub fn tool_result_from_reply(reply: AgentRpcReply) -> AgentResult<McpToolResult> {
    match reply.outcome {
        AgentRpcOutcome::Ok { result } => Ok(McpToolResult {
            content: vec![text_json(success_to_value(*result)?)?],
            is_error: false,
        }),
        AgentRpcOutcome::Error { error } => Ok(McpToolResult {
            content: vec![text_json(to_json(McpAgentError::from(error))?)?],
            is_error: true,
        }),
    }
}

/// Convert a daemon process-port RPC reply into MCP's `tools/call` result shape.
pub fn tool_result_from_process_port_reply(
    reply: DaemonSessionRpcReply,
) -> AgentResult<McpToolResult> {
    match reply.outcome {
        DaemonSessionRpcOutcome::Ok { result } => Ok(McpToolResult {
            content: vec![text_json(process_port_success_to_value(*result)?)?],
            is_error: false,
        }),
        DaemonSessionRpcOutcome::Error { error } => Ok(McpToolResult {
            content: vec![text_json(to_json(McpAgentError::from(error))?)?],
            is_error: true,
        }),
    }
}

fn process_port_success_to_value(success: DaemonSessionRpcSuccess) -> AgentResult<Value> {
    match success {
        DaemonSessionRpcSuccess::ProviderCatalog(catalog) => to_json(catalog),
        DaemonSessionRpcSuccess::Detached(detached) => to_json(detached),
        DaemonSessionRpcSuccess::DiscoveredPorts(discovered) => to_json(discovered),
        DaemonSessionRpcSuccess::ReloadedPorts(reloaded) => to_json(reloaded),
        DaemonSessionRpcSuccess::LivePreview(preview) => to_json(preview),
        DaemonSessionRpcSuccess::SchemaProfile(profile) => to_json(profile),
        DaemonSessionRpcSuccess::SynthesizedPipeline(synthesized) => to_json(synthesized),
        DaemonSessionRpcSuccess::TableDiff(diff) => to_json(diff),
    }
}

fn try_tool_to_process_port_rpc_call(
    call: &McpToolCall,
) -> Option<AgentResult<DaemonSessionRpcCall>> {
    match call.name.as_str() {
        TOOL_PROCESS_PORTS_ATTACH => Some(
            serde_json::from_value::<AttachSessionRequest>(call.arguments.clone())
                .map(DaemonSessionRpcCall::ProcessPortsAttach)
                .map_err(|error| AgentError {
                    kind: AgentErrorKind::Serialization,
                    message: format!(
                        "invalid MCP arguments for '{TOOL_PROCESS_PORTS_ATTACH}': {error}"
                    ),
                    path: Some("arguments".to_string()),
                    entity: None,
                    retryable: false,
                }),
        ),
        TOOL_PROCESS_PORTS_DETACH => Some(Ok(DaemonSessionRpcCall::ProcessPortsDetach)),
        TOOL_PROCESS_PORTS_LIST => Some(Ok(DaemonSessionRpcCall::ProcessPortsList)),
        TOOL_PROCESS_PORTS_DISCOVER => Some(Ok(DaemonSessionRpcCall::ProcessPortsDiscover)),
        TOOL_PROCESS_PORTS_RELOAD => Some(Ok(DaemonSessionRpcCall::ProcessPortsReload)),
        TOOL_EVALUATE_LIVE_PREVIEW => Some(parse_live_preview_arguments(&call.arguments)),
        crate::workbench::TOOL_PROFILE_SCHEMA => Some(parse_workbench_arguments::<
            crate::workbench::SchemaProfileRequest,
        >(
            &call.arguments,
            crate::workbench::TOOL_PROFILE_SCHEMA,
            DaemonSessionRpcCall::ProfileSchema,
        )),
        crate::workbench::TOOL_SYNTHESIZE_PIPELINE => Some(parse_workbench_arguments::<
            crate::workbench::SynthesizePipelineRequest,
        >(
            &call.arguments,
            crate::workbench::TOOL_SYNTHESIZE_PIPELINE,
            DaemonSessionRpcCall::SynthesizePipeline,
        )),
        crate::workbench::TOOL_DIFF_TABLES => Some(parse_workbench_arguments::<
            crate::workbench::TableDiffRequest,
        >(
            &call.arguments,
            crate::workbench::TOOL_DIFF_TABLES,
            DaemonSessionRpcCall::DiffTables,
        )),
        _ => None,
    }
}

fn parse_workbench_arguments<T: DeserializeOwned>(
    arguments: &Value,
    tool_name: &str,
    wrap: fn(T) -> DaemonSessionRpcCall,
) -> AgentResult<DaemonSessionRpcCall> {
    serde_json::from_value::<T>(arguments.clone())
        .map(wrap)
        .map_err(|error| AgentError {
            kind: AgentErrorKind::Serialization,
            message: format!("invalid MCP arguments for '{tool_name}': {error}"),
            path: Some("arguments".to_string()),
            entity: None,
            retryable: false,
        })
}

fn parse_live_preview_arguments(arguments: &Value) -> AgentResult<DaemonSessionRpcCall> {
    if arguments.is_null() {
        return Ok(DaemonSessionRpcCall::EvaluateLivePreview(
            LivePreviewRequest::default(),
        ));
    }
    serde_json::from_value::<LivePreviewRequest>(arguments.clone())
        .map(DaemonSessionRpcCall::EvaluateLivePreview)
        .map_err(|error| AgentError {
            kind: AgentErrorKind::Serialization,
            message: format!("invalid MCP arguments for '{TOOL_EVALUATE_LIVE_PREVIEW}': {error}"),
            path: Some("arguments".to_string()),
            entity: None,
            retryable: false,
        })
}

fn daemon_mcp_tools() -> Vec<McpToolSpec> {
    let mut tools = session_control_tools();
    tools.push(McpToolSpec {
        name: TOOL_PROCESS_PORTS_ATTACH.to_string(),
        description: "Attach host-authorized process-port config JSON paths (persistent_ndjson)"
            .to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "config_paths": {
                    "type": "array",
                    "items": { "type": "string" }
                }
            },
            "required": ["config_paths"]
        }),
    });
    tools.push(McpToolSpec {
        name: TOOL_PROCESS_PORTS_DETACH.to_string(),
        description: "Detach currently attached host-authorized process-port workers".to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {}
        }),
    });
    tools.push(McpToolSpec {
        name: TOOL_PROCESS_PORTS_LIST.to_string(),
        description: "List attached provider manifests, endpoints, capabilities, and concrete TableSchema columns".to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {}
        }),
    });
    tools.push(McpToolSpec {
        name: TOOL_PROCESS_PORTS_DISCOVER.to_string(),
        description: "Discover host-authorized *.process-port.{json,ncl} descriptors and live BLAKE3 binary attestation statuses".to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {}
        }),
    });
    tools.push(McpToolSpec {
        name: TOOL_PROCESS_PORTS_RELOAD.to_string(),
        description: "Atomically reload currently attached host-authorized process ports while re-verifying executable_blake3 pins".to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {}
        }),
    });
    tools.push(McpToolSpec {
        name: TOOL_EVALUATE_LIVE_PREVIEW.to_string(),
        description: "Evaluate a live pipeline preview returning bounded rows and cell-pinned redacted diagnostics".to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "pipeline_source": { "type": "string" },
                "input_csv": { "type": "string" },
                "input_rows": { "type": "array", "items": { "type": "object" } },
                "dry_run": { "type": "boolean" },
                "max_rows": { "type": "integer", "minimum": 1 }
            }
        }),
    });
    tools.extend(crate::workbench::ai_mcp_tool_specs());
    tools
}

fn initialize_result() -> Value {
    json!({
        "protocolVersion": MCP_PROTOCOL_VERSION,
        "capabilities": {
            "tools": {},
            "resources": {},
            "prompts": {}
        },
        "serverInfo": {
            "name": "seaglass-mcp-bridge",
            "version": env!("CARGO_PKG_VERSION")
        }
    })
}

fn observation_from_reply(reply: AgentRpcReply) -> AgentResult<AgentObservation> {
    match reply.outcome {
        AgentRpcOutcome::Ok { result } => match *result {
            AgentRpcSuccess::Observation(observation) => Ok(*observation),
            other => Err(unsupported(format!(
                "agent RPC observe returned unexpected payload {other:?}"
            ))),
        },
        AgentRpcOutcome::Error { error } => Err(error),
    }
}

fn next_agent_request_parts(
    counter: u64,
    jsonrpc_id: &Option<Value>,
) -> AgentResult<(u64, String)> {
    let next_counter = counter
        .checked_add(REQUEST_COUNTER_INCREMENT)
        .ok_or_else(|| {
            AgentError::validation(
                "MCP bridge request counter overflow",
                Some("request_counter"),
            )
        })?;
    Ok((next_counter, agent_request_id(next_counter, jsonrpc_id)))
}

fn agent_request_id(counter: u64, jsonrpc_id: &Option<Value>) -> String {
    match jsonrpc_id {
        Some(Value::String(id)) if !id.is_empty() => format!("mcp-{id}"),
        Some(Value::Number(id)) => format!("mcp-{id}"),
        _ => format!("mcp-{counter}"),
    }
}

fn is_valid_jsonrpc_id(id: &Option<Value>) -> bool {
    match id {
        None => true,
        Some(Value::String(_)) => true,
        Some(Value::Number(_)) => true,
        Some(Value::Null) => true,
        Some(Value::Bool(_)) => false,
        Some(Value::Array(_)) => false,
        Some(Value::Object(_)) => false,
    }
}

fn success_to_value(success: AgentRpcSuccess) -> AgentResult<Value> {
    match success {
        AgentRpcSuccess::Observation(observation) => to_json(observation),
        AgentRpcSuccess::Event(event) => to_json(event),
        AgentRpcSuccess::PatchPreview(preview) => to_json(preview),
        AgentRpcSuccess::RunPlan(plan) => to_json(plan),
        AgentRpcSuccess::Artifacts(artifacts) => to_json(artifacts),
    }
}

fn success_response(id: Option<Value>, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id.unwrap_or(Value::Null),
        "result": result
    })
}

fn error_response(
    id: Option<Value>,
    code: i64,
    message: impl Into<String>,
    data: Option<Value>,
) -> Value {
    let mut error = json!({
        "code": code,
        "message": message.into()
    });
    if let Some(data) = data {
        error["data"] = data;
    }
    json!({
        "jsonrpc": "2.0",
        "id": id.unwrap_or(Value::Null),
        "error": error
    })
}

fn agent_error_response(id: Option<Value>, code: i64, error: AgentError) -> Value {
    error_response(
        id,
        code,
        error.to_string(),
        Some(
            to_json(McpAgentError::from(error)).unwrap_or_else(|serialize_error| {
                json!({
                    "kind": "Serialization",
                    "message": serialize_error.to_string(),
                    "retryable": false
                })
            }),
        ),
    )
}

fn from_params<T>(params: Value) -> AgentResult<T>
where
    T: DeserializeOwned,
{
    serde_json::from_value(params).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("invalid MCP params: {error}"),
        path: Some("params".to_string()),
        entity: None,
        retryable: false,
    })
}

fn optional_run_request(arguments: &Value) -> AgentResult<AgentRunRequest> {
    if arguments.is_null()
        || arguments
            .as_object()
            .is_some_and(|object| object.is_empty())
    {
        return Ok(empty_run_request());
    }
    assert!(arguments.is_object());
    let has_request_argument = arguments.get("request").is_some();
    if !has_request_argument {
        assert!(arguments.get("scope").is_some());
    }
    if let Some(request) = arguments.get("request") {
        return serde_json::from_value(request.clone()).map_err(|error| AgentError {
            kind: AgentErrorKind::Serialization,
            message: format!("invalid MCP argument 'request': {error}"),
            path: Some("request".to_string()),
            entity: None,
            retryable: false,
        });
    }
    serde_json::from_value(arguments.clone()).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("invalid MCP run request: {error}"),
        path: Some("params".to_string()),
        entity: None,
        retryable: false,
    })
}

fn empty_run_request() -> AgentRunRequest {
    AgentRunRequest {
        scope: AgentRunScope::FullPipeline,
        dry_run: false,
    }
}

fn required_argument<T>(arguments: &Value, field: &'static str) -> AgentResult<T>
where
    T: DeserializeOwned,
{
    let Some(value) = arguments.get(field) else {
        return Err(AgentError::validation(
            format!("missing required MCP argument '{field}'"),
            Some(field),
        ));
    };
    serde_json::from_value(value.clone()).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("invalid MCP argument '{field}': {error}"),
        path: Some(field.to_string()),
        entity: None,
        retryable: false,
    })
}

fn to_json<T>(value: T) -> AgentResult<Value>
where
    T: serde::Serialize,
{
    serde_json::to_value(value).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("failed to serialize MCP bridge payload: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })
}

fn text_json(value: Value) -> AgentResult<McpTextContent> {
    Ok(McpTextContent {
        content_type: "text".to_string(),
        text: serde_json::to_string(&value).map_err(|error| AgentError {
            kind: AgentErrorKind::Serialization,
            message: format!("failed to encode MCP text JSON: {error}"),
            path: None,
            entity: None,
            retryable: false,
        })?,
    })
}

fn unsupported(message: String) -> AgentError {
    AgentError {
        kind: AgentErrorKind::UnsupportedOperation,
        message,
        path: None,
        entity: None,
        retryable: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use crate::agent_rpc_client::{ProcessPortTransportFuture, TransportFuture};
    use seaglass_agent_session::catalog_wire_owner::{PROMPT_SAFE_PATCH_REVIEW, RESOURCE_PIPELINE};
    use seaglass_agent_session::model_owner::{
        AgentActionKind, AgentArtifactObservation, AgentAvailableAction, AgentObservation,
        AgentPermission, AgentPolicy, AgentSessionObservation, AgentTrustMode, AuditObservation,
        GraphObservation, NodeObservation, PipelineObservation, RunObservation, RunStatus,
    };
    use seaglass_agent_session::native_wire_owner::{AgentRpcSuccess, AGENT_RPC_PROTOCOL_VERSION};

    const JSONRPC_TRANSPORT_PORT_ID: &str = "transport-port";
    const JSONRPC_RESOURCE_PORT_ID: &str = "resource-port";
    const JSONRPC_MISSING_METHOD_ID: &str = "missing-method";
    const TRANSPORT_PORT_REQUEST_ID: &str = "mcp-transport-port";
    const RESOURCE_PORT_REQUEST_ID: &str = "mcp-resource-port";
    const INITIALIZE_RESPONSE_ID: u64 = 1;
    const INITIAL_REQUEST_COUNTER: u64 = 0;
    const NEXT_REQUEST_COUNTER: u64 = 1;
    const EXPECTED_RPC_REQUESTS: usize = 1;
    const FIRST_RPC_REQUEST_INDEX: usize = 0;
    const SAMPLE_NODE_COUNT: u32 = 1;
    const SAMPLE_EDGE_COUNT: u32 = 0;
    const SAMPLE_DIRTY_NODE_COUNT: u32 = 0;
    const SAMPLE_TRANSFORMATION_COUNT: u32 = 0;
    const SAMPLE_VALIDATION_COUNT: u32 = 0;
    const SAMPLE_ARTIFACT_COUNT: u32 = 1;
    const SAMPLE_NODE_ID: &str = "node_a";
    const SAMPLE_NODE_NAME: &str = "Node A";
    const SAMPLE_NODE_KIND: &str = "input";
    const SAMPLE_PIPELINE_SUMMARY: &str = "1 node";
    const SAMPLE_RUN_SUMMARY: &str = "ok";
    const SAMPLE_ARTIFACT_HANDLE: &str = "latest:node_a:output";
    const SAMPLE_ARTIFACT_KIND: &str = "node_output";
    const SAMPLE_ARTIFACT_SUMMARY: &str = "node_a output";
    const SAMPLE_ARTIFACT_MIME: &str = "application/json";

    struct FakeAgentRpcTransport {
        replies: Mutex<Vec<AgentResult<AgentRpcReply>>>,
        requests: Mutex<Vec<AgentRpcRequest>>,
        port_replies: Mutex<Vec<AgentResult<DaemonSessionRpcReply>>>,
        port_requests: Mutex<Vec<DaemonSessionRpcRequest>>,
    }

    impl FakeAgentRpcTransport {
        fn with_replies(replies: Vec<AgentResult<AgentRpcReply>>) -> Self {
            Self {
                replies: Mutex::new(replies),
                requests: Mutex::new(Vec::new()),
                port_replies: Mutex::new(Vec::new()),
                port_requests: Mutex::new(Vec::new()),
            }
        }

        fn with_port_replies(port_replies: Vec<AgentResult<DaemonSessionRpcReply>>) -> Self {
            Self {
                replies: Mutex::new(Vec::new()),
                requests: Mutex::new(Vec::new()),
                port_replies: Mutex::new(port_replies),
                port_requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<AgentRpcRequest> {
            self.requests
                .lock()
                .expect("fake transport requests lock")
                .clone()
        }

        fn port_requests(&self) -> Vec<DaemonSessionRpcRequest> {
            self.port_requests
                .lock()
                .expect("fake transport port requests lock")
                .clone()
        }
    }

    impl AgentRpcTransport for FakeAgentRpcTransport {
        fn send_agent_rpc_request(&self, request: AgentRpcRequest) -> TransportFuture<'_> {
            Box::pin(async move {
                self.requests
                    .lock()
                    .expect("fake transport requests lock")
                    .push(request);
                self.replies
                    .lock()
                    .expect("fake transport replies lock")
                    .pop()
                    .expect("fake transport reply")
            })
        }

        fn send_process_port_rpc_request(
            &self,
            request: DaemonSessionRpcRequest,
        ) -> ProcessPortTransportFuture<'_> {
            Box::pin(async move {
                self.port_requests
                    .lock()
                    .expect("fake transport port requests lock")
                    .push(request);
                self.port_replies
                    .lock()
                    .expect("fake transport port replies lock")
                    .pop()
                    .expect("fake transport port reply")
            })
        }
    }

    fn artifact_reply(request_id: &str) -> AgentRpcReply {
        AgentRpcReply {
            request_id: request_id.to_string(),
            protocol_version: AGENT_RPC_PROTOCOL_VERSION,
            outcome: AgentRpcOutcome::Ok {
                result: Box::new(AgentRpcSuccess::Artifacts(Vec::new())),
            },
        }
    }

    fn observation_reply(request_id: &str) -> AgentRpcReply {
        AgentRpcReply {
            request_id: request_id.to_string(),
            protocol_version: AGENT_RPC_PROTOCOL_VERSION,
            outcome: AgentRpcOutcome::Ok {
                result: Box::new(AgentRpcSuccess::Observation(Box::new(sample_observation()))),
            },
        }
    }

    fn agent_rpc_error_reply(request_id: &str, error: AgentError) -> AgentRpcReply {
        AgentRpcReply {
            request_id: request_id.to_string(),
            protocol_version: AGENT_RPC_PROTOCOL_VERSION,
            outcome: AgentRpcOutcome::Error { error },
        }
    }

    fn mapped_transport_failure() -> AgentError {
        AgentError {
            kind: AgentErrorKind::Execution,
            message: "agent RPC adapter failure".to_string(),
            path: Some("agent_rpc_transport".to_string()),
            entity: None,
            retryable: true,
        }
    }

    fn transport_port_tool_call_message() -> Value {
        json!({
            "jsonrpc": "2.0",
            "id": JSONRPC_TRANSPORT_PORT_ID,
            "method": "tools/call",
            "params": {
                "name": TOOL_UI_GET_ARTIFACTS,
                "arguments": { "handles": [] }
            }
        })
    }

    fn resource_port_read_message() -> Value {
        json!({
            "jsonrpc": "2.0",
            "id": JSONRPC_RESOURCE_PORT_ID,
            "method": "resources/read",
            "params": { "uri": RESOURCE_PIPELINE }
        })
    }

    fn plan_immediate_response(message: Value) -> Value {
        let plan = plan_mcp_jsonrpc_message(message, INITIAL_REQUEST_COUNTER)
            .expect("MCP bridge should produce a deterministic plan");
        assert_eq!(plan.next_request_counter, INITIAL_REQUEST_COUNTER);
        let McpJsonRpcAction::ImmediateResponse(response) = plan.action else {
            panic!("expected immediate response plan");
        };
        response
    }

    fn assert_jsonrpc_error(response: &Value, code: i64, expected_message: &str) {
        assert_eq!(response["error"]["code"], code);
        assert!(response["error"]["message"]
            .as_str()
            .expect("error message is text")
            .contains(expected_message));
    }

    fn sample_observation() -> AgentObservation {
        AgentObservation {
            session: AgentSessionObservation::default(),
            project: None,
            selected_node_id: Some(SAMPLE_NODE_ID.to_string()),
            selected_node: None,
            graph: GraphObservation {
                node_count: SAMPLE_NODE_COUNT,
                edge_count: SAMPLE_EDGE_COUNT,
                nodes: vec![NodeObservation {
                    id: SAMPLE_NODE_ID.to_string(),
                    name: Some(SAMPLE_NODE_NAME.to_string()),
                    kind: Some(SAMPLE_NODE_KIND.to_string()),
                    transformation_count: SAMPLE_TRANSFORMATION_COUNT,
                    validation_count: SAMPLE_VALIDATION_COUNT,
                }],
            },
            pipeline: PipelineObservation {
                node_count: SAMPLE_NODE_COUNT,
                dirty_node_count: SAMPLE_DIRTY_NODE_COUNT,
                has_input_data: true,
                summary: Some(SAMPLE_PIPELINE_SUMMARY.to_string()),
            },
            latest_validation: None,
            latest_run: Some(RunObservation {
                status: RunStatus::Succeeded,
                run_id: None,
                summary: Some(SAMPLE_RUN_SUMMARY.to_string()),
                scope: None,
                progress: None,
                artifact_count: SAMPLE_ARTIFACT_COUNT,
                artifacts: vec![AgentArtifactObservation {
                    handle: SAMPLE_ARTIFACT_HANDLE.to_string(),
                    kind: SAMPLE_ARTIFACT_KIND.to_string(),
                    summary: Some(SAMPLE_ARTIFACT_SUMMARY.to_string()),
                    node_id: Some(SAMPLE_NODE_ID.to_string()),
                    mime_type: Some(SAMPLE_ARTIFACT_MIME.to_string()),
                    row_count: None,
                    byte_count: None,
                }],
            }),
            available_actions: vec![AgentAvailableAction {
                kind: AgentActionKind::Observe,
                reason: None,
            }],
            denied_actions: Vec::new(),
            policy: AgentPolicy {
                permissions: vec![AgentPermission::Observe],
                trust_mode: AgentTrustMode::ReadOnly,
            },
            audit: AuditObservation::default(),
            event_cursor: None,
        }
    }

    #[test]
    fn mcp_jsonrpc_plan_maps_tool_call_to_agent_rpc_request_without_transport() {
        let plan =
            plan_mcp_jsonrpc_message(transport_port_tool_call_message(), INITIAL_REQUEST_COUNTER)
                .expect("MCP bridge should plan transport-backed tool call");

        assert_eq!(plan.next_request_counter, NEXT_REQUEST_COUNTER);
        let McpJsonRpcAction::AgentRpcToolCall { id, request } = plan.action else {
            panic!("expected agent RPC tool call plan");
        };
        assert_eq!(id.as_ref(), Some(&json!(JSONRPC_TRANSPORT_PORT_ID)));
        assert_eq!(request.request_id, TRANSPORT_PORT_REQUEST_ID);
        assert!(matches!(request.call, AgentRpcCall::GetArtifacts { .. }));
    }

    #[test]
    fn mcp_jsonrpc_plan_returns_catalog_responses_without_transport() {
        let initialize = plan_immediate_response(json!({
            "jsonrpc": "2.0",
            "id": "initialize",
            "method": "initialize"
        }));
        assert_eq!(
            initialize["result"]["protocolVersion"],
            MCP_PROTOCOL_VERSION
        );

        let ping = plan_immediate_response(json!({
            "jsonrpc": "2.0",
            "id": "ping",
            "method": "ping"
        }));
        assert_eq!(ping["result"], json!({}));

        let tools = plan_immediate_response(json!({
            "jsonrpc": "2.0",
            "id": "tools",
            "method": "tools/list"
        }));
        assert!(tools["result"]["tools"]
            .as_array()
            .expect("tools list is an array")
            .iter()
            .any(|tool| tool["name"] == TOOL_UI_GET_ARTIFACTS));

        let resources = plan_immediate_response(json!({
            "jsonrpc": "2.0",
            "id": "resources",
            "method": "resources/list"
        }));
        assert!(resources["result"]["resources"]
            .as_array()
            .expect("resources list is an array")
            .iter()
            .any(|resource| resource["uri"] == RESOURCE_PIPELINE));

        let prompts = plan_immediate_response(json!({
            "jsonrpc": "2.0",
            "id": "prompts",
            "method": "prompts/list"
        }));
        assert!(prompts["result"]["prompts"]
            .as_array()
            .expect("prompts list is an array")
            .iter()
            .any(|prompt| prompt["name"] == PROMPT_SAFE_PATCH_REVIEW));
    }

    #[test]
    fn mcp_jsonrpc_plan_maps_initialized_notification_to_no_response() {
        let plan = plan_mcp_jsonrpc_message(
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            INITIAL_REQUEST_COUNTER,
        )
        .expect("initialized notification should produce a no-response plan");

        assert_eq!(plan.next_request_counter, INITIAL_REQUEST_COUNTER);
        assert!(matches!(plan.action, McpJsonRpcAction::NoResponse));
    }

    #[test]
    fn mcp_jsonrpc_plan_maps_resource_read_to_agent_rpc_request_without_transport() {
        let plan = plan_mcp_jsonrpc_message(resource_port_read_message(), INITIAL_REQUEST_COUNTER)
            .expect("MCP bridge should plan transport-backed resource read");

        assert_eq!(plan.next_request_counter, NEXT_REQUEST_COUNTER);
        let McpJsonRpcAction::AgentRpcResourceRead { id, read, request } = plan.action else {
            panic!("expected agent RPC resource read plan");
        };
        assert_eq!(id.as_ref(), Some(&json!(JSONRPC_RESOURCE_PORT_ID)));
        assert_eq!(read.uri, RESOURCE_PIPELINE);
        assert_eq!(request.request_id, RESOURCE_PORT_REQUEST_ID);
        assert!(matches!(request.call, AgentRpcCall::Observe));
    }

    #[test]
    fn mcp_jsonrpc_plan_renders_prompt_get_without_transport() {
        let response = plan_immediate_response(json!({
            "jsonrpc": "2.0",
            "id": "prompt",
            "method": "prompts/get",
            "params": { "name": PROMPT_SAFE_PATCH_REVIEW }
        }));

        assert!(response["result"]["messages"]
            .as_array()
            .expect("prompt messages are an array")
            .iter()
            .any(|message| message["content"]["text"]
                .as_str()
                .expect("prompt content is text")
                .contains("AgentPatch")));
    }

    #[test]
    fn mcp_jsonrpc_plan_rejects_missing_method_without_transport_action() {
        let plan = plan_mcp_jsonrpc_message(
            json!({ "jsonrpc": "2.0", "id": JSONRPC_MISSING_METHOD_ID }),
            INITIAL_REQUEST_COUNTER,
        )
        .expect("missing method should produce an immediate JSON-RPC error plan");

        assert_eq!(plan.next_request_counter, INITIAL_REQUEST_COUNTER);
        let McpJsonRpcAction::ImmediateResponse(response) = plan.action else {
            panic!("expected immediate response plan");
        };
        assert_eq!(response["id"], JSONRPC_MISSING_METHOD_ID);
        assert_eq!(response["error"]["code"], JSONRPC_INVALID_REQUEST_CODE);
        assert!(response["error"]["message"]
            .as_str()
            .expect("error message is text")
            .contains("MCP request is missing method"));
    }

    #[test]
    fn mcp_jsonrpc_plan_rejects_non_object_message_without_panic() {
        let plan = plan_mcp_jsonrpc_message(json!("not-an-object"), INITIAL_REQUEST_COUNTER)
            .expect("non-object message should produce an immediate JSON-RPC error plan");

        assert_eq!(plan.next_request_counter, INITIAL_REQUEST_COUNTER);
        let McpJsonRpcAction::ImmediateResponse(response) = plan.action else {
            panic!("expected immediate response plan");
        };
        assert_eq!(response["id"], Value::Null);
        assert_eq!(response["error"]["code"], JSONRPC_INVALID_REQUEST_CODE);
        assert!(response["error"]["message"]
            .as_str()
            .expect("error message is text")
            .contains("JSON object"));
    }

    #[test]
    fn mcp_jsonrpc_plan_rejects_unsupported_method_without_transport_action() {
        let response = plan_immediate_response(json!({
            "jsonrpc": "2.0",
            "id": "unsupported",
            "method": "seaglass/unknown"
        }));

        assert_jsonrpc_error(
            &response,
            JSONRPC_METHOD_NOT_FOUND_CODE,
            "unsupported MCP method",
        );
    }

    #[test]
    fn mcp_jsonrpc_plan_rejects_invalid_tool_resource_and_prompt_params() {
        let invalid_tool = plan_immediate_response(json!({
            "jsonrpc": "2.0",
            "id": "invalid-tool",
            "method": "tools/call",
            "params": { "arguments": {} }
        }));
        assert_jsonrpc_error(
            &invalid_tool,
            JSONRPC_INVALID_PARAMS_CODE,
            "invalid MCP params",
        );

        let invalid_resource = plan_immediate_response(json!({
            "jsonrpc": "2.0",
            "id": "invalid-resource",
            "method": "resources/read",
            "params": {}
        }));
        assert_jsonrpc_error(
            &invalid_resource,
            JSONRPC_INVALID_PARAMS_CODE,
            "invalid MCP params",
        );

        let invalid_prompt_params = plan_immediate_response(json!({
            "jsonrpc": "2.0",
            "id": "invalid-prompt-params",
            "method": "prompts/get",
            "params": {}
        }));
        assert_jsonrpc_error(
            &invalid_prompt_params,
            JSONRPC_INVALID_PARAMS_CODE,
            "invalid MCP params",
        );

        let unknown_prompt = plan_immediate_response(json!({
            "jsonrpc": "2.0",
            "id": "unknown-prompt",
            "method": "prompts/get",
            "params": { "name": "unknown_prompt" }
        }));
        assert_jsonrpc_error(
            &unknown_prompt,
            JSONRPC_INVALID_PARAMS_CODE,
            "unknown MCP prompt",
        );
    }

    #[test]
    fn mcp_jsonrpc_plan_rejects_malformed_jsonrpc_ids() {
        for malformed_id in [json!(true), json!(["array-id"]), json!({ "object": "id" })] {
            let response = plan_immediate_response(json!({
                "jsonrpc": "2.0",
                "id": malformed_id,
                "method": "ping"
            }));

            assert_eq!(response["id"], Value::Null);
            assert_jsonrpc_error(&response, JSONRPC_INVALID_REQUEST_CODE, "request id");
        }
    }

    #[test]
    fn mcp_jsonrpc_plan_rejects_request_counter_overflow() {
        let error = plan_mcp_jsonrpc_message(transport_port_tool_call_message(), u64::MAX)
            .expect_err("overflowed request counter should fail explicitly");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some("request_counter"));
    }

    #[tokio::test]
    async fn mcp_invalid_request_does_not_call_agent_rpc_transport() {
        let transport = FakeAgentRpcTransport::with_replies(Vec::new());
        let mut counter = INITIAL_REQUEST_COUNTER;

        let response = handle_mcp_jsonrpc_message(
            &transport,
            &mut counter,
            json!({ "jsonrpc": "2.0", "id": JSONRPC_MISSING_METHOD_ID }),
        )
        .await
        .expect("invalid request should be mapped without transport")
        .expect("invalid request should return a JSON-RPC response");

        assert_eq!(response["error"]["code"], JSONRPC_INVALID_REQUEST_CODE);
        assert_eq!(counter, INITIAL_REQUEST_COUNTER);
        assert_eq!(transport.requests().len(), 0);
    }

    #[tokio::test]
    async fn mcp_tool_call_uses_agent_rpc_transport_port() {
        let transport = FakeAgentRpcTransport::with_replies(vec![Ok(artifact_reply(
            TRANSPORT_PORT_REQUEST_ID,
        ))]);
        let mut counter = INITIAL_REQUEST_COUNTER;

        let response = handle_mcp_jsonrpc_message(
            &transport,
            &mut counter,
            transport_port_tool_call_message(),
        )
        .await
        .expect("MCP bridge handles transport-backed tool call")
        .expect("MCP bridge returns a response");

        assert_eq!(response["id"], JSONRPC_TRANSPORT_PORT_ID);
        assert_eq!(response["result"]["isError"], false);
        let requests = transport.requests();
        assert_eq!(requests.len(), EXPECTED_RPC_REQUESTS);
        assert_eq!(
            requests[FIRST_RPC_REQUEST_INDEX].request_id,
            TRANSPORT_PORT_REQUEST_ID
        );
        assert!(matches!(
            requests[FIRST_RPC_REQUEST_INDEX].call,
            AgentRpcCall::GetArtifacts { .. }
        ));
    }

    #[tokio::test]
    async fn mcp_resource_read_uses_agent_rpc_transport_port() {
        let transport = FakeAgentRpcTransport::with_replies(vec![Ok(observation_reply(
            RESOURCE_PORT_REQUEST_ID,
        ))]);
        let mut counter = INITIAL_REQUEST_COUNTER;

        let response =
            handle_mcp_jsonrpc_message(&transport, &mut counter, resource_port_read_message())
                .await
                .expect("MCP bridge handles transport-backed resource read")
                .expect("MCP bridge returns a resource response");

        assert_eq!(counter, NEXT_REQUEST_COUNTER);
        assert_eq!(response["id"], JSONRPC_RESOURCE_PORT_ID);
        assert_eq!(
            response["result"]["contents"][FIRST_RPC_REQUEST_INDEX]["uri"],
            RESOURCE_PIPELINE
        );
        let requests = transport.requests();
        assert_eq!(requests.len(), EXPECTED_RPC_REQUESTS);
        assert_eq!(
            requests[FIRST_RPC_REQUEST_INDEX].request_id,
            RESOURCE_PORT_REQUEST_ID
        );
        assert!(matches!(
            requests[FIRST_RPC_REQUEST_INDEX].call,
            AgentRpcCall::Observe
        ));
    }

    #[tokio::test]
    async fn mcp_tool_call_agent_rpc_failure_reply_returns_mcp_tool_error() {
        let transport = FakeAgentRpcTransport::with_replies(vec![Ok(agent_rpc_error_reply(
            TRANSPORT_PORT_REQUEST_ID,
            AgentError::permission_denied("daemon shell is read-only"),
        ))]);
        let mut counter = INITIAL_REQUEST_COUNTER;

        let response = handle_mcp_jsonrpc_message(
            &transport,
            &mut counter,
            transport_port_tool_call_message(),
        )
        .await
        .expect("MCP bridge handles agent RPC error reply")
        .expect("MCP bridge returns a tool response");

        assert_eq!(response["result"]["isError"], true);
        assert!(
            response["result"]["content"][FIRST_RPC_REQUEST_INDEX]["text"]
                .as_str()
                .expect("tool error content is text")
                .contains("daemon shell is read-only")
        );
    }

    #[tokio::test]
    async fn mcp_resource_read_agent_rpc_failure_reply_returns_agent_error() {
        let expected_error = AgentError::permission_denied("resource observation denied");
        let transport = FakeAgentRpcTransport::with_replies(vec![Ok(agent_rpc_error_reply(
            RESOURCE_PORT_REQUEST_ID,
            expected_error.clone(),
        ))]);
        let mut counter = INITIAL_REQUEST_COUNTER;

        let error =
            handle_mcp_jsonrpc_message(&transport, &mut counter, resource_port_read_message())
                .await
                .expect_err("MCP bridge propagates resource observation failure");

        assert_eq!(error, expected_error);
    }

    #[tokio::test]
    async fn mcp_tool_call_preserves_structured_transport_failure() {
        let expected_error = mapped_transport_failure();
        let transport = FakeAgentRpcTransport::with_replies(vec![Err(expected_error.clone())]);
        let mut counter = INITIAL_REQUEST_COUNTER;

        let error = handle_mcp_jsonrpc_message(
            &transport,
            &mut counter,
            transport_port_tool_call_message(),
        )
        .await
        .expect_err("MCP bridge propagates mapped transport failure");

        assert_eq!(error, expected_error);
    }

    #[test]
    fn maps_mcp_tools_to_agent_rpc_calls() {
        let observe = tool_to_rpc_call(McpToolCall {
            name: TOOL_UI_OBSERVE.to_string(),
            arguments: Value::Null,
        })
        .expect("observe maps");
        assert!(matches!(observe, AgentRpcCall::Observe));

        let artifacts = tool_to_rpc_call(McpToolCall {
            name: TOOL_UI_GET_ARTIFACTS.to_string(),
            arguments: json!({ "handles": ["latest:n1:output"] }),
        })
        .expect("artifacts maps");
        assert!(matches!(
            artifacts,
            AgentRpcCall::GetArtifacts { handles, .. } if handles == vec!["latest:n1:output"]
        ));
    }

    #[test]
    fn maps_empty_artifact_query_and_rejects_malformed_fields() {
        let empty = tool_to_rpc_call(McpToolCall {
            name: TOOL_UI_GET_ARTIFACTS.to_string(),
            arguments: json!({ "handles": [] }),
        })
        .expect("empty artifact query should map to native RPC");
        assert!(matches!(
            empty,
            AgentRpcCall::GetArtifacts { handles, .. } if handles.is_empty()
        ));

        let malformed = [
            (json!({ "handles": [], "row_limit": "2" }), "row_limit"),
            (
                json!({ "handles": [], "mode": "page", "cursor": "bad" }),
                "cursor",
            ),
        ];
        for (arguments, field) in malformed {
            let error = tool_to_rpc_call(McpToolCall {
                name: TOOL_UI_GET_ARTIFACTS.to_string(),
                arguments,
            })
            .expect_err("malformed artifact query field must fail before RPC");

            assert_eq!(error.path.as_deref(), Some(field));
            assert!(!error.retryable);
        }
    }

    #[test]
    fn rpc_errors_become_mcp_tool_error_results() {
        let reply = AgentRpcReply {
            request_id: "req-1".to_string(),
            protocol_version: AGENT_RPC_PROTOCOL_VERSION,
            outcome: AgentRpcOutcome::Error {
                error: AgentError::permission_denied("daemon shell is read-only"),
            },
        };

        let result = tool_result_from_reply(reply).expect("convert error");

        assert!(result.is_error);
        assert_eq!(result.content.len(), 1);
        assert!(result.content[0].text.contains("daemon shell is read-only"));
    }

    #[test]
    fn rpc_runtime_errors_become_mcp_tool_error_results() {
        let reply = AgentRpcReply {
            request_id: "req-runtime".to_string(),
            protocol_version: AGENT_RPC_PROTOCOL_VERSION,
            outcome: AgentRpcOutcome::Error {
                error: AgentError {
                    kind: AgentErrorKind::Execution,
                    message: "runtime execution failed".to_string(),
                    path: Some("runtime".to_string()),
                    entity: None,
                    retryable: false,
                },
            },
        };

        let result = tool_result_from_reply(reply).expect("convert runtime error");

        assert!(result.is_error);
        assert_eq!(result.content.len(), 1);
        assert!(result.content[0].text.contains("runtime execution failed"));
    }

    #[test]
    fn rpc_success_becomes_mcp_tool_result_text_json() {
        let reply = AgentRpcReply {
            request_id: "req-1".to_string(),
            protocol_version: AGENT_RPC_PROTOCOL_VERSION,
            outcome: AgentRpcOutcome::Ok {
                result: Box::new(AgentRpcSuccess::Artifacts(Vec::new())),
            },
        };

        let result = tool_result_from_reply(reply).expect("convert success");

        assert!(!result.is_error);
        assert_eq!(result.content[0].content_type, "text");
        assert_eq!(result.content[0].text, "[]");
    }

    #[test]
    fn initialize_response_advertises_mcp_capabilities() {
        let response = success_response(Some(json!(INITIALIZE_RESPONSE_ID)), initialize_result());

        assert_eq!(response["jsonrpc"], "2.0");
        assert_eq!(response["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
        assert!(response["result"]["capabilities"].get("tools").is_some());
        assert!(response["result"]["capabilities"]
            .get("resources")
            .is_some());
        assert!(response["result"]["capabilities"].get("prompts").is_some());
    }

    #[tokio::test]
    async fn mcp_bridge_routes_process_port_tool_call_through_transport() {
        let reply = DaemonSessionRpcReply {
            request_id: "mcp-port-1".to_string(),
            protocol_version: AGENT_RPC_PROTOCOL_VERSION,
            outcome: DaemonSessionRpcOutcome::Ok {
                result: Box::new(DaemonSessionRpcSuccess::ProviderCatalog(
                    crate::ports::ProviderCatalogResponse {
                        attached: false,
                        provider_count: 0,
                        providers: Vec::new(),
                    },
                )),
            },
        };
        let transport = FakeAgentRpcTransport::with_port_replies(vec![Ok(reply)]);
        let mut counter = INITIAL_REQUEST_COUNTER;
        let response = handle_mcp_jsonrpc_message(
            &transport,
            &mut counter,
            json!({
                "jsonrpc": "2.0",
                "id": "port-1",
                "method": "tools/call",
                "params": {
                    "name": TOOL_PROCESS_PORTS_LIST,
                    "arguments": {}
                }
            }),
        )
        .await
        .expect("handle process port tool call")
        .expect("response present");

        assert_eq!(counter, NEXT_REQUEST_COUNTER);
        assert_eq!(transport.port_requests().len(), EXPECTED_RPC_REQUESTS);
        assert_eq!(response["result"]["isError"], json!(false));
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .expect("content text");
        let payload: Value = serde_json::from_str(text).expect("catalog JSON");
        assert_eq!(payload["attached"], json!(false));
    }
}
