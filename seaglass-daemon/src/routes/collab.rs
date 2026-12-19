//! HTTP route handlers for Reactive 6-Type Charts, 3-Scope Signed Share Tickets,
//! P2P CRDT Sync, and Ephemeral Presence.

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "HTTP shell boundary supplies default wall-clock timestamps when callers omit explicit test clocks"
    )
)]
fn current_epoch_secs() -> u64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(duration) => duration.as_secs(),
        Err(_) => 0,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "HTTP shell boundary supplies default wall-clock timestamps when callers omit explicit test clocks"
    )
)]
fn current_epoch_ms() -> u64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(duration) => match u64::try_from(duration.as_millis()) {
            Ok(ms) => ms,
            Err(_) => u64::MAX,
        },
        Err(_) => 0,
    }
}

/// Attach all collaboration and chart routes to a router backed by `state`.
pub fn build_router(state: std::sync::Arc<crate::state::AppState>) -> axum::Router {
    axum::Router::new()
        .route(
            "/charts/aggregate",
            axum::routing::post(chart_aggregate_handler),
        )
        .route(
            "/share/tickets",
            axum::routing::post(mint_share_ticket_handler).get(list_share_tickets_handler),
        )
        .route(
            "/share/tickets/revoke",
            axum::routing::post(revoke_share_ticket_handler),
        )
        .route(
            "/share/verify",
            axum::routing::post(verify_share_ticket_handler),
        )
        .route("/p2p/sync", axum::routing::post(p2p_sync_handler))
        .route(
            "/p2p/presence",
            axum::routing::post(p2p_presence_upsert_handler).get(p2p_presence_list_handler),
        )
        .with_state(state)
}

/// `POST /charts/aggregate` — compute deterministic 6-type chart series + Vega-Lite JSON.
pub async fn chart_aggregate_handler(
    axum::Json(request): axum::Json<crate::collab::ChartAggregateRequest>,
) -> Result<axum::Json<crate::collab::ChartAggregateResponse>, crate::errors::DaemonError> {
    let response = tokio::task::spawn_blocking(move || execute_chart_aggregate(request))
        .await
        .map_err(|error| {
            crate::errors::DaemonError::Execution(format!("chart aggregate task failed: {error}"))
        })??;
    Ok(axum::Json(response))
}

fn execute_chart_aggregate(
    request: crate::collab::ChartAggregateRequest,
) -> Result<crate::collab::ChartAggregateResponse, crate::errors::DaemonError> {
    debug_assert_ne!(request.spec.x_column, "");
    let tabular = crate::workbench::TabularInput {
        input_csv: request.input_csv,
        input_rows: request.input_rows,
        arrow_ipc_base64: request.arrow_ipc_base64,
    };
    let dataframe = crate::workbench::decode_tabular_input(
        &tabular,
        crate::workbench::MAX_WORKBENCH_PAYLOAD_BYTES,
    )
    .map_err(crate::workbench::httphelp::payload_error_to_daemon)?;
    let brush_promotion = match request.brush.as_ref() {
        Some(brush) => Some(
            crate::collab::promote_brush_to_filter(brush)
                .map_err(crate::errors::DaemonError::DataParsing)?,
        ),
        None => None,
    };
    let result =
        crate::collab::aggregate_chart_dataframe(&request.spec, &dataframe, request.brush.as_ref())
            .map_err(crate::errors::DaemonError::DataParsing)?;
    let vega_lite = request.spec.to_vega_lite_json();
    debug_assert!(vega_lite.is_object());
    Ok(crate::collab::ChartAggregateResponse {
        result,
        vega_lite,
        brush_promotion,
    })
}

/// `POST /share/tickets` — mint a signed, expiring, capability-scoped share ticket.
pub async fn mint_share_ticket_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
    axum::Json(request): axum::Json<crate::collab::TicketMintHttpRequest>,
) -> Result<axum::Json<crate::collab::TicketMintHttpResponse>, crate::errors::DaemonError> {
    debug_assert!(std::sync::Arc::strong_count(&state) >= 1);
    let now = current_epoch_secs();
    let mut hub = state.collab.write().await;
    let response = hub
        .mint_ticket(request, now)
        .map_err(crate::errors::DaemonError::DataParsing)?;
    Ok(axum::Json(response))
}

/// `GET /share/tickets` — list minted share tickets and revocation status.
pub async fn list_share_tickets_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
) -> axum::Json<crate::collab::TicketListResponse> {
    debug_assert!(std::sync::Arc::strong_count(&state) >= 1);
    let hub = state.collab.read().await;
    axum::Json(hub.list_tickets())
}

/// `POST /share/tickets/revoke` — immediately revoke a share ticket ID.
pub async fn revoke_share_ticket_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
    axum::Json(request): axum::Json<crate::collab::TicketRevokeRequest>,
) -> Result<axum::Json<crate::collab::TicketRevokeResponse>, crate::errors::DaemonError> {
    debug_assert!(std::sync::Arc::strong_count(&state) >= 1);
    let mut hub = state.collab.write().await;
    let response = hub
        .revoke_ticket(request.ticket_id)
        .map_err(crate::errors::DaemonError::DataParsing)?;
    Ok(axum::Json(response))
}

/// `POST /share/verify` — fail-closed share ticket verification for an action.
pub async fn verify_share_ticket_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
    axum::Json(request): axum::Json<crate::collab::TicketVerifyHttpRequest>,
) -> axum::Json<crate::collab::VerifyTicketDecision> {
    debug_assert!(std::sync::Arc::strong_count(&state) >= 1);
    let now = current_epoch_secs();
    let hub = state.collab.read().await;
    axum::Json(hub.verify_ticket(&request, now))
}

/// `POST /p2p/sync` — durable CRDT head/delta exchange guarded by share ticket scope.
pub async fn p2p_sync_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
    axum::Json(request): axum::Json<crate::collab::PeerSyncRequest>,
) -> Result<axum::Json<crate::collab::PeerSyncResponse>, crate::errors::DaemonError> {
    debug_assert!(std::sync::Arc::strong_count(&state) >= 1);
    let now = current_epoch_secs();
    let mut hub = state.collab.write().await;
    let response = hub.apply_sync(request, now)?;
    Ok(axum::Json(response))
}

/// `POST /p2p/presence` — ephemeral presence upsert (never enters CRDT document history).
pub async fn p2p_presence_upsert_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
    axum::Json(request): axum::Json<crate::collab::PresenceUpsertRequest>,
) -> Result<axum::Json<crate::collab::PresenceListResponse>, crate::errors::DaemonError> {
    debug_assert!(std::sync::Arc::strong_count(&state) >= 1);
    let now_ms = current_epoch_ms();
    let mut hub = state.collab.write().await;
    let response = hub
        .upsert_presence(request, now_ms)
        .map_err(crate::errors::DaemonError::DataParsing)?;
    Ok(axum::Json(response))
}

/// `GET /p2p/presence?doc_id=...` — list active ephemeral collaborator/agent cursors.
pub async fn p2p_presence_list_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
    axum::extract::Query(query): axum::extract::Query<crate::collab::PresenceListQuery>,
) -> axum::Json<crate::collab::PresenceListResponse> {
    debug_assert!(std::sync::Arc::strong_count(&state) >= 1);
    let now_ms = current_epoch_ms();
    let hub = state.collab.read().await;
    axum::Json(hub.list_presence(&query.doc_id, now_ms))
}
