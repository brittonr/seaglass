#![allow(clippy::module_name_repetitions)]
//! Seaglass daemon — serves pipelines over iroh P2P QUIC (HTTP/3).
//!
//! Start with an optional pipeline file:
//!   seaglass-daemon --pipeline my_pipeline.ncl
//!
//! The daemon prints its iroh node ID on startup. Clients connect by node ID
//! and interact via standard HTTP semantics (POST /process, PUT /pipeline, GET /health).

#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use axum::routing::{get, post, put};
use axum::Router;
use clap::Parser;
use tokio::task::JoinSet;
use tracing::{info, warn};
use web_time::Instant;

use seaglass_agent_session::native_wire_owner::IROH_AGENT_RPC_ALPN;
use seaglass_daemon::agent_rpc::handle_agent_rpc_stream;
use seaglass_daemon::pipeline_source::{
    load_source_text, NickelPipelineEvaluator, PipelineLoadPlan, PipelineSourceError,
    PipelineSourceText,
};
use seaglass_daemon::ports::{AttachedProcessSession, ProcessPortHostAuthority};
use seaglass_daemon::routes::{collab, health, pipeline, ports, process, workbench};
use seaglass_daemon::state::{AppState, LoadedPipeline};

const DEFAULT_ENV_FILTER: &str = "seaglass_daemon=info,h3_iroh=info";
const IROH_H3_ALPN_LABEL: &str = "iroh+h3";
const UNPROCESSABLE_LISTEN_IP: std::net::Ipv4Addr = std::net::Ipv4Addr::LOCALHOST;
const MAX_CONCURRENT_DAEMON_CONNECTIONS: usize = 256;
static IROH_H3_ALPN: &[u8] = b"iroh+h3";

type MainResult<T> = Result<T, String>;

/// Seaglass pipeline processing daemon.
#[derive(Parser, Debug)]
#[command(
    name = "seaglass-daemon",
    about = "Pipeline processing daemon over iroh P2P"
)]
struct Cli {
    /// Path to a Nickel pipeline file to load at startup.
    #[arg(short, long)]
    pipeline: Option<PathBuf>,

    /// Disable relay servers (for isolated/offline environments).
    #[arg(long)]
    no_relay: bool,

    /// Iroh secret key (hex-encoded, 64 chars). Deterministic node ID for testing.
    #[arg(long)]
    secret_key: Option<String>,

    /// Host-authorized process-port config JSON files to attach at startup (repeatable).
    #[arg(long = "provider-port")]
    provider_ports: Vec<PathBuf>,

    /// Host-authorized directories from which API callers may dynamically attach process-port configs (repeatable).
    #[arg(long = "provider-port-root")]
    provider_port_roots: Vec<PathBuf>,
}

fn default_env_filter() -> MainResult<tracing_subscriber::EnvFilter> {
    tracing_subscriber::EnvFilter::try_new(DEFAULT_ENV_FILTER)
        .map_err(|error| format!("default tracing env filter should parse: {error}"))
}

fn init_tracing() -> MainResult<()> {
    debug_assert_ne!(DEFAULT_ENV_FILTER, "", "default env filter must be set");

    let env_filter = match tracing_subscriber::EnvFilter::try_from_default_env() {
        Ok(env_filter) => env_filter,
        Err(_) => default_env_filter()?,
    };

    tracing_subscriber::fmt().with_env_filter(env_filter).init();
    Ok(())
}

fn crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

async fn bind_endpoint(cli: &Cli) -> MainResult<iroh::Endpoint> {
    debug_assert_ne!(IROH_H3_ALPN_LABEL, "", "ALPN label must be set");

    let mut builder = if cli.no_relay {
        let mut builder = iroh::Endpoint::builder(iroh::endpoint::presets::Empty);
        builder = builder.relay_mode(iroh::RelayMode::Disabled);
        builder = builder.portmapper_config(iroh::endpoint::PortmapperConfig::Disabled);
        builder
    } else {
        iroh::Endpoint::builder(iroh::endpoint::presets::N0)
    };

    builder = builder.crypto_provider(crypto_provider());

    if let Some(secret_key_hex) = cli.secret_key.as_deref() {
        let secret_key = secret_key_hex
            .parse::<iroh::SecretKey>()
            .map_err(|error| format!("invalid secret key hex: {error}"))?;
        builder = builder.secret_key(secret_key);
    }

    builder
        .bind()
        .await
        .map_err(|error| format!("failed to bind iroh endpoint: {error}"))
}

fn log_direct_addrs(endpoint: &iroh::Endpoint) {
    debug_assert!(
        !UNPROCESSABLE_LISTEN_IP.is_unspecified(),
        "fallback listen IP must be concrete"
    );
    debug_assert!(
        !UNPROCESSABLE_LISTEN_IP.is_multicast(),
        "fallback listen IP must not be multicast"
    );

    let endpoint_addr = endpoint.addr();
    let has_ip_addr = endpoint_addr
        .addrs
        .iter()
        .any(|addr| matches!(addr, iroh::TransportAddr::Ip(_)));

    if has_ip_addr {
        for addr in endpoint_addr.ip_addrs() {
            info!("Daemon direct addr: {addr}");
        }
        return;
    }

    for socket_addr in endpoint.bound_sockets() {
        let direct_addr = if socket_addr.ip().is_unspecified() {
            std::net::SocketAddr::new(
                std::net::IpAddr::V4(UNPROCESSABLE_LISTEN_IP),
                socket_addr.port(),
            )
        } else {
            socket_addr
        };
        info!("Daemon direct addr: {direct_addr}");
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "daemon startup time is shell-boundary runtime metadata"
    )
)]
fn startup_instant() -> Instant {
    Instant::now()
}

#[cfg(test)]
fn build_state(node_id: String) -> Arc<AppState> {
    Arc::new(AppState::new_at(node_id, startup_instant()))
}

fn build_state_with_authority(
    node_id: String,
    authority: ProcessPortHostAuthority,
) -> Arc<AppState> {
    Arc::new(AppState::new_with_authority(
        node_id,
        startup_instant(),
        authority,
    ))
}

async fn attach_startup_process_ports_if_present(
    state: &Arc<AppState>,
    provider_ports: &[PathBuf],
) -> MainResult<()> {
    if provider_ports.is_empty() {
        return Ok(());
    }
    let paths = provider_ports.to_vec();
    let attached = tokio::task::spawn_blocking(move || {
        AttachedProcessSession::from_startup_files(paths.as_slice())
    })
    .await
    .map_err(|error| format!("process-port startup task failed: {error}"))?
    .map_err(|error| format!("attach startup process ports: {error}"))?;
    info!(
        "Attached {} startup process-port provider(s): {:?}",
        attached.provider_names().len(),
        attached.provider_names()
    );
    *state.process_ports.write().await = Some(attached);
    Ok(())
}

async fn load_startup_pipeline_if_present(
    state: &Arc<AppState>,
    pipeline_path: Option<&PathBuf>,
) -> MainResult<()> {
    match pipeline_path {
        Some(path) => {
            let loaded_pipeline = load_pipeline_from_file(path)?;
            info!(
                "Loaded pipeline from {} ({} nodes)",
                path.display(),
                loaded_pipeline.metadata.node_count
            );
            *state.pipeline.write().await = Some(loaded_pipeline);
            Ok(())
        }
        None => {
            info!("No pipeline loaded — use PUT /pipeline to load one");
            Ok(())
        }
    }
}

fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/health", get(health::health_handler))
        .route("/pipeline", put(pipeline::pipeline_handler))
        .route("/process", post(process::process_handler))
        .route(
            "/process-ports",
            get(ports::list_handler).delete(ports::detach_handler),
        )
        .route("/process-ports/attach", post(ports::attach_handler))
        .route("/process-ports/detach", post(ports::detach_handler))
        .route("/process-ports/discover", get(ports::discover_handler))
        .route("/process-ports/reload", post(ports::reload_handler))
        .route("/preview", post(ports::preview_handler))
        .route("/ai/profile", post(workbench::profile_handler))
        .route("/ai/synthesize", post(workbench::synthesize_handler))
        .route("/diff", post(workbench::diff_handler))
        .route("/offload/execute", post(workbench::offload_execute_handler))
        .route("/charts/aggregate", post(collab::chart_aggregate_handler))
        .route(
            "/share/tickets",
            post(collab::mint_share_ticket_handler).get(collab::list_share_tickets_handler),
        )
        .route(
            "/share/tickets/revoke",
            post(collab::revoke_share_ticket_handler),
        )
        .route("/share/verify", post(collab::verify_share_ticket_handler))
        .route("/p2p/sync", post(collab::p2p_sync_handler))
        .route(
            "/p2p/presence",
            post(collab::p2p_presence_upsert_handler).get(collab::p2p_presence_list_handler),
        )
        .with_state(state)
}

fn agent_rpc_alpn() -> &'static [u8] {
    IROH_AGENT_RPC_ALPN.as_bytes()
}

fn daemon_alpns() -> Vec<Vec<u8>> {
    vec![IROH_H3_ALPN.to_vec(), agent_rpc_alpn().to_vec()]
}

async fn handle_agent_rpc_connection(
    conn: iroh::endpoint::Connection,
    state: Arc<AppState>,
) -> MainResult<()> {
    let (mut send, mut recv) = conn
        .accept_bi()
        .await
        .map_err(|error| format!("failed to accept agent RPC stream: {error}"))?;
    handle_agent_rpc_stream(state, &mut recv, &mut send)
        .await
        .map_err(|error| format!("agent RPC stream failed: {}", error.message))?;
    send.finish()
        .map_err(|error| format!("failed to finish agent RPC stream: {error}"))?;
    match tokio::time::timeout(std::time::Duration::from_secs(3), conn.closed()).await {
        Ok(_close_reason) => {}
        Err(error) => warn!("timed out waiting for agent RPC connection close: {error}"),
    }
    Ok(())
}

#[allow(unknown_lints)]
#[allow(
    assertion_density,
    reason = "iroh ALPN dispatch is an effectful shell branch covered by integration tests"
)]
async fn handle_incoming_connection(
    incoming: iroh::endpoint::Incoming,
    router: Router,
    state: Arc<AppState>,
) -> MainResult<()> {
    let mut accepting = incoming
        .accept()
        .map_err(|error| format!("failed to accept incoming iroh connection: {error}"))?;
    let alpn = accepting
        .alpn()
        .await
        .map_err(|error| format!("failed to negotiate iroh ALPN: {error}"))?;
    let conn = accepting
        .await
        .map_err(|error| format!("failed to establish iroh connection: {error}"))?;

    if alpn.as_slice() == IROH_H3_ALPN {
        return h3_iroh::axum::handle_connection(conn, router)
            .await
            .map_err(|error| format!("HTTP/3 connection failed: {error:#}"));
    }
    if alpn.as_slice() == agent_rpc_alpn() {
        return handle_agent_rpc_connection(conn, state).await;
    }

    let label = String::from_utf8_lossy(&alpn);
    Err(format!("unsupported iroh ALPN: {label}"))
}

async fn serve_router(
    endpoint: iroh::Endpoint,
    router: Router,
    state: Arc<AppState>,
) -> MainResult<()> {
    debug_assert!(MAX_CONCURRENT_DAEMON_CONNECTIONS > 0);
    debug_assert!(Arc::strong_count(&state) >= 1);
    endpoint.set_alpns(daemon_alpns());
    let mut connections = JoinSet::new();
    while let Some(incoming) = endpoint.accept().await {
        while connections.len() >= MAX_CONCURRENT_DAEMON_CONNECTIONS {
            if connections.join_next().await.is_none() {
                break;
            }
        }
        let router = router.clone();
        let state = Arc::clone(&state);
        connections.spawn(async move {
            if let Err(error) = handle_incoming_connection(incoming, router, state).await {
                warn!("error handling iroh connection: {error}");
            }
        });
    }
    endpoint.close().await;
    while connections.join_next().await.is_some() {}
    Ok(())
}

async fn run_daemon() -> MainResult<()> {
    init_tracing()?;
    seaglass_runtime::export::try_init_transformations()
        .map_err(|error| format!("failed to initialize transformations: {error}"))?;

    let cli = Cli::parse();
    let endpoint = bind_endpoint(&cli).await?;
    let node_id = endpoint.id().to_string();
    info!("Daemon node ID: {node_id}");
    log_direct_addrs(&endpoint);

    let authority = ProcessPortHostAuthority::new(cli.provider_port_roots, Vec::new());
    let state = build_state_with_authority(node_id, authority);
    load_startup_pipeline_if_present(&state, cli.pipeline.as_ref()).await?;
    attach_startup_process_ports_if_present(&state, cli.provider_ports.as_slice()).await?;

    let router = build_router(Arc::clone(&state));
    info!("Serving on iroh endpoint (ALPNs: {IROH_H3_ALPN_LABEL}, {IROH_AGENT_RPC_ALPN})");
    serve_router(endpoint, router, state).await
}

fn build_runtime() -> MainResult<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("failed to build tokio runtime: {error}"))
}

fn main() -> ExitCode {
    let runtime = match build_runtime() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("failed to initialize daemon runtime: {error}");
            return ExitCode::FAILURE;
        }
    };

    match runtime.block_on(run_daemon()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("daemon exited with error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn startup_source_error_to_string(error: PipelineSourceError) -> String {
    match error {
        PipelineSourceError::Evaluation { message } => format!("evaluate pipeline: {message}"),
        PipelineSourceError::InvalidUtf8 { message } => format!("invalid UTF-8: {message}"),
        PipelineSourceError::BodyTooLarge { .. }
        | PipelineSourceError::NodeCountTooLarge { .. } => error.to_string(),
    }
}

fn loaded_pipeline_from_plan(load_plan: PipelineLoadPlan) -> LoadedPipeline {
    LoadedPipeline {
        pipeline: load_plan.pipeline,
        source: load_plan.source,
        metadata: load_plan.metadata,
    }
}

/// Load a pipeline from a .ncl file on disk (imperative shell).
fn load_pipeline_from_file(path: &Path) -> Result<LoadedPipeline, String> {
    let source = std::fs::read_to_string(path).map_err(|error| format!("read file: {error}"))?;
    let evaluator = NickelPipelineEvaluator;
    let load_plan = load_source_text(PipelineSourceText::new(source), &evaluator)
        .map_err(startup_source_error_to_string)?;

    Ok(loaded_pipeline_from_plan(load_plan))
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_agent_session::native_wire_owner::{
        AgentRpcCall, AgentRpcOutcome, AgentRpcReply, AgentRpcRequest,
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const STARTUP_PIPELINE_TEST_FILE: &str = "seaglass-daemon-startup-pipeline-source-loader.ncl";
    const STARTUP_PIPELINE_MISSING_FILE: &str =
        "seaglass-daemon-startup-pipeline-source-loader-missing.ncl";
    const EXPECTED_STARTUP_NODE_COUNT: u32 = 1;
    const STARTUP_PIPELINE_SOURCE: &str = r#"{
  io = {
    delimiter = ",",
    has_header = true,
    input_files = [],
    input_format = "csv",
    output_format = "csv"
  },
  metadata = {
    author = "Test",
    created_at = "2025-01-01T00:00:00Z",
    description = "Startup pipeline"
  },
  pipeline = [
    {
      id = "node_1",
      input_source = "original",
      name = "Startup Node",
      transformations = []
    }
  ],
  version = "0.1.0"
}"#;

    fn startup_pipeline_test_path(file_name: &str) -> PathBuf {
        std::env::temp_dir().join(file_name)
    }

    async fn bind_local_test_endpoint() -> iroh::Endpoint {
        iroh::Endpoint::builder(iroh::endpoint::presets::Empty)
            .relay_mode(iroh::RelayMode::Disabled)
            .portmapper_config(iroh::endpoint::PortmapperConfig::Disabled)
            .crypto_provider(crypto_provider())
            .bind()
            .await
            .expect("bind local endpoint")
    }

    #[test]
    fn daemon_advertises_http3_and_agent_rpc_alpns() {
        let alpns = daemon_alpns();

        assert_eq!(IROH_H3_ALPN, h3_iroh::axum::ALPN);
        assert!(alpns.iter().any(|alpn| alpn.as_slice() == IROH_H3_ALPN));
        assert!(alpns.iter().any(|alpn| alpn.as_slice() == agent_rpc_alpn()));
    }

    #[test]
    fn daemon_connection_limit_is_nonzero() {
        assert!(MAX_CONCURRENT_DAEMON_CONNECTIONS > 0);
    }

    #[test]
    fn startup_pipeline_file_loads_through_shared_source_loader() {
        let path = startup_pipeline_test_path(STARTUP_PIPELINE_TEST_FILE);
        std::fs::write(&path, STARTUP_PIPELINE_SOURCE).expect("write startup pipeline fixture");

        let loaded = load_pipeline_from_file(&path).expect("startup pipeline loads");

        assert_eq!(loaded.source, STARTUP_PIPELINE_SOURCE);
        assert_eq!(loaded.metadata.node_count, EXPECTED_STARTUP_NODE_COUNT);
        assert_eq!(loaded.metadata.input_columns.len(), 0);
        assert_eq!(loaded.metadata.output_columns.len(), 0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn startup_pipeline_missing_file_reports_read_error() {
        let path = startup_pipeline_test_path(STARTUP_PIPELINE_MISSING_FILE);
        let _ = std::fs::remove_file(&path);
        let error = match load_pipeline_from_file(&path) {
            Ok(_) => {
                assert!(false, "missing startup pipeline should fail");
                std::process::abort();
            }
            Err(error) => error,
        };

        assert!(error.contains("read file:"));
    }

    #[tokio::test]
    async fn agent_rpc_alpn_round_trips_over_iroh_connection() {
        let server = bind_local_test_endpoint().await;
        server.set_alpns(daemon_alpns());
        let client = bind_local_test_endpoint().await;
        let state = build_state("iroh-agent-rpc-test".to_string());
        let router = build_router(Arc::clone(&state));
        let server_addr = iroh::EndpointAddr::from_parts(
            server.id(),
            server
                .bound_sockets()
                .into_iter()
                .map(iroh::TransportAddr::Ip),
        );

        let server_for_task = server.clone();
        let server_task = tokio::spawn(async move {
            let incoming = server_for_task
                .accept()
                .await
                .expect("accept incoming connection");
            handle_incoming_connection(incoming, router, state).await
        });

        let conn = client
            .connect(server_addr, agent_rpc_alpn())
            .await
            .expect("connect agent RPC ALPN");
        let (mut send, mut recv) = conn.open_bi().await.expect("open agent RPC stream");
        let request = AgentRpcRequest::new("iroh-req-1", AgentRpcCall::Observe);
        let request_bytes = serde_json::to_vec(&request).expect("serialize request");
        send.write_u32(u32::try_from(request_bytes.len()).expect("request length fits"))
            .await
            .expect("write request length");
        send.write_all(&request_bytes)
            .await
            .expect("write request bytes");
        send.finish().expect("finish request stream");

        let reply_len = recv.read_u32().await.expect("read reply length");
        let mut reply_bytes = vec![0_u8; usize::try_from(reply_len).expect("reply length fits")];
        recv.read_exact(&mut reply_bytes)
            .await
            .expect("read reply bytes");
        client.close().await;
        server.close().await;
        server_task
            .await
            .expect("server task joins")
            .expect("server handles agent RPC connection");

        let reply: AgentRpcReply = serde_json::from_slice(&reply_bytes).expect("decode reply");
        assert_eq!(reply.request_id, "iroh-req-1");
        assert!(matches!(reply.outcome, AgentRpcOutcome::Ok { .. }));
    }
}
