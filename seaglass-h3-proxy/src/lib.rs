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
        tigerstyle::path_segment_repetition,
        tigerstyle::renamed_imports,
        tigerstyle::excessive_file_length,
        reason = "h3 proxy shell modules keep concrete protocol imports and proxy-domain names"
    )
)]
//! TCP-to-iroh-h3 reverse proxy for seaglass daemon.
//!
//! Bridges HTTP/1.1 clients (browsers, curl, scripts) to the seaglass
//! daemon serving HTTP/3 over iroh QUIC.

pub mod bridge;
pub mod connection;
pub mod policy;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use iroh::EndpointAddr;
use tokio::net::TcpListener;
use tokio::task::JoinSet;
use tracing::{error, info};

use crate::connection::ConnectionPool;

/// Tiger Style: max concurrent TCP connections.
const MAX_CONCURRENT_CONNECTIONS: usize = 500;

fn crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Configuration for the TCP-to-h3 proxy.
pub struct ProxyConfig {
    /// TCP bind address (default: "127.0.0.1").
    pub bind_addr: String,
    /// TCP listen port number (default: 8080).
    pub tcp_port: policy::TcpPort,
    /// Full iroh endpoint address of the target daemon.
    pub target_addr: EndpointAddr,
    /// Per-request timeout (default: 30s).
    pub request_timeout: Duration,
    /// Disable relay servers (for isolated/offline environments).
    pub no_relay: bool,
}

/// TCP-to-iroh-h3 reverse proxy.
pub struct H3Proxy {
    config: ProxyConfig,
}

impl H3Proxy {
    pub fn new(config: ProxyConfig) -> Self {
        Self { config }
    }

    /// Run the proxy until shutdown (ctrl-c).
    pub async fn run(&self) -> anyhow::Result<()> {
        let addr: SocketAddr = policy::plan_listen_socket_addr(policy::ProxyListenFacts {
            bind_addr: &self.config.bind_addr,
            tcp_port: self.config.tcp_port,
        })?;
        let listener = TcpListener::bind(addr).await?;
        let local_addr = listener.local_addr()?;

        info!(addr = %local_addr, "h3 proxy listening");

        let mut builder = if self.config.no_relay {
            let mut b = iroh::Endpoint::builder(iroh::endpoint::presets::Empty);
            b = b.relay_mode(iroh::RelayMode::Disabled);
            b = b.portmapper_config(iroh::endpoint::PortmapperConfig::Disabled);
            b
        } else {
            iroh::Endpoint::builder(iroh::endpoint::presets::N0)
        };
        builder = builder.crypto_provider(crypto_provider());
        let endpoint = Arc::new(builder.bind().await?);

        let pool = Arc::new(ConnectionPool::new(
            endpoint,
            self.config.target_addr.clone(),
            self.config.request_timeout,
        ));

        let semaphore = Arc::new(tokio::sync::Semaphore::new(MAX_CONCURRENT_CONNECTIONS));
        let mut connections = JoinSet::new();
        let shutdown = tokio::signal::ctrl_c();
        tokio::pin!(shutdown);

        loop {
            tokio::select! {
                biased;
                _ = &mut shutdown => {
                    info!("proxy shutting down");
                    break;
                }
                joined = connections.join_next(), if !connections.is_empty() => {
                    if let Some(joined) = joined {
                        if let Err(error) = joined {
                            tracing::warn!(error = %error, "connection task join failed");
                        }
                    }
                }
                accept = listener.accept() => {
                    match accept {
                        Ok((stream, remote)) => {
                            let pool = Arc::clone(&pool);
                            let Ok(permit) = semaphore.clone().try_acquire_owned() else {
                                tracing::warn!(remote = %remote, "too many connections, rejecting");
                                continue;
                            };

                            connections.spawn(async move {
                                let _permit = permit;
                                let io = TokioIo::new(stream);
                                let pool = Arc::clone(&pool);
                                let svc = service_fn(move |req| {
                                    bridge::handle_request(Arc::clone(&pool), req)
                                });

                                if let Err(e) = http1::Builder::new()
                                    .serve_connection(io, svc)
                                    .await
                                {
                                    if !e.is_incomplete_message() {
                                        tracing::warn!(error = %e, "connection error");
                                    }
                                }
                            });
                        }
                        Err(e) => {
                            error!(error = %e, "accept failed");
                        }
                    }
                }
            }
        }

        pool.close().await;
        while connections.join_next().await.is_some() {}
        Ok(())
    }
}
