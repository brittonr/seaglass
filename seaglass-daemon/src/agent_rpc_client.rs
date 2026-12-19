//! Native iroh client helpers for Seaglass agent-session RPC.
//!
//! This module keeps endpoint setup, ALPN negotiation, and length-prefixed JSON
//! framing in the native daemon crate so shared agent-session protocol types stay
//! transport-neutral and WASM-compatible.

use std::future::Future;
use std::sync::Arc;

use seaglass_agent_session::model_owner::{AgentError, AgentErrorKind, AgentResult};
use seaglass_agent_session::native_wire_owner::{
    AgentRpcReply, AgentRpcRequest, AGENT_RPC_PROTOCOL_VERSION, IROH_AGENT_RPC_ALPN,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::ports::{DaemonSessionRpcReply, DaemonSessionRpcRequest};

/// Maximum accepted agent RPC frame size (1 MiB).
pub const MAX_AGENT_RPC_CLIENT_FRAME_BYTES: usize = 1_048_576;

/// Future returned by the Seaglass-owned agent-RPC transport port.
pub type TransportFuture<'a> =
    std::pin::Pin<Box<dyn Future<Output = AgentResult<AgentRpcReply>> + Send + 'a>>;

/// Future returned by daemon process-port / live-preview RPC transport calls.
pub type ProcessPortTransportFuture<'a> =
    std::pin::Pin<Box<dyn Future<Output = AgentResult<DaemonSessionRpcReply>> + Send + 'a>>;

/// Seaglass-owned transport port for issuing native agent-RPC requests.
pub trait AgentRpcTransport {
    /// Send one typed request without exposing endpoint, address, stream, or ALPN details.
    fn send_agent_rpc_request(&self, request: AgentRpcRequest) -> TransportFuture<'_>;

    /// Send one typed daemon process-port or live-preview RPC request over the same stream.
    fn send_process_port_rpc_request(
        &self,
        request: DaemonSessionRpcRequest,
    ) -> ProcessPortTransportFuture<'_>;
}

/// Native Iroh adapter for the Seaglass agent-RPC transport port.
pub struct NativeTransport {
    endpoint: iroh::Endpoint,
    remote_addr: iroh::EndpointAddr,
}

impl NativeTransport {
    /// Create a native adapter from an already-bound endpoint and remote daemon address.
    pub fn new(endpoint: iroh::Endpoint, remote_addr: iroh::EndpointAddr) -> Self {
        Self {
            endpoint,
            remote_addr,
        }
    }

    /// Close the adapter-owned client endpoint.
    pub async fn close(&self) {
        self.endpoint.close().await;
    }
}

impl AgentRpcTransport for NativeTransport {
    fn send_agent_rpc_request(&self, request: AgentRpcRequest) -> TransportFuture<'_> {
        Box::pin(async move {
            send_agent_rpc_request(&self.endpoint, self.remote_addr.clone(), &request).await
        })
    }

    fn send_process_port_rpc_request(
        &self,
        request: DaemonSessionRpcRequest,
    ) -> ProcessPortTransportFuture<'_> {
        Box::pin(async move {
            send_process_port_rpc_request(&self.endpoint, self.remote_addr.clone(), &request).await
        })
    }
}

/// Options for a native agent RPC client endpoint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AgentRpcClientOptions {
    /// Disable relays and port mapping for fully direct/local connections.
    pub no_relay: bool,
}

/// Bind a native iroh endpoint suitable for issuing agent RPC requests.
pub async fn bind_agent_rpc_client_endpoint(
    options: AgentRpcClientOptions,
) -> AgentResult<iroh::Endpoint> {
    let mut builder = if options.no_relay {
        let mut builder = iroh::Endpoint::builder(iroh::endpoint::presets::Empty);
        builder = builder.relay_mode(iroh::RelayMode::Disabled);
        builder = builder.portmapper_config(iroh::endpoint::PortmapperConfig::Disabled);
        builder
    } else {
        iroh::Endpoint::builder(iroh::endpoint::presets::N0)
    };
    builder = builder.crypto_provider(crypto_provider());
    builder.bind().await.map_err(|error| AgentError {
        kind: AgentErrorKind::Execution,
        message: format!("failed to bind agent RPC client endpoint: {error}"),
        path: None,
        entity: None,
        retryable: true,
    })
}

/// Send one typed agent RPC request over a native iroh bidirectional stream.
pub async fn send_agent_rpc_request(
    endpoint: &iroh::Endpoint,
    remote_addr: iroh::EndpointAddr,
    request: &AgentRpcRequest,
) -> AgentResult<AgentRpcReply> {
    request.validate()?;
    assert_eq!(request.protocol_version, AGENT_RPC_PROTOCOL_VERSION);
    assert!(!request.request_id.is_empty());
    let connection = endpoint
        .connect(remote_addr, IROH_AGENT_RPC_ALPN.as_bytes())
        .await
        .map_err(|error| AgentError {
            kind: AgentErrorKind::Execution,
            message: format!("failed to connect agent RPC ALPN '{IROH_AGENT_RPC_ALPN}': {error}"),
            path: None,
            entity: None,
            retryable: true,
        })?;
    let (mut send, mut recv) = connection.open_bi().await.map_err(|error| AgentError {
        kind: AgentErrorKind::Execution,
        message: format!("failed to open agent RPC bidirectional stream: {error}"),
        path: None,
        entity: None,
        retryable: true,
    })?;

    let request_bytes = encode_request(request)?;
    write_frame(&mut send, &request_bytes).await?;
    send.finish().map_err(|error| AgentError {
        kind: AgentErrorKind::Execution,
        message: format!("failed to finish agent RPC request stream: {error}"),
        path: None,
        entity: None,
        retryable: true,
    })?;

    let reply_bytes = read_frame(&mut recv).await?;
    let reply = decode_reply(&reply_bytes)?;
    assert!(!reply.request_id.is_empty());
    assert_eq!(reply.protocol_version, request.protocol_version);
    if reply.request_id != request.request_id {
        return Err(AgentError::validation(
            format!(
                "agent RPC reply request_id '{}' did not match request_id '{}'",
                reply.request_id, request.request_id
            ),
            Some("request_id"),
        ));
    }
    if reply.protocol_version != request.protocol_version {
        return Err(AgentError::validation(
            format!(
                "agent RPC reply protocol_version {} did not match request protocol_version {}",
                reply.protocol_version, request.protocol_version
            ),
            Some("protocol_version"),
        ));
    }
    Ok(reply)
}

/// Send one typed daemon process-port / live-preview RPC request over a native iroh stream.
pub async fn send_process_port_rpc_request(
    endpoint: &iroh::Endpoint,
    remote_addr: iroh::EndpointAddr,
    request: &DaemonSessionRpcRequest,
) -> AgentResult<DaemonSessionRpcReply> {
    if request.request_id.trim().is_empty() {
        return Err(AgentError::validation(
            "process-port RPC request_id must not be empty",
            Some("request_id"),
        ));
    }
    if request.protocol_version != AGENT_RPC_PROTOCOL_VERSION {
        return Err(AgentError::validation(
            format!(
                "process-port RPC protocol_version {} does not match expected {AGENT_RPC_PROTOCOL_VERSION}",
                request.protocol_version
            ),
            Some("protocol_version"),
        ));
    }
    let request_bytes = serde_json::to_vec(request).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("failed to encode process-port RPC request: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })?;
    let reply_bytes = exchange_raw_rpc_frame(endpoint, remote_addr, &request_bytes).await?;
    let reply: DaemonSessionRpcReply =
        serde_json::from_slice(&reply_bytes).map_err(|error| AgentError {
            kind: AgentErrorKind::Serialization,
            message: format!("invalid process-port RPC reply JSON: {error}"),
            path: None,
            entity: None,
            retryable: false,
        })?;
    if reply.request_id != request.request_id {
        return Err(AgentError::validation(
            format!(
                "process-port RPC reply request_id '{}' did not match request_id '{}'",
                reply.request_id, request.request_id
            ),
            Some("request_id"),
        ));
    }
    Ok(reply)
}

async fn exchange_raw_rpc_frame(
    endpoint: &iroh::Endpoint,
    remote_addr: iroh::EndpointAddr,
    request_bytes: &[u8],
) -> AgentResult<Vec<u8>> {
    let connection = endpoint
        .connect(remote_addr, IROH_AGENT_RPC_ALPN.as_bytes())
        .await
        .map_err(|error| AgentError {
            kind: AgentErrorKind::Execution,
            message: format!("failed to connect agent RPC ALPN '{IROH_AGENT_RPC_ALPN}': {error}"),
            path: None,
            entity: None,
            retryable: true,
        })?;
    let (mut send, mut recv) = connection.open_bi().await.map_err(|error| AgentError {
        kind: AgentErrorKind::Execution,
        message: format!("failed to open agent RPC bidirectional stream: {error}"),
        path: None,
        entity: None,
        retryable: true,
    })?;
    write_frame(&mut send, request_bytes).await?;
    send.finish().map_err(|error| AgentError {
        kind: AgentErrorKind::Execution,
        message: format!("failed to finish agent RPC request stream: {error}"),
        path: None,
        entity: None,
        retryable: true,
    })?;
    read_frame(&mut recv).await
}

fn crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn encode_request(request: &AgentRpcRequest) -> AgentResult<Vec<u8>> {
    serde_json::to_vec(request).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("failed to encode agent RPC request: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })
}

fn decode_reply(bytes: &[u8]) -> AgentResult<AgentRpcReply> {
    serde_json::from_slice(bytes).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("invalid agent RPC reply JSON: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })
}

async fn read_frame<R>(reader: &mut R) -> AgentResult<Vec<u8>>
where
    R: tokio::io::AsyncRead + Unpin,
{
    let len = reader.read_u32().await.map_err(io_error)?;
    let len = usize::try_from(len).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("agent RPC frame length does not fit usize: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })?;
    if len > MAX_AGENT_RPC_CLIENT_FRAME_BYTES {
        return Err(AgentError::validation(
            format!(
                "agent RPC reply length {len} exceeds maximum {MAX_AGENT_RPC_CLIENT_FRAME_BYTES}"
            ),
            None,
        ));
    }

    assert!(len <= MAX_AGENT_RPC_CLIENT_FRAME_BYTES);
    assert!(u32::try_from(len).is_ok());
    let mut buf = vec![0_u8; len];
    reader.read_exact(&mut buf).await.map_err(io_error)?;
    Ok(buf)
}

async fn write_frame<W>(writer: &mut W, bytes: &[u8]) -> AgentResult<()>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    if bytes.len() > MAX_AGENT_RPC_CLIENT_FRAME_BYTES {
        return Err(AgentError::validation(
            format!(
                "agent RPC request length {} exceeds maximum {MAX_AGENT_RPC_CLIENT_FRAME_BYTES}",
                bytes.len()
            ),
            None,
        ));
    }
    assert!(bytes.len() <= MAX_AGENT_RPC_CLIENT_FRAME_BYTES);
    assert!(u32::try_from(bytes.len()).is_ok());
    let len = u32::try_from(bytes.len()).map_err(|error| AgentError {
        kind: AgentErrorKind::Serialization,
        message: format!("agent RPC request length does not fit u32: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })?;
    writer.write_u32(len).await.map_err(io_error)?;
    writer.write_all(bytes).await.map_err(io_error)?;
    writer.flush().await.map_err(io_error)
}

fn io_error(error: std::io::Error) -> AgentError {
    AgentError {
        kind: AgentErrorKind::Execution,
        message: format!("agent RPC client stream I/O failed: {error}"),
        path: None,
        entity: None,
        retryable: true,
    }
}
