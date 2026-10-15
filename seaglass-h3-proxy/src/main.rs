#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        reason = "h3 proxy binary imports concrete CLI and network shell types"
    )
)]
//! seaglass-h3-proxy — bridge plain HTTP to the seaglass daemon over iroh.
//!
//!   seaglass-h3-proxy --node-id <DAEMON_NODE_ID> --port 8080

use std::net::SocketAddr;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result};
use clap::Parser;
use iroh::{EndpointAddr, EndpointId, TransportAddr};
use seaglass_h3_proxy::{H3Proxy, ProxyConfig};
use tracing::error;

const DEFAULT_PORT: u16 = 8080;
const DEFAULT_BIND_ADDR: &str = "127.0.0.1";
const DEFAULT_TIMEOUT_SECS: u64 = 30;
const DEFAULT_ENV_FILTER: &str = "seaglass_h3_proxy=info";

/// TCP-to-iroh-h3 reverse proxy for seaglass daemon.
#[derive(Parser, Debug)]
#[command(name = "seaglass-h3-proxy", about = "HTTP/1.1 to iroh-h3 proxy")]
struct Cli {
    /// Iroh node ID of the target seaglass daemon.
    #[arg(long)]
    node_id: String,

    /// Direct socket addresses of the daemon (host:port).
    /// Required when relay is disabled and no discovery is available.
    #[arg(long)]
    addr: Vec<String>,

    /// Local TCP port to listen on.
    #[arg(short = 'p', long = "port", default_value_t = DEFAULT_PORT)]
    listener: u16,

    /// Local bind address.
    #[arg(long, default_value = DEFAULT_BIND_ADDR)]
    bind: String,

    /// Per-request timeout in seconds.
    #[arg(long = "timeout", default_value_t = DEFAULT_TIMEOUT_SECS)]
    timeout_secs: u64,

    /// Disable relay servers (for isolated/offline environments).
    #[arg(long)]
    no_relay: bool,
}

fn default_env_filter() -> Result<tracing_subscriber::EnvFilter> {
    tracing_subscriber::EnvFilter::try_new(DEFAULT_ENV_FILTER)
        .context("default tracing env filter should parse")
}

fn init_tracing() -> Result<()> {
    let env_filter = match tracing_subscriber::EnvFilter::try_from_default_env() {
        Ok(env_filter) => env_filter,
        Err(_) => default_env_filter()?,
    };

    tracing_subscriber::fmt().with_env_filter(env_filter).init();
    Ok(())
}

fn parse_endpoint_id(node_id: &str) -> Result<EndpointId> {
    node_id
        .parse::<EndpointId>()
        .with_context(|| format!("invalid node ID '{node_id}'"))
}

fn parse_transport_addr(addr_str: &str) -> Result<TransportAddr> {
    let socket_addr = addr_str
        .parse::<SocketAddr>()
        .with_context(|| format!("invalid address '{addr_str}'"))?;
    Ok(TransportAddr::Ip(socket_addr))
}

fn target_addr_from_cli(endpoint_id: EndpointId, addr_values: &[String]) -> Result<EndpointAddr> {
    let mut target_addr = EndpointAddr::from(endpoint_id);
    for addr_str in addr_values {
        let daemon_addr = parse_transport_addr(addr_str)?;
        target_addr.addrs.insert(daemon_addr);
    }
    Ok(target_addr)
}

fn config_from_cli(cli: Cli) -> Result<ProxyConfig> {
    let endpoint_id = parse_endpoint_id(&cli.node_id)?;
    let target_addr = target_addr_from_cli(endpoint_id, &cli.addr)?;

    Ok(ProxyConfig {
        bind_addr: cli.bind,
        tcp_port: seaglass_h3_proxy::policy::TcpPort::new(cli.listener),
        target_addr,
        request_timeout: Duration::from_secs(cli.timeout_secs),
        no_relay: cli.no_relay,
    })
}

async fn run_proxy() -> Result<()> {
    init_tracing()?;
    let cli = Cli::parse();
    let config = config_from_cli(cli)?;
    let proxy = H3Proxy::new(config);

    match proxy.run().await {
        Ok(()) => Ok(()),
        Err(error) => {
            error!(error = %error, "proxy exited with error");
            Err(error)
        }
    }
}

fn build_runtime() -> Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("failed to build tokio runtime")
}

fn main() -> ExitCode {
    let runtime = match build_runtime() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("failed to initialize proxy runtime: {error:#}");
            return ExitCode::FAILURE;
        }
    };

    match runtime.block_on(run_proxy()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("proxy exited with error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
