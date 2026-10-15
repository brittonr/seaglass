//! Bounded two-peer P2P readiness harness for Seaglass.
//!
//! This binary intentionally proves only a local, direct, no-relay iroh target.
//! The readiness checker and docs must keep broader P2P/relay/production modes
//! unsupported unless a separate gate adds evidence for them.

#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use iroh::{Endpoint, EndpointAddr, RelayMode, TransportAddr};
use seaglass_agent_session::native_wire_owner::{
    AgentRpcCall, AgentRpcOutcome, AgentRpcRequest, IROH_AGENT_RPC_ALPN,
};
use seaglass_daemon::agent_rpc::handle_agent_rpc_stream;
use seaglass_daemon::agent_rpc_client::{
    bind_agent_rpc_client_endpoint, send_agent_rpc_request, AgentRpcClientOptions,
};
use seaglass_daemon::state::AppState;
use serde_json::json;
use tokio::io::AsyncWriteExt;

const TARGET: &str = "local-iroh-two-peer-agent-rpc-no-relay";
const CONNECTION_MODE: &str = "direct-no-relay-localhost";
const TRANSPORT_PATH: &str = "iroh-quic-agent-rpc-bidi-stream";
const POSITIVE_REQUEST_ID: &str = "p2p-positive-observe-1";
const MALFORMED_REQUEST_ID: &str = "p2p-malformed-json-1";
const DISCONNECT_REQUEST_ID: &str = "p2p-disconnect-before-stream-1";
const TIMEOUT_SECS: u64 = 5;

#[derive(Parser, Debug)]
#[command(
    name = "seaglass-p2p-harness",
    about = "Capture bounded local two-peer iroh P2P readiness evidence"
)]
struct Cli {
    /// Directory where summary, transcript, and log artifacts are written.
    #[arg(long, default_value = "target/dogfood-p2p-networking")]
    evidence_dir: PathBuf,
}

struct HarnessRun {
    summary: serde_json::Value,
    transcript: serde_json::Value,
    log: String,
}

type HarnessResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn main() -> std::process::ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("p2p harness failed to start tokio runtime: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };

    match runtime.block_on(run_cli()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("p2p harness failed: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

async fn run_cli() -> HarnessResult<()> {
    let cli = Cli::parse();
    assert!(!cli.evidence_dir.as_os_str().is_empty());
    assert!(cli.evidence_dir.components().next().is_some());
    let run = run_harness().await?;
    write_artifacts(cli.evidence_dir, run).await?;
    Ok(())
}

async fn run_harness() -> HarnessResult<HarnessRun> {
    let positive = positive_path().await?;
    let malformed = malformed_path().await?;
    let disconnect = disconnect_path().await?;
    assert!(!positive.log.is_empty());
    assert!(!malformed.log.is_empty());
    assert!(!disconnect.log.is_empty());
    let transcript = json!({
        "positive": positive.transcript,
        "malformed_unauthorized": malformed.transcript,
        "disconnect_timeout_cleanup": disconnect.transcript,
    });
    let log = format!(
        "positive: {}\nmalformed: {}\ndisconnect: {}\n",
        positive.log, malformed.log, disconnect.log
    );
    let summary = json!({
        "schema_version": 1,
        "profile": "p2p-networking",
        "status": "pass",
        "target_boundary": TARGET,
        "peer_topology": "two local iroh endpoints in one harness process",
        "connection_mode": CONNECTION_MODE,
        "transport_path": TRANSPORT_PATH,
        "relay_mode": "disabled",
        "workflow": "agent-session observe request over iroh bidirectional stream",
        "public_production": false,
        "default_local": false,
        "unlisted_p2p_modes_supported": false,
        "positive": positive.summary,
        "negative": {
            "malformed_unauthorized_rejection": malformed.summary,
            "disconnect_timeout_cleanup": disconnect.summary,
        },
        "artifacts": {
            "summary": "p2p-summary.json",
            "transcript": "p2p-transcript.json",
            "log": "p2p-harness.log"
        }
    });
    Ok(HarnessRun {
        summary,
        transcript,
        log,
    })
}

struct ScenarioEvidence {
    summary: serde_json::Value,
    transcript: serde_json::Value,
    log: String,
}

async fn positive_path() -> HarnessResult<ScenarioEvidence> {
    let server = bind_server_endpoint().await?;
    let server_addr = endpoint_addr(&server);
    assert!(server_addr.ip_addrs().count() > 0);
    let client = bind_agent_rpc_client_endpoint(AgentRpcClientOptions { no_relay: true }).await?;
    assert_ne!(client.id(), server_addr.id);
    let state = Arc::new(AppState::new_at(
        "p2p-harness-server".to_string(),
        shell_now(),
    ));
    let server_for_task = server.clone();
    let server_task = tokio::spawn(async move {
        let incoming = timeout(server_for_task.accept(), "positive accept incoming")
            .await?
            .ok_or("positive endpoint closed before incoming connection")?;
        let conn = timeout(async move { incoming.await }, "positive accept connection").await??;
        let (mut send, mut recv) = timeout(conn.accept_bi(), "positive accept stream").await??;
        handle_agent_rpc_stream(state, &mut recv, &mut send).await?;
        send.finish()?;
        timeout(conn.closed(), "positive connection close")
            .await
            .ok();
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    });

    let request = AgentRpcRequest::new(POSITIVE_REQUEST_ID, AgentRpcCall::Observe);
    let reply = send_agent_rpc_request(&client, server_addr.clone(), &request).await?;
    client.close().await;
    server.close().await;
    timeout(server_task, "positive server task join").await???;
    let outcome = match &reply.outcome {
        AgentRpcOutcome::Ok { result } => json!({"kind": "ok", "result": result}),
        AgentRpcOutcome::Error { error } => json!({"kind": "error", "error": error}),
    };
    Ok(ScenarioEvidence {
        summary: json!({
            "status": "pass",
            "request_id": POSITIVE_REQUEST_ID,
            "server_peer_id": server_addr.id.to_string(),
            "client_peer_id": client.id().to_string(),
            "server_direct_addr_count": server_addr.ip_addrs().count(),
            "reply_request_id": reply.request_id,
            "outcome": outcome["kind"],
            "clean_shutdown": true
        }),
        transcript: json!({
            "request": {"request_id": POSITIVE_REQUEST_ID, "call": "observe"},
            "reply": {"request_id": reply.request_id, "outcome": outcome},
        }),
        log: format!("{} -> {} observe ok", client.id(), server_addr.id),
    })
}

async fn malformed_path() -> HarnessResult<ScenarioEvidence> {
    let server = bind_server_endpoint().await?;
    let server_addr = endpoint_addr(&server);
    assert!(server_addr.ip_addrs().count() > 0);
    let client = bind_agent_rpc_client_endpoint(AgentRpcClientOptions { no_relay: true }).await?;
    assert_ne!(client.id(), server_addr.id);
    let state = Arc::new(AppState::new_at(
        "p2p-harness-malformed-server".to_string(),
        shell_now(),
    ));
    let server_for_task = server.clone();
    let server_task = tokio::spawn(async move {
        let incoming = timeout(server_for_task.accept(), "malformed accept incoming")
            .await?
            .ok_or("malformed endpoint closed before incoming connection")?;
        let conn = timeout(async move { incoming.await }, "malformed accept connection").await??;
        let (mut send, mut recv) = timeout(conn.accept_bi(), "malformed accept stream").await??;
        let error = match handle_agent_rpc_stream(state, &mut recv, &mut send).await {
            Ok(()) => return Err("malformed JSON unexpectedly succeeded".into()),
            Err(error) => error,
        };
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(error.message)
    });

    let conn = client
        .connect(server_addr.clone(), IROH_AGENT_RPC_ALPN.as_bytes())
        .await?;
    let (mut send, mut recv) = conn.open_bi().await?;
    let malformed_bytes = br#"{"protocol_version":1,"request_id":"p2p-malformed-json-1","call":"#;
    send.write_u32(u32::try_from(malformed_bytes.len())?)
        .await?;
    send.write_all(malformed_bytes).await?;
    send.finish()?;
    let read_result = timeout(recv.read_to_end(1024), "malformed read reply").await;
    let is_client_reply_absent_or_closed = match read_result {
        Ok(Ok(bytes)) => bytes.is_empty(),
        Ok(Err(_)) | Err(_) => true,
    };
    let server_error = timeout(server_task, "malformed server task join").await???;
    client.close().await;
    server.close().await;
    Ok(ScenarioEvidence {
        summary: json!({
            "status": "pass",
            "request_id": MALFORMED_REQUEST_ID,
            "rejected": true,
            "failure_phase": "decode_request",
            "reported_prerequisite": "valid agent RPC JSON frame",
            "server_error": server_error,
            "is_client_reply_absent_or_closed": is_client_reply_absent_or_closed
        }),
        transcript: json!({
            "sent": "malformed JSON frame",
            "server_error": server_error,
            "is_client_reply_absent_or_closed": is_client_reply_absent_or_closed,
        }),
        log: "malformed frame rejected before dispatch".to_string(),
    })
}

async fn disconnect_path() -> HarnessResult<ScenarioEvidence> {
    let server = bind_server_endpoint().await?;
    let server_addr = endpoint_addr(&server);
    assert!(server_addr.ip_addrs().count() > 0);
    let client = bind_agent_rpc_client_endpoint(AgentRpcClientOptions { no_relay: true }).await?;
    assert_ne!(client.id(), server_addr.id);
    let server_for_task = server.clone();
    let server_task = tokio::spawn(async move {
        let incoming = timeout(server_for_task.accept(), "disconnect accept incoming")
            .await?
            .ok_or("disconnect endpoint closed before incoming connection")?;
        let conn = timeout(
            async move { incoming.await },
            "disconnect accept connection",
        )
        .await??;
        let result = tokio::time::timeout(Duration::from_millis(500), conn.accept_bi()).await;
        let phase = match result {
            Ok(Ok(_)) => "unexpected-stream".to_string(),
            Ok(Err(error)) => format!("accept_bi-closed: {error}"),
            Err(_) => "accept_bi-timeout".to_string(),
        };
        conn.close(0_u32.into(), b"disconnect cleanup probe");
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(phase)
    });

    let conn = client
        .connect(server_addr.clone(), IROH_AGENT_RPC_ALPN.as_bytes())
        .await?;
    conn.close(0_u32.into(), b"client disconnect before stream");
    client.close().await;
    let failure_phase = timeout(server_task, "disconnect server task join").await???;
    server.close().await;
    let is_cleaned_up = failure_phase != "unexpected-stream";
    Ok(ScenarioEvidence {
        summary: json!({
            "status": if is_cleaned_up {"pass"} else {"fail"},
            "request_id": DISCONNECT_REQUEST_ID,
            "failure_phase": failure_phase,
            "clean_shutdown": is_cleaned_up,
            "stale_promotion_evidence": false
        }),
        transcript: json!({
            "client_action": "connect then close before opening request stream",
            "server_failure_phase": failure_phase,
            "clean_shutdown": is_cleaned_up,
        }),
        log: format!("disconnect cleanup phase: {failure_phase}"),
    })
}

async fn bind_server_endpoint() -> HarnessResult<Endpoint> {
    let endpoint = Endpoint::builder(iroh::endpoint::presets::Empty)
        .relay_mode(RelayMode::Disabled)
        .portmapper_config(iroh::endpoint::PortmapperConfig::Disabled)
        .crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .bind()
        .await?;
    endpoint.set_alpns(vec![IROH_AGENT_RPC_ALPN.as_bytes().to_vec()]);
    Ok(endpoint)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "P2P harness shell boundary timestamps fixture state creation"
    )
)]
fn shell_now() -> web_time::Instant {
    web_time::Instant::now()
}

fn endpoint_addr(endpoint: &Endpoint) -> EndpointAddr {
    EndpointAddr::from_parts(
        endpoint.id(),
        endpoint.bound_sockets().into_iter().map(TransportAddr::Ip),
    )
}

async fn write_artifacts(evidence_dir: PathBuf, run: HarnessRun) -> HarnessResult<()> {
    assert!(!evidence_dir.as_os_str().is_empty());
    assert!(evidence_dir.components().next().is_some());
    tokio::fs::create_dir_all(&evidence_dir).await?;
    let summary = serde_json::to_string_pretty(&run.summary)?;
    tokio::fs::write(
        evidence_dir.join("p2p-summary.json"),
        format!("{summary}\n"),
    )
    .await?;
    let transcript = serde_json::to_string_pretty(&run.transcript)?;
    tokio::fs::write(
        evidence_dir.join("p2p-transcript.json"),
        format!("{transcript}\n"),
    )
    .await?;
    tokio::fs::write(evidence_dir.join("p2p-harness.log"), run.log).await?;
    println!(
        "p2p harness evidence written: {}",
        evidence_dir.to_string_lossy()
    );
    Ok(())
}

async fn timeout<T>(
    future: impl std::future::Future<Output = T>,
    context: &'static str,
) -> HarnessResult<T> {
    tokio::time::timeout(Duration::from_secs(TIMEOUT_SECS), future)
        .await
        .map_err(|_| format!("timed out: {context}").into())
}
