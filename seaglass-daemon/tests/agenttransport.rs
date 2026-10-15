#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(
    unknown_lints,
    ambient_clock,
    ignored_result,
    no_panic,
    no_unwrap,
    non_trait_imports,
    reason = "native transport integration tests keep local iroh harness plumbing explicit"
)]

use std::sync::Arc;
use std::time::Duration;

use seaglass_agent_session::rpc::{
    AgentRpcCall, AgentRpcOutcome, AgentRpcRequest, IROH_AGENT_RPC_ALPN,
};
use seaglass_agent_session::AgentErrorKind;
use seaglass_daemon::agent_rpc::handle_agent_rpc_stream;
use seaglass_daemon::agent_rpc_client::{
    bind_agent_rpc_client_endpoint, AgentRpcClientOptions, AgentRpcTransport, NativeTransport,
};
use seaglass_daemon::state::AppState;

const CLOSE_TIMEOUT_SECS: u64 = 3;

async fn bind_local_test_endpoint() -> iroh::Endpoint {
    iroh::Endpoint::builder(iroh::endpoint::presets::Empty)
        .relay_mode(iroh::RelayMode::Disabled)
        .portmapper_config(iroh::endpoint::PortmapperConfig::Disabled)
        .crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .bind()
        .await
        .expect("bind local endpoint")
}

#[tokio::test]
async fn native_transport_round_trips_observe_request() {
    let server = bind_local_test_endpoint().await;
    server.set_alpns(vec![IROH_AGENT_RPC_ALPN.as_bytes().to_vec()]);
    let client = bind_agent_rpc_client_endpoint(AgentRpcClientOptions { no_relay: true })
        .await
        .expect("bind client endpoint");
    let state = Arc::new(AppState::new_at(
        "client-test-node".to_string(),
        web_time::Instant::now(),
    ));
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
        let conn = incoming.await.expect("accept connection");
        let (mut send, mut recv) = conn.accept_bi().await.expect("accept stream");
        handle_agent_rpc_stream(state, &mut recv, &mut send)
            .await
            .expect("handle stream");
        send.finish().expect("finish reply stream");
        let _ = tokio::time::timeout(Duration::from_secs(CLOSE_TIMEOUT_SECS), conn.closed()).await;
    });

    let transport = NativeTransport::new(client, server_addr);
    let request = AgentRpcRequest::new("client-req-1", AgentRpcCall::Observe);
    let reply = transport
        .send_agent_rpc_request(request)
        .await
        .expect("send request");

    transport.close().await;
    server.close().await;
    server_task.await.expect("server task joins");

    assert_eq!(reply.request_id, "client-req-1");
    assert!(matches!(reply.outcome, AgentRpcOutcome::Ok { .. }));
}

#[tokio::test]
async fn native_transport_rejects_invalid_request_before_connecting() {
    let client = bind_agent_rpc_client_endpoint(AgentRpcClientOptions { no_relay: true })
        .await
        .expect("bind client endpoint");
    let remote_addr = iroh::EndpointAddr::from(iroh::SecretKey::generate().public());
    let transport = NativeTransport::new(client, remote_addr);
    let mut request = AgentRpcRequest::new("invalid-request", AgentRpcCall::Observe);
    request.request_id.clear();

    let error = transport
        .send_agent_rpc_request(request)
        .await
        .expect_err("invalid request is rejected before connecting");
    transport.close().await;

    assert_eq!(error.kind, AgentErrorKind::Validation);
    assert_eq!(error.path.as_deref(), Some("request_id"));
    assert!(!error.retryable);
}
