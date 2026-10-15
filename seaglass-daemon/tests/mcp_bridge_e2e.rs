#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(
    unknown_lints,
    ambiguous_params,
    assertion_density,
    bool_naming,
    function_length,
    ignored_result,
    no_panic,
    no_unwrap,
    numeric_units,
    unbounded_channel,
    unbounded_collection_growth,
    unbounded_loop,
    reason = "native MCP bridge integration harness favors explicit panic-style test failures"
)]

//! End-to-end tests for the stdio MCP bridge talking to the real daemon.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{json, Value};

#[allow(dead_code, reason = "shared runtime fixture assertions are exercised by pipeline tests")]
#[path = "../../seaglass-pipeline/tests/support/runtime_fixture.rs"]
mod runtime_fixture;

const READY_TIMEOUT: Duration = Duration::from_secs(20);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(20);
const NOTIFICATION_SETTLE_TIMEOUT: Duration = Duration::from_millis(200);
const DAEMON_NODE_MARKER: &str = "Daemon node ID: ";
const DAEMON_ADDR_MARKER: &str = "Daemon direct addr: ";
const DAEMON_READY_MARKER: &str = "Serving on iroh endpoint";

struct ChildGuard {
    child: Child,
}

impl ChildGuard {
    fn new(child: Child) -> Self {
        Self { child }
    }

    fn id(&self) -> u32 {
        self.child.id()
    }

    fn take_stdin(&mut self) -> ChildStdin {
        self.child.stdin.take().expect("child stdin is piped")
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

struct McpBridgeHarness {
    bridge: ChildGuard,
    bridge_stdin: Option<ChildStdin>,
    response_rx: mpsc::Receiver<Result<Value, std::io::Error>>,
    stderr_handle: Option<std::thread::JoinHandle<String>>,
}

impl McpBridgeHarness {
    fn spawn(bridge_bin: &str, node_id: &str, direct_addr: &str) -> Self {
        let mut bridge = ChildGuard::new(
            Command::new(bridge_bin)
                .arg("--node-id")
                .arg(node_id)
                .arg("--direct-addr")
                .arg(direct_addr)
                .arg("--no-relay")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("spawn seaglass-mcp-bridge"),
        );
        let bridge_stdin = bridge.take_stdin();
        let bridge_stdout = bridge.child.stdout.take().expect("bridge stdout is piped");
        let bridge_stderr = bridge.child.stderr.take().expect("bridge stderr is piped");
        let (response_tx, response_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(bridge_stdout);
            loop {
                match read_mcp_message(&mut reader) {
                    Ok(Some(value)) => {
                        if response_tx.send(Ok(value)).is_err() {
                            return;
                        }
                    }
                    Ok(None) => return,
                    Err(error) => {
                        let _ = response_tx.send(Err(error));
                        return;
                    }
                }
            }
        });
        let stderr_handle = collect_stderr(bridge_stderr);

        Self {
            bridge,
            bridge_stdin: Some(bridge_stdin),
            response_rx,
            stderr_handle: Some(stderr_handle),
        }
    }

    fn request(&mut self, value: Value, label: &str) -> Value {
        write_mcp_message(
            self.bridge_stdin
                .as_mut()
                .expect("bridge stdin remains open"),
            &value,
        )
        .unwrap_or_else(|error| panic!("write MCP request for {label}: {error}"));
        recv_response(&self.response_rx, self.bridge.id(), label)
    }

    fn notify(&mut self, value: Value, label: &str) {
        write_mcp_message(
            self.bridge_stdin
                .as_mut()
                .expect("bridge stdin remains open"),
            &value,
        )
        .unwrap_or_else(|error| panic!("write MCP notification for {label}: {error}"));
    }

    fn assert_no_response(&self, label: &str) {
        match self.response_rx.recv_timeout(NOTIFICATION_SETTLE_TIMEOUT) {
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Ok(Ok(value)) => panic!("unexpected MCP response for {label}: {value}"),
            Ok(Err(error)) => {
                panic!("failed to read MCP response while waiting for {label}: {error}")
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => panic!(
                "MCP response reader disconnected while waiting for no response to {label} from pid {}",
                self.bridge.id()
            ),
        }
    }

    fn finish(mut self) {
        drop(self.bridge_stdin.take());
        self.bridge.child.kill().expect("terminate bridge");
        let _ = self.bridge.child.wait();
        let stderr = self
            .stderr_handle
            .take()
            .expect("bridge stderr collector exists")
            .join()
            .expect("bridge stderr collector joins");
        assert!(stderr.is_empty(), "bridge stderr was not empty: {stderr}");
    }
}

#[test]
fn mcp_bridge_lists_tools_and_observes_via_real_daemon_iroh() {
    let daemon_bin = env!("CARGO_BIN_EXE_seaglass-daemon");
    let bridge_bin = env!("CARGO_BIN_EXE_seaglass-mcp-bridge");
    let fixture = runtime_fixture::UppercaseFixture::new("ncl");
    let mut daemon = ChildGuard::new(
        Command::new(daemon_bin)
            .arg("--pipeline")
            .arg(&fixture.pipeline_path)
            .arg("--no-relay")
            .env("RUST_LOG", "seaglass_daemon=info")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn seaglass-daemon"),
    );
    let (node_id, direct_addr) = wait_for_daemon_endpoint(&mut daemon);
    let mut bridge = McpBridgeHarness::spawn(bridge_bin, &node_id, &direct_addr);

    assert_tools_list(&mut bridge);
    assert_initial_observe(&mut bridge);
    assert_selection_round_trip(&mut bridge);
    assert_pipeline_resource(&mut bridge);
    assert_artifact_reads(&mut bridge);
    assert_prompts(&mut bridge);
    assert_handshake_and_catalog(&mut bridge);
    assert_top_level_request_errors(&mut bridge);
    assert_jsonrpc_fail_closed_boundaries(&mut bridge);
    assert_malformed_resource_payloads(&mut bridge);
    assert_malformed_prompt_payloads(&mut bridge);
    assert_malformed_tool_payloads(&mut bridge);
    assert_read_only_tool_errors(&mut bridge);

    bridge.finish();
}

fn assert_tools_list(bridge: &mut McpBridgeHarness) {
    let tools_response = bridge.request(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
        "tools/list",
    );
    assert_eq!(tools_response["id"], 1);
    let tools = tools_response["result"]["tools"]
        .as_array()
        .expect("tools/list returns tool array");
    assert!(tools
        .iter()
        .any(|tool| tool["name"] == "seaglass_ui_observe"));
}

fn assert_initial_observe(bridge: &mut McpBridgeHarness) {
    let observation = observe(bridge, 2, "tools/call observe");
    assert_eq!(observation["graph"]["node_count"], 1);
    assert_eq!(observation["selected_node_id"], Value::Null);
    assert_eq!(observation["policy"]["trust_mode"], "ReadOnly");
    assert_eq!(observation["audit"]["has_more"], false);
}

fn assert_selection_round_trip(bridge: &mut McpBridgeHarness) {
    let select_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 14,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_apply_command",
                "arguments": {
                    "command": {
                        "type": "select_node",
                        "node_id": "uppercase_name"
                    }
                }
            }
        }),
        "select_node tools/call",
    );
    assert_eq!(select_response["id"], 14);
    assert_eq!(select_response["result"]["isError"], false);
    let select_event = tool_result_json(&select_response, "select tool result");
    assert_eq!(select_event["kind"], "CommandApplied");
    assert_eq!(
        select_event["affected_entities"][0]["entity_id"],
        "uppercase_name"
    );

    let selected_observation = observe(bridge, 15, "observe after select");
    assert_eq!(selected_observation["selected_node_id"], "uppercase_name");

    let clear_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 16,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_apply_command",
                "arguments": {
                    "command": {
                        "type": "clear_selection"
                    }
                }
            }
        }),
        "clear_selection tools/call",
    );
    assert_eq!(clear_response["id"], 16);
    assert_eq!(clear_response["result"]["isError"], false);
    let clear_event = tool_result_json(&clear_response, "clear tool result");
    assert_eq!(clear_event["kind"], "CommandApplied");
    assert!(clear_event["message"]
        .as_str()
        .expect("clear event message is text")
        .contains("cleared selected node"));

    let cleared_observation = observe(bridge, 17, "observe after clear");
    assert_eq!(cleared_observation["selected_node_id"], Value::Null);
}

fn assert_pipeline_resource(bridge: &mut McpBridgeHarness) {
    let resource_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "resources/read",
            "params": {
                "uri": "seaglass://session/pipeline"
            }
        }),
        "resources/read pipeline",
    );
    assert_eq!(resource_response["id"], 3);
    let resource = resource_response["result"]["contents"]
        .as_array()
        .and_then(|items| items.first())
        .expect("resource read returns one content item");
    assert_eq!(resource["uri"], "seaglass://session/pipeline");
    assert_eq!(resource["mimeType"], "application/json");
    let pipeline_resource: Value = serde_json::from_str(
        resource["text"]
            .as_str()
            .expect("resource content has JSON text"),
    )
    .expect("pipeline resource text is JSON");
    assert_eq!(pipeline_resource["node_count"], 1);
    assert_eq!(pipeline_resource["dirty_node_count"], 0);
}

fn assert_artifact_reads(bridge: &mut McpBridgeHarness) {
    let empty_artifacts_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 18,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_get_artifacts",
                "arguments": {
                    "handles": []
                }
            }
        }),
        "empty get_artifacts",
    );
    assert_eq!(empty_artifacts_response["id"], 18);
    assert_eq!(empty_artifacts_response["result"]["isError"], false);
    let empty_artifacts = tool_result_json(&empty_artifacts_response, "empty get_artifacts result");
    assert_eq!(empty_artifacts, json!([]));

    let missing_artifact_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 19,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_get_artifacts",
                "arguments": {
                    "handles": ["latest:uppercase_name:output"]
                }
            }
        }),
        "missing get_artifacts",
    );
    assert_eq!(missing_artifact_response["id"], 19);
    assert_eq!(missing_artifact_response["result"]["isError"], true);
    let missing_artifact_error =
        tool_result_json(&missing_artifact_response, "missing get_artifacts result");
    assert_eq!(missing_artifact_error["kind"], "Validation");
    assert!(missing_artifact_error["message"]
        .as_str()
        .expect("missing artifact error message is text")
        .contains("artifact handle 'latest:uppercase_name:output' was not found"));
}

fn assert_prompts(bridge: &mut McpBridgeHarness) {
    let prompts_response = bridge.request(
        json!({"jsonrpc": "2.0", "id": 4, "method": "prompts/list"}),
        "prompts/list",
    );
    assert_eq!(prompts_response["id"], 4);
    let prompts = prompts_response["result"]["prompts"]
        .as_array()
        .expect("prompts/list returns prompt array");
    assert!(prompts
        .iter()
        .any(|prompt| prompt["name"] == "seaglass_safe_patch_review"));

    let prompt_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "prompts/get",
            "params": {
                "name": "seaglass_safe_patch_review"
            }
        }),
        "prompts/get safe patch review",
    );
    assert_eq!(prompt_response["id"], 5);
    let prompt_message = prompt_response["result"]["messages"]
        .as_array()
        .and_then(|items| items.first())
        .expect("prompts/get returns at least one message");
    assert_eq!(prompt_message["role"], "user");
    assert_eq!(prompt_message["content"]["type"], "text");
    assert!(prompt_message["content"]["text"]
        .as_str()
        .expect("prompt content is text")
        .contains("Review the proposed AgentPatch"));
}

fn assert_handshake_and_catalog(bridge: &mut McpBridgeHarness) {
    let resources_response = bridge.request(
        json!({"jsonrpc": "2.0", "id": 6, "method": "resources/list"}),
        "resources/list",
    );
    assert_eq!(resources_response["id"], 6);
    let resources = resources_response["result"]["resources"]
        .as_array()
        .expect("resources/list returns resource array");
    assert!(resources
        .iter()
        .any(|resource| resource["uri"] == "seaglass://session/pipeline"));

    let initialize_response = bridge.request(
        json!({"jsonrpc": "2.0", "id": 7, "method": "initialize"}),
        "initialize",
    );
    assert_eq!(initialize_response["id"], 7);
    assert_eq!(
        initialize_response["result"]["serverInfo"]["name"],
        "seaglass-mcp-bridge"
    );
    assert!(initialize_response["result"]["capabilities"]
        .get("tools")
        .is_some());
    assert!(initialize_response["result"]["capabilities"]
        .get("resources")
        .is_some());
    assert!(initialize_response["result"]["capabilities"]
        .get("prompts")
        .is_some());

    bridge.notify(
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        "initialized notification",
    );
    bridge.assert_no_response("initialized notification");
    let ping_response = bridge.request(
        json!({"jsonrpc": "2.0", "id": 8, "method": "ping"}),
        "ping after notification",
    );
    assert_eq!(ping_response["id"], 8);
    assert_eq!(ping_response["result"], json!({}));
}

fn assert_top_level_request_errors(bridge: &mut McpBridgeHarness) {
    let missing_method_response =
        bridge.request(json!({"jsonrpc": "2.0", "id": 26}), "missing method");
    assert_jsonrpc_error(
        &missing_method_response,
        26,
        -32600,
        "MCP request is missing method",
    );

    let malformed_resource_params_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 27,
            "method": "resources/read",
            "params": "seaglass://session/pipeline"
        }),
        "malformed resources/read params",
    );
    assert_jsonrpc_error(
        &malformed_resource_params_response,
        27,
        -32602,
        "invalid MCP params",
    );

    let malformed_tool_params_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 28,
            "method": "tools/call",
            "params": []
        }),
        "malformed tools/call params",
    );
    assert_jsonrpc_error(
        &malformed_tool_params_response,
        28,
        -32602,
        "invalid MCP params",
    );
}

fn assert_jsonrpc_fail_closed_boundaries(bridge: &mut McpBridgeHarness) {
    let unsupported_response = bridge.request(
        json!({"jsonrpc": "2.0", "id": 9, "method": "seaglass/unknown"}),
        "unsupported method",
    );
    assert_jsonrpc_error(
        &unsupported_response,
        9,
        -32601,
        "unsupported MCP method 'seaglass/unknown'",
    );

    let unknown_resource_response = bridge.request(
        json!({"jsonrpc": "2.0", "id": 10, "method": "resources/read", "params": {"uri": "seaglass://session/missing"}}),
        "unknown resource",
    );
    assert_jsonrpc_error(
        &unknown_resource_response,
        10,
        -32602,
        "unknown MCP resource 'seaglass://session/missing'",
    );

    let unknown_prompt_response = bridge.request(
        json!({"jsonrpc": "2.0", "id": 11, "method": "prompts/get", "params": {"name": "seaglass_missing_prompt"}}),
        "unknown prompt",
    );
    assert_jsonrpc_error(
        &unknown_prompt_response,
        11,
        -32602,
        "unknown MCP prompt 'seaglass_missing_prompt'",
    );

    let unknown_tool_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_unknown",
                "arguments": {}
            }
        }),
        "unknown tool",
    );
    assert_jsonrpc_error(&unknown_tool_response, 12, -32602, "unknown MCP tool");
}

fn assert_malformed_resource_payloads(bridge: &mut McpBridgeHarness) {
    let missing_resource_uri_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 31,
            "method": "resources/read",
            "params": {}
        }),
        "resources/read missing uri",
    );
    assert_jsonrpc_error(
        &missing_resource_uri_response,
        31,
        -32602,
        "invalid MCP params",
    );

    let numeric_resource_uri_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 32,
            "method": "resources/read",
            "params": {
                "uri": 42
            }
        }),
        "resources/read numeric uri",
    );
    assert_jsonrpc_error(
        &numeric_resource_uri_response,
        32,
        -32602,
        "invalid MCP params",
    );
}

fn assert_malformed_prompt_payloads(bridge: &mut McpBridgeHarness) {
    let missing_prompt_name_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 29,
            "method": "prompts/get",
            "params": {}
        }),
        "prompts/get missing name",
    );
    assert_jsonrpc_error(
        &missing_prompt_name_response,
        29,
        -32602,
        "invalid MCP params",
    );

    let numeric_prompt_name_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 30,
            "method": "prompts/get",
            "params": {
                "name": 42
            }
        }),
        "prompts/get numeric name",
    );
    assert_jsonrpc_error(
        &numeric_prompt_name_response,
        30,
        -32602,
        "invalid MCP params",
    );
}

fn assert_malformed_tool_payloads(bridge: &mut McpBridgeHarness) {
    let missing_tool_name_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 33,
            "method": "tools/call",
            "params": {
                "arguments": {}
            }
        }),
        "tools/call missing name",
    );
    assert_jsonrpc_error(
        &missing_tool_name_response,
        33,
        -32602,
        "invalid MCP params",
    );

    let numeric_tool_name_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 34,
            "method": "tools/call",
            "params": {
                "name": 42,
                "arguments": {}
            }
        }),
        "tools/call numeric name",
    );
    assert_jsonrpc_error(
        &numeric_tool_name_response,
        34,
        -32602,
        "invalid MCP params",
    );

    let malformed_apply_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 23,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_apply_command",
                "arguments": {}
            }
        }),
        "malformed apply_command",
    );
    assert_jsonrpc_error(
        &malformed_apply_response,
        23,
        -32602,
        "missing required MCP argument 'command'",
    );

    let scalar_arguments_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 35,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_apply_command",
                "arguments": "not-an-object"
            }
        }),
        "tools/call scalar arguments",
    );
    assert_jsonrpc_error(
        &scalar_arguments_response,
        35,
        -32602,
        "missing required MCP argument 'command'",
    );

    let null_arguments_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 36,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_apply_command",
                "arguments": null
            }
        }),
        "tools/call null arguments",
    );
    assert_jsonrpc_error(
        &null_arguments_response,
        36,
        -32602,
        "missing required MCP argument 'command'",
    );

    let malformed_artifacts_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 24,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_get_artifacts",
                "arguments": {
                    "handles": "latest:uppercase_name:output"
                }
            }
        }),
        "malformed get_artifacts",
    );
    assert_jsonrpc_error(
        &malformed_artifacts_response,
        24,
        -32602,
        "invalid MCP argument 'handles'",
    );

    let malformed_commit_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 25,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_commit_patch",
                "arguments": {
                    "patch_id": 7
                }
            }
        }),
        "malformed commit_patch",
    );
    assert_jsonrpc_error(
        &malformed_commit_response,
        25,
        -32602,
        "invalid MCP argument 'patch_id'",
    );
}

fn assert_read_only_tool_errors(bridge: &mut McpBridgeHarness) {
    let read_only_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 13,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_run_validation",
                "arguments": {}
            }
        }),
        "run_validation isError",
    );
    assert_mcp_tool_error(&read_only_response, 13, "observation-only");

    let preview_patch_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 20,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_preview_patch",
                "arguments": {
                    "patch": {
                        "summary": "Preview selecting uppercase node",
                        "commands": [{
                            "type": "select_node",
                            "node_id": "uppercase_name"
                        }]
                    }
                }
            }
        }),
        "preview_patch isError",
    );
    assert_mcp_tool_error(&preview_patch_response, 20, "observation-only");

    let commit_patch_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 21,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_commit_patch",
                "arguments": {
                    "patch_id": "patch-read-only-check"
                }
            }
        }),
        "commit_patch isError",
    );
    assert_mcp_tool_error(&commit_patch_response, 21, "observation-only");

    let discard_patch_response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": 22,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_discard_patch",
                "arguments": {
                    "patch_id": "patch-read-only-check"
                }
            }
        }),
        "discard_patch isError",
    );
    assert_mcp_tool_error(&discard_patch_response, 22, "observation-only");
}

fn observe(bridge: &mut McpBridgeHarness, id: i64, label: &str) -> Value {
    let response = bridge.request(
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {
                "name": "seaglass_ui_observe",
                "arguments": {}
            }
        }),
        label,
    );
    assert_eq!(response["id"], id);
    tool_result_json(&response, label)
}

fn tool_result_json(response: &Value, label: &str) -> Value {
    let content = response["result"]["content"]
        .as_array()
        .and_then(|items| items.first())
        .and_then(|item| item["text"].as_str())
        .unwrap_or_else(|| panic!("{label} has text content"));
    serde_json::from_str(content).unwrap_or_else(|error| panic!("{label} text is JSON: {error}"))
}

fn wait_for_daemon_endpoint(daemon: &mut ChildGuard) -> (String, String) {
    let stdout = daemon.child.stdout.take().expect("daemon stdout is piped");
    let stderr = daemon.child.stderr.take().expect("daemon stderr is piped");
    let (tx, rx) = mpsc::channel();
    spawn_line_forwarder(stdout, tx.clone());
    spawn_line_forwarder(stderr, tx);

    let mut node_id = None;
    let mut direct_addr = None;
    let mut daemon_ready = false;
    let mut collected = Vec::new();
    while node_id.is_none() || direct_addr.is_none() || !daemon_ready {
        let line = rx
            .recv_timeout(READY_TIMEOUT)
            .unwrap_or_else(|_| panic!("daemon did not become ready; output: {collected:?}"))
            .expect("read daemon output line");
        if let Some(value) = value_after_marker(&line, DAEMON_NODE_MARKER) {
            node_id = Some(value.to_string());
        }
        if let Some(value) = value_after_marker(&line, DAEMON_ADDR_MARKER) {
            direct_addr = Some(value.to_string());
        }
        if line.contains(DAEMON_READY_MARKER) {
            daemon_ready = true;
        }
        collected.push(line);
    }

    (
        node_id.expect("node id set"),
        direct_addr.expect("direct addr set"),
    )
}

fn spawn_line_forwarder<R>(reader: R, tx: mpsc::Sender<Result<String, std::io::Error>>)
where
    R: Read + Send + 'static,
{
    std::thread::spawn(move || {
        let reader = BufReader::new(reader);
        for line in reader.lines() {
            if tx.send(line).is_err() {
                return;
            }
        }
    });
}

fn value_after_marker<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    line.split_once(marker)
        .map(|(_, value)| value.trim())
        .filter(|value| !value.is_empty())
}

fn collect_stderr(stderr: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stderr);
        let mut stderr = String::new();
        let _ = reader.read_to_string(&mut stderr);
        stderr
    })
}

fn recv_response(
    response_rx: &mpsc::Receiver<Result<Value, std::io::Error>>,
    bridge_pid: u32,
    label: &str,
) -> Value {
    match response_rx.recv_timeout(RESPONSE_TIMEOUT) {
        Ok(Ok(value)) => value,
        Ok(Err(error)) => panic!("failed to read MCP response for {label}: {error}"),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            panic!("timed out waiting for MCP response for {label} from pid {bridge_pid}")
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            panic!("MCP response reader disconnected for {label} from pid {bridge_pid}")
        }
    }
}

fn assert_jsonrpc_error(response: &Value, id: i64, code: i64, expected_message: &str) {
    assert_eq!(response["id"], id);
    assert!(
        response.get("result").is_none(),
        "error response had result: {response}"
    );
    assert_eq!(response["error"]["code"], code);
    assert!(
        response["error"]["message"]
            .as_str()
            .expect("JSON-RPC error has message")
            .contains(expected_message),
        "error message did not contain {expected_message:?}: {response}"
    );
}

fn assert_mcp_tool_error(response: &Value, id: i64, expected_message: &str) {
    assert_eq!(response["id"], id);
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

fn read_mcp_message<R>(reader: &mut R) -> std::io::Result<Option<Value>>
where
    R: BufRead,
{
    let mut content_length = None;
    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            return Ok(None);
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some(raw_len) = trimmed.strip_prefix("Content-Length:") {
            content_length = Some(raw_len.trim().parse::<usize>().map_err(|error| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("invalid Content-Length: {error}"),
                )
            })?);
        }
    }
    let Some(content_length) = content_length else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "missing Content-Length header",
        ));
    };
    let mut buf = vec![0_u8; content_length];
    reader.read_exact(&mut buf)?;
    serde_json::from_slice(&buf).map(Some).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("invalid MCP JSON message: {error}"),
        )
    })
}

fn write_mcp_message<W>(writer: &mut W, value: &Value) -> std::io::Result<()>
where
    W: Write,
{
    let body = serde_json::to_vec(value).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("failed to encode MCP JSON message: {error}"),
        )
    })?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
    writer.write_all(&body)?;
    writer.flush()
}
