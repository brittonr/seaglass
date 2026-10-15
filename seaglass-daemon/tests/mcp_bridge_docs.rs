#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Guardrails for the native MCP bridge operator/developer documentation.

const AGENT_SESSION_API_DOC: &str = include_str!("../../docs/AGENT_SESSION_API.md");
const MCP_BRIDGE_SOURCE: &str = include_str!("../src/mcp_bridge.rs");
const MCP_BRIDGE_BIN_SOURCE: &str = include_str!("../src/bin/seaglass-mcp-bridge.rs");
const E2E_SOURCE: &str = include_str!("mcp_bridge_e2e.rs");

#[test]
fn native_mcp_bridge_doc_is_discoverable_and_names_operator_command() {
    assert!(AGENT_SESSION_API_DOC.contains("## Native MCP bridge"));
    assert!(AGENT_SESSION_API_DOC.contains("seaglass-mcp-bridge"));
    assert!(AGENT_SESSION_API_DOC.contains("--node-id <DAEMON_NODE_ID>"));
    assert!(AGENT_SESSION_API_DOC.contains("--direct-addr <DAEMON_DIRECT_ADDR>"));
    assert!(AGENT_SESSION_API_DOC.contains("Content-Length: ...\\r\\n\\r\\n"));
}

#[test]
fn native_mcp_bridge_doc_tracks_boundary_owners() {
    assert!(AGENT_SESSION_API_DOC.contains("seaglass-agent-session::mcp"));
    assert!(AGENT_SESSION_API_DOC.contains("handle_mcp_jsonrpc_message"));
    assert!(AGENT_SESSION_API_DOC.contains("send_agent_rpc_request"));
    assert!(AGENT_SESSION_API_DOC.contains("dispatch_rpc_request"));

    assert!(MCP_BRIDGE_SOURCE.contains("pub async fn handle_mcp_jsonrpc_message"));
    assert!(MCP_BRIDGE_SOURCE.contains("send_agent_rpc_request"));
    assert!(MCP_BRIDGE_SOURCE.contains("tool_to_rpc_call"));
    assert!(MCP_BRIDGE_BIN_SOURCE.contains("Content-Length:"));
}

#[test]
fn native_mcp_bridge_doc_tracks_error_contract() {
    assert!(AGENT_SESSION_API_DOC.contains("-32600"));
    assert!(AGENT_SESSION_API_DOC.contains("-32601"));
    assert!(AGENT_SESSION_API_DOC.contains("-32602"));
    assert!(AGENT_SESSION_API_DOC.contains("isError: true"));
    assert!(AGENT_SESSION_API_DOC.contains("notifications/initialized"));

    assert!(MCP_BRIDGE_SOURCE.contains("MCP request is missing method"));
    assert!(MCP_BRIDGE_SOURCE.contains("unsupported MCP method"));
    assert!(MCP_BRIDGE_SOURCE.contains("invalid MCP params"));
    assert!(E2E_SOURCE.contains("assert_no_response"));
    assert!(E2E_SOURCE.contains("assert_mcp_tool_error"));
}
