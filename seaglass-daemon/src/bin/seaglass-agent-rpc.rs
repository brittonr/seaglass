#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(unknown_lints)]
//! CLI client for native Seaglass agent-session RPC over iroh.

use std::net::SocketAddr;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use seaglass_agent_session::model_owner::{
    AgentArtifactQuery, AgentArtifactQueryMode, AgentRunRequest,
};
use seaglass_agent_session::native_wire_owner::{AgentRpcCall, AgentRpcRequest};
use seaglass_daemon::agent_rpc_client::{
    bind_agent_rpc_client_endpoint, send_agent_rpc_request, AgentRpcClientOptions,
};

#[derive(Parser, Debug)]
#[command(
    name = "seaglass-agent-rpc",
    about = "Send native agent-session RPC requests to a Seaglass daemon over iroh"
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

    /// Stable request ID. Defaults to a shell-generated timestamp ID.
    #[arg(long)]
    request_id: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Observe loaded pipeline/session state.
    Observe,
    /// Ask the daemon agent host to run validation.
    RunValidation,
    /// Ask the daemon agent host to run or dry-plan the pipeline.
    RunPipeline {
        /// Return a dry-run plan instead of starting the run.
        #[arg(long)]
        dry_run: bool,
    },
    /// Resolve artifact handles from the latest run observation.
    GetArtifacts {
        /// Bounded payload mode: metadata, schema, sample, stats, validation_findings, page, full_bounded.
        #[arg(long, default_value = "metadata")]
        mode: String,
        /// Maximum sample rows for sample/page/full_bounded modes.
        #[arg(long)]
        row_limit: Option<u32>,
        /// Maximum encoded bytes for bounded payloads.
        #[arg(long)]
        byte_limit: Option<u64>,
        /// Pagination cursor from a prior artifact response.
        #[arg(long)]
        cursor: Option<String>,
        handles: Vec<String>,
    },
    /// Send a full AgentRpcRequest JSON envelope.
    Raw { json: String },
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
            eprintln!("agent RPC request failed: {error}");
            ExitCode::FAILURE
        }
    }
}

#[allow(
    assertion_density,
    reason = "CLI RPC shell validates through fallible calls and exits with errors"
)]
async fn run() -> Result<(), String> {
    let cli = Cli::parse();
    let request = build_request(&cli)?;
    let endpoint = bind_agent_rpc_client_endpoint(AgentRpcClientOptions {
        no_relay: cli.no_relay,
    })
    .await
    .map_err(|error| error.to_string())?;
    let remote_addr = remote_addr(&cli);
    let reply = send_agent_rpc_request(&endpoint, remote_addr, &request)
        .await
        .map_err(|error| error.to_string())?;
    endpoint.close().await;
    println!(
        "{}",
        serde_json::to_string_pretty(&reply)
            .map_err(|error| format!("failed to encode reply JSON: {error}"))?
    );
    Ok(())
}

#[allow(
    assertion_density,
    explicit_defaults,
    no_panic,
    reason = "CLI request builder is validated by focused command-shape tests and uses shared protocol defaults"
)]
fn build_request(cli: &Cli) -> Result<AgentRpcRequest, String> {
    if let Command::Raw { json } = &cli.command {
        let request: AgentRpcRequest = serde_json::from_str(json)
            .map_err(|error| format!("invalid AgentRpcRequest JSON: {error}"))?;
        request.validate().map_err(|error| error.to_string())?;
        return Ok(request);
    }

    let request_id = match &cli.request_id {
        Some(request_id) => request_id.clone(),
        None => generated_request_id(),
    };
    let call = match &cli.command {
        Command::Observe => AgentRpcCall::Observe,
        Command::RunValidation => AgentRpcCall::RunValidation,
        Command::RunPipeline { dry_run } => {
            let request = AgentRunRequest {
                dry_run: *dry_run,
                ..AgentRunRequest::default()
            };
            if *dry_run {
                AgentRpcCall::PlanRun { request }
            } else {
                AgentRpcCall::StartRun { request }
            }
        }
        Command::GetArtifacts {
            handles,
            mode,
            row_limit,
            byte_limit,
            cursor,
        } => {
            let default_query = AgentArtifactQuery::default();
            let mode: AgentArtifactQueryMode =
                serde_json::from_value(serde_json::Value::String(mode.clone()))
                    .map_err(|error| format!("invalid artifact mode: {error}"))?;
            AgentRpcCall::GetArtifacts {
                handles: handles.clone(),
                mode,
                row_limit: Some(row_limit.unwrap_or(default_query.maximum_row_count)),
                byte_limit: Some(byte_limit.unwrap_or(default_query.byte_limit_bytes)),
                cursor: cursor.clone(),
            }
        }
        Command::Raw { .. } => unreachable!("raw requests returned early"),
    };
    Ok(AgentRpcRequest::new(request_id, call))
}

fn remote_addr(cli: &Cli) -> iroh::EndpointAddr {
    iroh::EndpointAddr::from_parts(
        cli.node_id,
        cli.direct_addrs
            .iter()
            .copied()
            .map(iroh::TransportAddr::Ip),
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        ambient_clock,
        reason = "CLI request IDs are shell-boundary runtime metadata"
    )
)]
fn generated_request_id() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    format!("cli-{millis}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_agent_session::native_wire_owner::AGENT_RPC_PROTOCOL_VERSION;

    #[test]
    fn builds_observe_request() {
        let cli = Cli {
            node_id: iroh::SecretKey::generate().public(),
            direct_addrs: Vec::new(),
            no_relay: true,
            request_id: Some("req-1".to_string()),
            command: Command::Observe,
        };

        let request = build_request(&cli).expect("build request");

        assert_eq!(request.request_id, "req-1");
        assert_eq!(request.protocol_version, AGENT_RPC_PROTOCOL_VERSION);
        assert!(matches!(request.call, AgentRpcCall::Observe));
    }

    #[test]
    fn parses_raw_request() {
        let json = r#"{"request_id":"raw-1","protocol_version":1,"call":{"method":"observe"}}"#;
        let cli = Cli {
            node_id: iroh::SecretKey::generate().public(),
            direct_addrs: Vec::new(),
            no_relay: true,
            request_id: Some("ignored".to_string()),
            command: Command::Raw {
                json: json.to_string(),
            },
        };

        let request = build_request(&cli).expect("parse request");

        assert_eq!(request.request_id, "raw-1");
        assert!(matches!(request.call, AgentRpcCall::Observe));
    }
}
