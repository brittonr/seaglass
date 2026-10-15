#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(
    unknown_lints,
    ambient_clock,
    ambiguous_params,
    assertion_density,
    function_length,
    ignored_result,
    numeric_units,
    no_panic,
    no_unwrap,
    unbounded_loop,
    reason = "stdio MCP bridge integration tests keep fallible harness plumbing explicit"
)]

use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use seaglass_agent_session::mcp::{
    RESOURCE_PIPELINE, TOOL_UI_APPLY_COMMAND, TOOL_UI_COMMIT_PATCH, TOOL_UI_DISCARD_PATCH,
    TOOL_UI_GET_ARTIFACTS, TOOL_UI_OBSERVE, TOOL_UI_PREVIEW_PATCH,
};
use seaglass_agent_session::rpc::IROH_AGENT_RPC_ALPN;
use seaglass_daemon::agent_rpc::handle_agent_rpc_stream;
use seaglass_daemon::state::AppState;
use serde_json::{json, Value};
use tokio::io::{
    AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader,
};
use tokio::process::{Child, Command};

#[tokio::test]
async fn mcp_bridge_stdio_round_trips_catalog_tool_and_resource_requests() {
    let server = bind_local_test_endpoint().await;
    server.set_alpns(vec![IROH_AGENT_RPC_ALPN.as_bytes().to_vec()]);
    let server_addr = iroh::EndpointAddr::from_parts(
        server.id(),
        server
            .bound_sockets()
            .into_iter()
            .map(iroh::TransportAddr::Ip),
    );
    let server_task = spawn_agent_rpc_server(server.clone(), 6);
    let mut child = spawn_mcp_bridge(&server_addr).await;
    let mut stdin = child.stdin.take().expect("child stdin is piped");
    let stdout = child.stdout.take().expect("child stdout is piped");
    let mut stdout = BufReader::new(stdout);

    assert_handshake_catalog_and_read_paths(&mut stdin, &mut stdout).await;
    assert_read_only_patch_tool_errors(&mut stdin, &mut stdout).await;
    assert_malformed_tool_payloads(&mut stdin, &mut stdout).await;
    assert_fail_closed_unknown_boundaries(&mut stdin, &mut stdout).await;
    assert_malformed_resource_and_prompt_payloads(&mut stdin, &mut stdout).await;

    drop(stdin);
    let status = tokio::time::timeout(Duration::from_secs(5), child.wait())
        .await
        .expect("bridge exits after stdin closes")
        .expect("bridge exit status");
    assert!(status.success(), "bridge exited with {status}");

    server.close().await;
    server_task.await.expect("agent RPC server task joins");
}

async fn assert_handshake_catalog_and_read_paths<W, R>(stdin: &mut W, stdout: &mut R)
where
    W: AsyncWrite + Unpin,
    R: AsyncBufRead + Unpin,
{
    let initialized = request(
        stdin,
        stdout,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
    )
    .await;
    assert_eq!(
        initialized["result"]["serverInfo"]["name"],
        "seaglass-mcp-bridge"
    );
    assert!(initialized["result"]["capabilities"].get("tools").is_some());

    write_mcp_message(
        stdin,
        &json!({ "jsonrpc": "2.0", "method": "notifications/initialized", "params": {} }),
    )
    .await;
    assert_no_mcp_response(stdout).await;

    let ping = request(
        stdin,
        stdout,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "ping", "params": {} }),
    )
    .await;
    assert_eq!(ping["id"], 2);
    assert_eq!(ping["result"], json!({}));

    let tools = request(
        stdin,
        stdout,
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list", "params": {} }),
    )
    .await;
    let tool_names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .map(|tool| tool["name"].as_str().expect("tool name"))
        .collect();
    assert!(tool_names.contains(&TOOL_UI_OBSERVE));

    let observation = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": { "name": TOOL_UI_OBSERVE, "arguments": {} }
        }),
    )
    .await;
    let observation_text = observation["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("observe text payload: {observation}"));
    let observation_json: Value = serde_json::from_str(observation_text).expect("observe JSON");
    assert_eq!(observation_json["pipeline"]["node_count"], 0);
    assert_eq!(observation_json["graph"]["node_count"], 0);

    let pipeline = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "resources/read",
            "params": { "uri": RESOURCE_PIPELINE }
        }),
    )
    .await;
    assert_eq!(pipeline["result"]["contents"][0]["uri"], RESOURCE_PIPELINE);
    let pipeline_text = pipeline["result"]["contents"][0]["text"]
        .as_str()
        .expect("pipeline resource text");
    let pipeline_json: Value = serde_json::from_str(pipeline_text).expect("pipeline JSON");
    assert_eq!(pipeline_json["node_count"], 0);
}

async fn assert_read_only_patch_tool_errors<W, R>(stdin: &mut W, stdout: &mut R)
where
    W: AsyncWrite + Unpin,
    R: AsyncBufRead + Unpin,
{
    let preview_patch_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": TOOL_UI_PREVIEW_PATCH,
                "arguments": {
                    "patch": {
                        "summary": "Preview selecting a node through stdio smoke",
                        "commands": [{
                            "type": "select_node",
                            "node_id": "stdio-node"
                        }]
                    }
                }
            }
        }),
    )
    .await;
    assert_mcp_tool_error(&preview_patch_response, 6, "observation-only");

    let commit_patch_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": TOOL_UI_COMMIT_PATCH,
                "arguments": { "patch_id": "stdio-read-only-check" }
            }
        }),
    )
    .await;
    assert_mcp_tool_error(&commit_patch_response, 7, "observation-only");

    let discard_patch_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": {
                "name": TOOL_UI_DISCARD_PATCH,
                "arguments": { "patch_id": "stdio-read-only-check" }
            }
        }),
    )
    .await;
    assert_mcp_tool_error(&discard_patch_response, 8, "observation-only");
}

async fn assert_malformed_tool_payloads<W, R>(stdin: &mut W, stdout: &mut R)
where
    W: AsyncWrite + Unpin,
    R: AsyncBufRead + Unpin,
{
    let missing_tool_name_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": { "arguments": {} }
        }),
    )
    .await;
    assert_jsonrpc_error(&missing_tool_name_response, 9, -32602, "invalid MCP params");

    let numeric_tool_name_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": { "name": 42, "arguments": {} }
        }),
    )
    .await;
    assert_jsonrpc_error(
        &numeric_tool_name_response,
        10,
        -32602,
        "invalid MCP params",
    );

    let missing_command_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": { "name": TOOL_UI_APPLY_COMMAND, "arguments": {} }
        }),
    )
    .await;
    assert_jsonrpc_error(
        &missing_command_response,
        11,
        -32602,
        "missing required MCP argument 'command'",
    );

    let scalar_handles_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "tools/call",
            "params": {
                "name": TOOL_UI_GET_ARTIFACTS,
                "arguments": { "handles": "latest:stdio-node:output" }
            }
        }),
    )
    .await;
    assert_jsonrpc_error(
        &scalar_handles_response,
        12,
        -32602,
        "invalid MCP argument 'handles'",
    );

    let numeric_patch_id_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 13,
            "method": "tools/call",
            "params": {
                "name": TOOL_UI_COMMIT_PATCH,
                "arguments": { "patch_id": 7 }
            }
        }),
    )
    .await;
    assert_jsonrpc_error(
        &numeric_patch_id_response,
        13,
        -32602,
        "invalid MCP argument 'patch_id'",
    );
}

async fn assert_fail_closed_unknown_boundaries<W, R>(stdin: &mut W, stdout: &mut R)
where
    W: AsyncWrite + Unpin,
    R: AsyncBufRead + Unpin,
{
    let unsupported_method_response = request(
        stdin,
        stdout,
        json!({ "jsonrpc": "2.0", "id": 14, "method": "seaglass/unknown" }),
    )
    .await;
    assert_jsonrpc_error(
        &unsupported_method_response,
        14,
        -32601,
        "unsupported MCP method 'seaglass/unknown'",
    );

    let unknown_tool_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 15,
            "method": "tools/call",
            "params": { "name": "seaglass_ui_unknown", "arguments": {} }
        }),
    )
    .await;
    assert_jsonrpc_error(&unknown_tool_response, 15, -32602, "unknown MCP tool");

    let unknown_resource_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 16,
            "method": "resources/read",
            "params": { "uri": "seaglass://session/missing" }
        }),
    )
    .await;
    assert_jsonrpc_error(
        &unknown_resource_response,
        16,
        -32602,
        "unknown MCP resource 'seaglass://session/missing'",
    );

    let unknown_prompt_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 17,
            "method": "prompts/get",
            "params": { "name": "seaglass_missing_prompt" }
        }),
    )
    .await;
    assert_jsonrpc_error(
        &unknown_prompt_response,
        17,
        -32602,
        "unknown MCP prompt 'seaglass_missing_prompt'",
    );
}

async fn assert_malformed_resource_and_prompt_payloads<W, R>(stdin: &mut W, stdout: &mut R)
where
    W: AsyncWrite + Unpin,
    R: AsyncBufRead + Unpin,
{
    let missing_resource_uri_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 18,
            "method": "resources/read",
            "params": {}
        }),
    )
    .await;
    assert_jsonrpc_error(
        &missing_resource_uri_response,
        18,
        -32602,
        "invalid MCP params",
    );

    let numeric_resource_uri_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 19,
            "method": "resources/read",
            "params": { "uri": 42 }
        }),
    )
    .await;
    assert_jsonrpc_error(
        &numeric_resource_uri_response,
        19,
        -32602,
        "invalid MCP params",
    );

    let missing_prompt_name_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 20,
            "method": "prompts/get",
            "params": {}
        }),
    )
    .await;
    assert_jsonrpc_error(
        &missing_prompt_name_response,
        20,
        -32602,
        "invalid MCP params",
    );

    let numeric_prompt_name_response = request(
        stdin,
        stdout,
        json!({
            "jsonrpc": "2.0",
            "id": 21,
            "method": "prompts/get",
            "params": { "name": 42 }
        }),
    )
    .await;
    assert_jsonrpc_error(
        &numeric_prompt_name_response,
        21,
        -32602,
        "invalid MCP params",
    );
}

async fn bind_local_test_endpoint() -> iroh::Endpoint {
    iroh::Endpoint::builder(iroh::endpoint::presets::Empty)
        .relay_mode(iroh::RelayMode::Disabled)
        .portmapper_config(iroh::endpoint::PortmapperConfig::Disabled)
        .crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .bind()
        .await
        .expect("bind local endpoint")
}

fn spawn_agent_rpc_server(
    endpoint: iroh::Endpoint,
    expected_connections: usize,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let state = Arc::new(AppState::new_at(
            "mcp-stdio-test-node".to_string(),
            web_time::Instant::now(),
        ));
        for _ in 0..expected_connections {
            let incoming = tokio::time::timeout(Duration::from_secs(10), endpoint.accept())
                .await
                .expect("agent RPC accept timeout")
                .expect("agent RPC incoming connection");
            let conn = incoming.await.expect("accept agent RPC connection");
            let (mut send, mut recv) = conn.accept_bi().await.expect("accept agent RPC stream");
            handle_agent_rpc_stream(state.clone(), &mut recv, &mut send)
                .await
                .expect("handle agent RPC stream");
            send.finish().expect("finish agent RPC reply stream");
            let _ = tokio::time::timeout(Duration::from_secs(3), conn.closed()).await;
        }
    })
}

async fn spawn_mcp_bridge(server_addr: &iroh::EndpointAddr) -> Child {
    let mut command = Command::new(env!("CARGO_BIN_EXE_seaglass-mcp-bridge"));
    command
        .arg("--node-id")
        .arg(server_addr.id.to_string())
        .arg("--no-relay")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for addr in server_addr.ip_addrs() {
        command.arg("--direct-addr").arg(addr.to_string());
    }
    command.spawn().expect("spawn seaglass-mcp-bridge")
}

async fn request<W, R>(stdin: &mut W, stdout: &mut R, message: Value) -> Value
where
    W: AsyncWrite + Unpin,
    R: AsyncBufRead + Unpin,
{
    write_mcp_message(stdin, &message).await;
    read_mcp_message(stdout).await
}

async fn assert_no_mcp_response<R>(stdout: &mut R)
where
    R: AsyncBufRead + Unpin,
{
    let response = tokio::time::timeout(Duration::from_millis(100), read_mcp_message(stdout)).await;
    assert!(
        response.is_err(),
        "MCP notification unexpectedly produced a response: {:?}",
        response.ok()
    );
}

fn assert_mcp_tool_error(response: &Value, id: i64, expected_message: &str) {
    assert_eq!(response["id"], id);
    assert!(
        response.get("error").is_none(),
        "tool policy failure should not be a JSON-RPC error: {response}"
    );
    assert_eq!(response["result"]["isError"], true);
    let error_text = response["result"]["content"]
        .as_array()
        .and_then(|items| items.first())
        .and_then(|item| item["text"].as_str())
        .expect("tool error result has text content");
    assert!(
        error_text.contains(expected_message),
        "tool error text did not contain {expected_message:?}: {error_text}"
    );
}

fn assert_jsonrpc_error(response: &Value, id: i64, code: i64, expected_message: &str) {
    assert_eq!(response["id"], id);
    assert!(
        response.get("result").is_none(),
        "JSON-RPC error response had result: {response}"
    );
    assert_eq!(response["error"]["code"], code);
    assert!(
        response["error"]["message"]
            .as_str()
            .expect("JSON-RPC error has message")
            .contains(expected_message),
        "JSON-RPC error message did not contain {expected_message:?}: {response}"
    );
}

async fn write_mcp_message<W>(writer: &mut W, value: &Value)
where
    W: AsyncWrite + Unpin,
{
    let body = serde_json::to_vec(value).expect("encode MCP JSON");
    writer
        .write_all(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes())
        .await
        .expect("write MCP header");
    writer.write_all(&body).await.expect("write MCP body");
    writer.flush().await.expect("flush MCP message");
}

async fn read_mcp_message<R>(reader: &mut R) -> Value
where
    R: AsyncBufRead + Unpin,
{
    let mut content_length = None;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).await.expect("read MCP header");
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some(raw_len) = trimmed.strip_prefix("Content-Length:") {
            content_length = Some(raw_len.trim().parse::<usize>().expect("content length"));
        }
    }
    let len = content_length.expect("Content-Length response header");
    let mut body = vec![0_u8; len];
    reader.read_exact(&mut body).await.expect("read MCP body");
    serde_json::from_slice(&body).expect("decode MCP response JSON")
}
