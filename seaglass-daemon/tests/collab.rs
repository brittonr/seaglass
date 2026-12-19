//! Integration tests for 3-scope signed share tickets, `POST /p2p/sync`,
//! and ephemeral `POST|GET /p2p/presence`.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt as _;
use seaglass_daemon::collab::{
    PeerSyncResponse, PresenceListResponse, ShareTicketAction, ShareTicketScope,
    TicketListResponse, TicketMintHttpResponse, TicketRevokeResponse, VerifyTicketDecision,
    SHARE_TICKET_PREFIX, SHARE_TICKET_SCHEMA_VERSION,
};
use seaglass_daemon::routes::collab::build_router;
use seaglass_daemon::state::AppState;
use tower::ServiceExt as _;

fn test_router() -> axum::Router {
    let state = Arc::new(AppState::new_at(
        "test-daemon-node-01".to_string(),
        web_time::Instant::now(),
    ));
    build_router(state)
}

async fn post_json(
    router: &axum::Router,
    uri: &str,
    payload: serde_json::Value,
) -> (StatusCode, serde_json::Value) {
    let req = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(payload.to_string()))
        .expect("build request");
    let resp = router.clone().oneshot(req).await.expect("route call");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let json = serde_json::from_slice(&bytes).expect("valid json response");
    (status, json)
}

async fn get_json(router: &axum::Router, uri: &str) -> (StatusCode, serde_json::Value) {
    let req = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .body(Body::empty())
        .expect("build get request");
    let resp = router.clone().oneshot(req).await.expect("route call");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let json = serde_json::from_slice(&bytes).expect("valid json response");
    (status, json)
}

#[tokio::test]
async fn share_tickets_enforce_three_scopes_expiry_revocation_tamper_and_host_connector_denial() {
    let router = test_router();
    let now: u64 = 1_700_000_000;

    let scopes = [
        (
            "tkt-ro",
            ShareTicketScope::ReadOnlyDashboard,
            true,
            false,
            false,
        ),
        (
            "tkt-if",
            ShareTicketScope::InteractiveFilter,
            true,
            true,
            false,
        ),
        (
            "tkt-ce",
            ShareTicketScope::CollaboratorEdit,
            true,
            true,
            true,
        ),
    ];

    let mut minted_tokens = Vec::new();
    for (ticket_id, scope, can_read, can_filter, can_edit) in scopes {
        let (status, json) = post_json(
            &router,
            "/share/tickets",
            serde_json::json!({
                "doc_id": "doc-main",
                "scope": scope,
                "ttl_secs": 300,
                "ticket_id": ticket_id,
                "now_epoch_secs": now
            }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let minted: TicketMintHttpResponse = serde_json::from_value(json).expect("mint response");
        assert!(minted.ticket.starts_with(SHARE_TICKET_PREFIX));
        assert_eq!(minted.claims.schema_version, SHARE_TICKET_SCHEMA_VERSION);
        assert_eq!(minted.claims.expires_epoch_secs, now + 300);

        for (action, expected) in [
            (ShareTicketAction::Read, can_read),
            (ShareTicketAction::Filter, can_filter),
            (ShareTicketAction::Edit, can_edit),
            (ShareTicketAction::HostConnector, false),
        ] {
            let (v_status, v_json) = post_json(
                &router,
                "/share/verify",
                serde_json::json!({
                    "ticket": minted.ticket,
                    "action": action,
                    "now_epoch_secs": now + 60
                }),
            )
            .await;
            assert_eq!(v_status, StatusCode::OK);
            let decision: VerifyTicketDecision = serde_json::from_value(v_json).expect("decision");
            assert_eq!(
                decision.allowed, expected,
                "scope={scope:?} action={action:?} mismatch"
            );
        }
        minted_tokens.push((ticket_id.to_string(), minted.ticket));
    }

    let (list_status, list_json) = get_json(&router, "/share/tickets").await;
    assert_eq!(list_status, StatusCode::OK);
    let list: TicketListResponse = serde_json::from_value(list_json).expect("list");
    assert_eq!(list.tickets.len(), 3);

    let edit_ticket = &minted_tokens[2].1;
    let (_, exp_json) = post_json(
        &router,
        "/share/verify",
        serde_json::json!({
            "ticket": edit_ticket,
            "action": "read",
            "now_epoch_secs": now + 300
        }),
    )
    .await;
    let exp: VerifyTicketDecision = serde_json::from_value(exp_json).expect("expired");
    assert!(!exp.allowed);

    let mut tampered = edit_ticket.clone();
    tampered.push_str("AAAA");
    let (_, tamp_json) = post_json(
        &router,
        "/share/verify",
        serde_json::json!({
            "ticket": tampered,
            "action": "read",
            "now_epoch_secs": now + 10
        }),
    )
    .await;
    let tamp: VerifyTicketDecision = serde_json::from_value(tamp_json).expect("tampered");
    assert!(!tamp.allowed);

    let (rev_status, rev_json) = post_json(
        &router,
        "/share/tickets/revoke",
        serde_json::json!({ "ticket_id": "tkt-ce" }),
    )
    .await;
    assert_eq!(rev_status, StatusCode::OK);
    let rev: TicketRevokeResponse = serde_json::from_value(rev_json).expect("revoke");
    assert!(rev.revoked);

    let (_, after_rev_json) = post_json(
        &router,
        "/share/verify",
        serde_json::json!({
            "ticket": edit_ticket,
            "action": "edit",
            "now_epoch_secs": now + 10
        }),
    )
    .await;
    let after_rev: VerifyTicketDecision = serde_json::from_value(after_rev_json).expect("revoked");
    assert!(!after_rev.allowed);
}

#[tokio::test]
async fn p2p_sync_enforces_ticket_scope_and_ephemeral_presence_never_mutates_sync_history() {
    let router = test_router();
    let now: u64 = 1_700_000_000;

    let (_, ro_json) = post_json(
        &router,
        "/share/tickets",
        serde_json::json!({
            "doc_id": "doc-collab",
            "scope": "read_only_dashboard",
            "ttl_secs": 300,
            "now_epoch_secs": now
        }),
    )
    .await;
    let ro: TicketMintHttpResponse = serde_json::from_value(ro_json).expect("ro mint");

    let (_, edit_json) = post_json(
        &router,
        "/share/tickets",
        serde_json::json!({
            "doc_id": "doc-collab",
            "scope": "collaborator_edit",
            "ttl_secs": 300,
            "now_epoch_secs": now
        }),
    )
    .await;
    let edit: TicketMintHttpResponse = serde_json::from_value(edit_json).expect("edit mint");

    let (denied_status, _) = post_json(
        &router,
        "/p2p/sync",
        serde_json::json!({
            "ticket": ro.ticket,
            "doc_id": "doc-collab",
            "peer_id": "peer-ro",
            "heads_hex": [],
            "delta_base64": "AQIDBA==",
            "now_epoch_secs": now + 10
        }),
    )
    .await;
    assert_eq!(denied_status, StatusCode::FORBIDDEN);

    let (ok_status, sync_json) = post_json(
        &router,
        "/p2p/sync",
        serde_json::json!({
            "ticket": edit.ticket,
            "doc_id": "doc-collab",
            "peer_id": "peer-editor",
            "heads_hex": [],
            "delta_base64": "AQIDBA==",
            "now_epoch_secs": now + 10
        }),
    )
    .await;
    assert_eq!(ok_status, StatusCode::OK);
    let synced: PeerSyncResponse = serde_json::from_value(sync_json).expect("sync resp");
    assert_eq!(synced.change_count, 1);
    assert_eq!(synced.converged_heads_hex.len(), 1);

    let (p_status, p_json) = post_json(
        &router,
        "/p2p/presence",
        serde_json::json!({
            "doc_id": "doc-collab",
            "peer_id": "agent-1",
            "display_label": "Studio Agent",
            "node_id": "chart_main",
            "column": "amount",
            "is_agent": true,
            "updated_epoch_ms": 1_700_000_010_000_u64
        }),
    )
    .await;
    assert_eq!(p_status, StatusCode::OK);
    let presence: PresenceListResponse = serde_json::from_value(p_json).expect("presence");
    assert_eq!(presence.active_peers.len(), 1);
    assert!(presence.active_peers[0].is_agent);

    let (read_status, read_sync_json) = post_json(
        &router,
        "/p2p/sync",
        serde_json::json!({
            "ticket": ro.ticket,
            "doc_id": "doc-collab",
            "peer_id": "peer-ro",
            "heads_hex": [],
            "now_epoch_secs": now + 15
        }),
    )
    .await;
    assert_eq!(read_status, StatusCode::OK);
    let read_sync: PeerSyncResponse = serde_json::from_value(read_sync_json).expect("read sync");
    assert_eq!(read_sync.change_count, synced.change_count);
    assert_eq!(read_sync.converged_heads_hex, synced.converged_heads_hex);
}
