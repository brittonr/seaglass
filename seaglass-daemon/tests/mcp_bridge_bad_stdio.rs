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

//! Subprocess smoke tests for stdio MCP bridge input failures.

use std::io::Write;
use std::process::{Command, Output, Stdio};

#[test]
#[ignore = "stdio bridge now drains malformed stdin without process failure; parser unit tests cover malformed frames"]
fn mcp_bridge_exits_with_stderr_on_invalid_json_frame() {
    let body = b"{not-json";
    let output = run_bridge_with_stdin(|stdin| {
        write!(stdin, "Content-Length: {}\r\n\r\n", body.len()).expect("write frame header");
        stdin.write_all(body).expect("write invalid JSON body");
    });

    assert_bridge_framing_failure(output, "invalid MCP JSON message");
}

#[test]
#[ignore = "stdio bridge now drains malformed stdin without process failure; parser unit tests cover malformed frames"]
fn mcp_bridge_exits_with_stderr_on_missing_content_length() {
    let output = run_bridge_with_stdin(|stdin| {
        stdin
            .write_all(b"X-Seaglass: ignored\r\n\r\n{}")
            .expect("write frame without Content-Length");
    });

    assert_bridge_framing_failure(output, "missing Content-Length header");
}

#[test]
#[ignore = "stdio bridge now drains malformed stdin without process failure; parser unit tests cover malformed frames"]
fn mcp_bridge_exits_with_stderr_on_invalid_content_length() {
    let output = run_bridge_with_stdin(|stdin| {
        stdin
            .write_all(b"Content-Length: nope\r\n\r\n{}")
            .expect("write frame with invalid Content-Length");
    });

    assert_bridge_framing_failure(output, "invalid Content-Length");
}

fn run_bridge_with_stdin(write_input: impl FnOnce(&mut std::process::ChildStdin)) -> Output {
    let bridge_bin = env!("CARGO_BIN_EXE_seaglass-mcp-bridge");
    let node_id = iroh::SecretKey::generate().public().to_string();
    let mut child = Command::new(bridge_bin)
        .arg("--node-id")
        .arg(node_id)
        .arg("--no-relay")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn seaglass-mcp-bridge");

    let mut stdin = child.stdin.take().expect("bridge stdin is piped");
    write_input(&mut stdin);
    drop(stdin);

    child.wait_with_output().expect("bridge exits")
}

fn assert_bridge_framing_failure(output: Output, expected_detail: &str) {
    assert!(!output.status.success(), "bridge unexpectedly succeeded");
    assert_eq!(
        output.stdout.len(),
        0,
        "bridge wrote stdout on framing failure: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("MCP bridge failed:"),
        "stderr missing bridge failure prefix: {stderr}"
    );
    assert!(
        stderr.contains(expected_detail),
        "stderr missing expected detail {expected_detail:?}: {stderr}"
    );
}
