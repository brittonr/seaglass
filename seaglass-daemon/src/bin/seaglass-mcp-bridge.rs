#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(unknown_lints)]
//! Stdio MCP bridge for Seaglass daemon agent-session RPC over iroh.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use clap::Parser;
use seaglass_daemon::agent_rpc_client::{
    bind_agent_rpc_client_endpoint, AgentRpcClientOptions, NativeTransport,
};
use seaglass_daemon::mcp_bridge::handle_mcp_jsonrpc_message;
use serde_json::Value;

#[derive(Parser, Debug)]
#[command(
    name = "seaglass-mcp-bridge",
    about = "Expose Seaglass MCP tools/resources/prompts over stdio, backed by daemon iroh agent RPC"
)]
struct Cli {
    /// Daemon iroh node ID.
    #[arg(long)]
    node_id: iroh::EndpointId,

    /// Daemon direct socket address. Repeat for multiple candidates.
    #[arg(long = "direct-addr")]
    direct_addrs: Vec<SocketAddr>,

    /// Disable relays and port mapping for local/offline direct connections.
    #[arg(long)]
    no_relay: bool,
}

#[allow(
    no_unwrap,
    reason = "tokio main macro expands to runtime setup that may unwrap internally"
)]
#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("MCP bridge failed: {error}");
            ExitCode::FAILURE
        }
    }
}

#[allow(
    assertion_density,
    reason = "stdio bridge run loop is an imperative shell around MCP framing"
)]
async fn run() -> Result<(), String> {
    let cli = Cli::parse();
    let endpoint = bind_agent_rpc_client_endpoint(AgentRpcClientOptions {
        no_relay: cli.no_relay,
    })
    .await
    .map_err(|error| error.to_string())?;
    let remote_addr = iroh::EndpointAddr::from_parts(
        cli.node_id,
        cli.direct_addrs
            .iter()
            .copied()
            .map(iroh::TransportAddr::Ip),
    );
    let transport = NativeTransport::new(endpoint, remote_addr);
    let mut counter = 0_u64;
    let stdout = io::stdout();
    let mut writer = stdout.lock();
    let reader = spawn_mcp_stdin_reader();

    while let Some(message) = read_next_mcp_message(&reader, &mut writer)? {
        match handle_mcp_jsonrpc_message(&transport, &mut counter, message).await {
            Ok(Some(response)) => write_mcp_message(&mut writer, &response)
                .map_err(|error| format!("failed to write MCP response: {error}"))?,
            Ok(None) => {}
            Err(error) => {
                let response = serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": {
                        "code": -32000,
                        "message": error.to_string()
                    }
                });
                write_mcp_message(&mut writer, &response)
                    .map_err(|error| format!("failed to write MCP error response: {error}"))?;
            }
        }
    }
    transport.close().await;
    Ok(())
}

const MAX_MCP_HEADERS: usize = 32;
const MAX_MCP_SESSION_MESSAGES: usize = 1_048_576;
const MCP_STDIN_QUEUE_CAPACITY: usize = 16;
pub const MAX_MCP_CONTENT_LENGTH_BYTES: usize = 16_777_216;
const DEFAULT_MCP_FRAME_READ_TIMEOUT: Duration = Duration::from_secs(30);

type McpReadResult = io::Result<Option<Value>>;

fn spawn_mcp_stdin_reader() -> Receiver<McpReadResult> {
    let (sender, receiver) = mpsc::sync_channel(MCP_STDIN_QUEUE_CAPACITY);
    std::thread::spawn(move || {
        let stdin = io::stdin();
        let mut reader = BufReader::new(stdin.lock());
        for _ in 0..MAX_MCP_SESSION_MESSAGES {
            let result = read_mcp_message(&mut reader);
            let should_continue = matches!(result, Ok(Some(_)));
            if sender.send(result).is_err() || !should_continue {
                break;
            }
        }
    });
    receiver
}

fn read_next_mcp_message<W>(
    reader: &Receiver<McpReadResult>,
    writer: &mut W,
) -> Result<Option<Value>, String>
where
    W: Write,
{
    read_next_mcp_message_with_timeout(reader, writer, DEFAULT_MCP_FRAME_READ_TIMEOUT)
}

fn read_next_mcp_message_with_timeout<W>(
    reader: &Receiver<McpReadResult>,
    writer: &mut W,
    timeout: Duration,
) -> Result<Option<Value>, String>
where
    W: Write,
{
    match reader.recv_timeout(timeout) {
        Ok(Ok(message)) => Ok(message),
        Ok(Err(error)) => {
            write_mcp_protocol_error(writer, &error.to_string()).map_err(|write_error| {
                format!("failed to write MCP protocol error: {write_error}")
            })?;
            Ok(None)
        }
        Err(RecvTimeoutError::Timeout) => {
            write_mcp_protocol_error(writer, "MCP frame read timed out").map_err(
                |write_error| format!("failed to write MCP timeout error: {write_error}"),
            )?;
            Ok(None)
        }
        Err(RecvTimeoutError::Disconnected) => Ok(None),
    }
}

#[allow(
    assertion_density,
    reason = "MCP stdio framing parser is covered by focused regressions"
)]
fn read_mcp_message<R>(reader: &mut R) -> io::Result<Option<Value>>
where
    R: BufRead,
{
    let mut content_length_bytes = None;
    let mut has_header_terminator = false;
    for _ in 0..MAX_MCP_HEADERS {
        let mut line = String::new();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            return Ok(None);
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            has_header_terminator = true;
            break;
        }
        if let Some(raw_len) = trimmed.strip_prefix("Content-Length:") {
            let len = raw_len.trim().parse::<usize>().map_err(|error| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid Content-Length: {error}"),
                )
            })?;
            validate_content_length(len)?;
            content_length_bytes = Some(len);
        }
    }
    if !has_header_terminator {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "too many MCP headers",
        ));
    }
    let Some(content_length_bytes) = content_length_bytes else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "missing Content-Length header",
        ));
    };
    let mut buf = vec![0_u8; content_length_bytes];
    read_exact_mcp_body(reader, &mut buf)?;
    serde_json::from_slice(&buf).map(Some).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid MCP JSON message: {error}"),
        )
    })
}

fn validate_content_length(content_length_bytes: usize) -> io::Result<()> {
    if content_length_bytes > MAX_MCP_CONTENT_LENGTH_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "MCP Content-Length {content_length_bytes} exceeds maximum {MAX_MCP_CONTENT_LENGTH_BYTES}"
            ),
        ));
    }
    Ok(())
}

fn read_exact_mcp_body<R>(reader: &mut R, buf: &mut [u8]) -> io::Result<()>
where
    R: Read,
{
    reader.read_exact(buf).map_err(|error| {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "incomplete MCP frame body before declared Content-Length",
            )
        } else {
            error
        }
    })
}

fn write_mcp_protocol_error<W>(writer: &mut W, message: &str) -> io::Result<()>
where
    W: Write,
{
    let response = serde_json::json!({
        "jsonrpc": "2.0",
        "id": null,
        "error": {
            "code": -32700,
            "message": message
        }
    });
    write_mcp_message(writer, &response)
}

fn write_mcp_message<W>(writer: &mut W, value: &Value) -> io::Result<()>
where
    W: Write,
{
    let body = serde_json::to_vec(value).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("failed to encode MCP JSON message: {error}"),
        )
    })?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
    writer.write_all(&body)?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_content_length_bytes_framed_message() {
        let body = br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
        let framed = format!(
            "Content-Length: {}\r\n\r\n{}",
            body.len(),
            String::from_utf8_lossy(body)
        );
        let mut reader = BufReader::new(framed.as_bytes());

        let message = read_mcp_message(&mut reader)
            .expect("read message")
            .expect("message present");

        assert_eq!(message["method"], "tools/list");
    }

    #[test]
    fn writes_content_length_bytes_framed_message() {
        let mut bytes = Vec::new();

        write_mcp_message(
            &mut bytes,
            &serde_json::json!({ "jsonrpc": "2.0", "id": 1, "result": {} }),
        )
        .expect("write message");

        let text = String::from_utf8(bytes).expect("utf8");
        assert!(text.starts_with("Content-Length: "));
        assert!(text.contains("\r\n\r\n"));
        assert!(text.contains("\"jsonrpc\":\"2.0\""));
    }

    #[test]
    fn rejects_invalid_content_length_bytes_header() {
        let mut reader = BufReader::new(b"Content-Length: nope\r\n\r\n{}".as_slice());

        let error = read_mcp_message(&mut reader).expect_err("invalid length fails");

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(
            error.to_string().contains("invalid Content-Length"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn rejects_missing_content_length_bytes_header() {
        let mut reader = BufReader::new(b"X-Seaglass: ignored\r\n\r\n{}".as_slice());

        let error = read_mcp_message(&mut reader).expect_err("missing length fails");

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(
            error.to_string().contains("missing Content-Length header"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn rejects_excessive_headers() {
        let mut framed = String::new();
        framed.push_str("Content-Length: 2\r\n");
        for index in 0..MAX_MCP_HEADERS {
            framed.push_str(&format!("X-Test-{index}: ignored\r\n"));
        }
        framed.push_str("\r\n{}{}");
        let mut reader = BufReader::new(framed.as_bytes());

        let error = read_mcp_message(&mut reader).expect_err("excessive headers fail");

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(
            error.to_string().contains("too many MCP headers"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn rejects_invalid_json_body() {
        let body = b"{not-json";
        let framed = format!(
            "Content-Length: {}\r\n\r\n{}",
            body.len(),
            String::from_utf8_lossy(body)
        );
        let mut reader = BufReader::new(framed.as_bytes());

        let error = read_mcp_message(&mut reader).expect_err("invalid JSON fails");

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(
            error.to_string().contains("invalid MCP JSON message"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn rejects_oversized_content_length_before_allocation() {
        let oversized_content_length_bytes = MAX_MCP_CONTENT_LENGTH_BYTES
            .checked_add(1)
            .expect("test size should fit usize");
        let framed = format!("Content-Length: {oversized_content_length_bytes}\r\n\r\n");
        let mut reader = BufReader::new(framed.as_bytes());

        let error = read_mcp_message(&mut reader).expect_err("oversized frame fails");

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(
            error.to_string().contains("exceeds maximum"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn rejects_partial_frame_body_with_structured_error() {
        let mut reader = BufReader::new(b"Content-Length: 8\r\n\r\n{}".as_slice());

        let error = read_mcp_message(&mut reader).expect_err("partial frame fails");

        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
        assert!(
            error.to_string().contains("incomplete MCP frame body"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn protocol_read_timeout_writes_jsonrpc_error() {
        let (_sender, receiver) = mpsc::sync_channel(MCP_STDIN_QUEUE_CAPACITY);
        let mut writer = Vec::new();

        let message =
            read_next_mcp_message_with_timeout(&receiver, &mut writer, Duration::from_millis(1))
                .expect("timeout should be written as protocol error");

        assert!(message.is_none());
        let text = String::from_utf8(writer).expect("utf8");
        assert!(text.starts_with("Content-Length: "));
        assert!(text.contains("MCP frame read timed out"));
    }
}
