//! Reactive Dioxus `spawn` dispatchers for chart aggregation, P2P sync, presence, and share tickets.

use dioxus::prelude::*;

const MAX_SYNC_HEADS_U32: u32 = 10_000;

pub(super) struct SyncP2pInput {
    pub daemon_base_url: String,
    pub doc_id: String,
    pub peer_id: String,
}

pub(super) struct PublishPresenceInput {
    pub daemon_base_url: String,
    pub doc_id: String,
    pub peer_id: String,
    pub display_label: String,
    pub is_agent: bool,
}

pub(super) struct MintShareTicketInput {
    pub daemon_base_url: String,
    pub doc_id: String,
    pub scope: crate::services::collab::DaemonShareTicketScopeDto,
    pub ttl_secs: u64,
}

pub(super) struct RevokeShareTicketInput {
    pub daemon_base_url: String,
    pub ticket_id: String,
}

pub(super) fn spawn_aggregate_chart(
    mut state_signal: Signal<seaglass_ui::components::charts::ChartStudioState>,
    daemon_base_url: String,
    input_csv: Option<String>,
) {
    debug_assert_ne!(daemon_base_url.len(), 0);
    let snapshot = state_signal();
    let kernel_spec = crate::services::collab::map_ui_spec_to_kernel(&snapshot.spec);
    let kernel_brush = snapshot
        .brush
        .as_ref()
        .and_then(crate::services::collab::map_ui_brush_to_kernel);
    let request = crate::services::collab::DaemonChartAggregateRequestDto {
        spec: kernel_spec,
        input_csv,
        input_rows: None,
        arrow_ipc_base64: None,
        brush: kernel_brush,
    };
    debug_assert_ne!(request.spec.x_column.len(), 0);
    spawn(async move {
        state_signal.write().is_loading = true;
        let result = crate::services::collab::aggregate_chart(&daemon_base_url, &request).await;
        let mut guard = state_signal.write();
        match result {
            Ok(response) => {
                let rows = response.result.total_rows;
                crate::services::collab::map_aggregate_response_to_ui_state(&mut guard, &response);
                guard.status_message = Some(format!(
                    "Aggregated {} chart across {rows} row(s).",
                    guard.spec.kind.label()
                ));
            }
            Err(error) => {
                guard.is_loading = false;
                guard.status_message = Some(error.to_string());
            }
        }
    });
}

pub(super) fn spawn_sync_p2p(
    mut state_signal: Signal<seaglass_ui::components::charts::ChartStudioState>,
    input: SyncP2pInput,
) {
    debug_assert_ne!(input.daemon_base_url.len(), 0);
    debug_assert_ne!(input.doc_id.len(), 0);
    spawn(async move {
        state_signal.write().is_loading = true;
        let request = crate::services::collab::DaemonP2pSyncRequestDto {
            ticket: None,
            doc_id: input.doc_id,
            peer_id: input.peer_id,
            heads_hex: Vec::new(),
            delta_base64: None,
            now_epoch_secs: None,
        };
        let result =
            crate::services::collab::sync_p2p_document(&input.daemon_base_url, &request).await;
        let mut guard = state_signal.write();
        guard.is_loading = false;
        match result {
            Ok(response) => {
                let head_count = match u32::try_from(response.converged_heads_hex.len()) {
                    Ok(val) => val.min(MAX_SYNC_HEADS_U32),
                    Err(_) => MAX_SYNC_HEADS_U32,
                };
                guard.sync_heads_count = head_count;
                guard.status_message = Some(format!(
                    "CRDT converged ({head_count} head(s), {} change(s)).",
                    response.change_count
                ));
            }
            Err(error) => {
                guard.status_message = Some(error.to_string());
            }
        }
    });
}

pub(super) fn spawn_publish_presence(
    mut state_signal: Signal<seaglass_ui::components::charts::ChartStudioState>,
    input: PublishPresenceInput,
) {
    debug_assert_ne!(input.daemon_base_url.len(), 0);
    debug_assert_ne!(input.peer_id.len(), 0);
    let current_column = Some(state_signal().spec.x_column);
    let current_node = Some(state_signal().spec.id);
    spawn(async move {
        state_signal.write().is_loading = true;
        let request = crate::services::collab::DaemonPublishPresenceRequestDto {
            doc_id: input.doc_id,
            peer_id: input.peer_id,
            display_label: input.display_label,
            node_id: current_node,
            column: current_column,
            is_agent: input.is_agent,
            updated_epoch_ms: None,
        };
        let result =
            crate::services::collab::publish_p2p_presence(&input.daemon_base_url, &request).await;
        let mut guard = state_signal.write();
        guard.is_loading = false;
        match result {
            Ok(response) => {
                let badges = crate::services::collab::map_presence_response_to_badges(&response);
                let count = badges.len();
                guard.set_presence(&badges);
                guard.status_message = Some(format!(
                    "Ephemeral presence updated ({count} active peer(s))."
                ));
            }
            Err(error) => {
                guard.status_message = Some(error.to_string());
            }
        }
    });
}

pub(super) fn spawn_mint_share_ticket(
    mut state_signal: Signal<seaglass_ui::components::charts::ChartStudioState>,
    input: MintShareTicketInput,
) {
    debug_assert_ne!(input.daemon_base_url.len(), 0);
    debug_assert_ne!(input.doc_id.len(), 0);
    spawn(async move {
        state_signal.write().is_loading = true;
        let request = crate::services::collab::DaemonMintShareTicketRequestDto {
            doc_id: input.doc_id,
            scope: input.scope,
            ttl_secs: input.ttl_secs,
            ticket_id: None,
            now_epoch_secs: None,
        };
        let result =
            crate::services::collab::mint_share_ticket(&input.daemon_base_url, &request).await;
        let mut guard = state_signal.write();
        guard.is_loading = false;
        match result {
            Ok(response) => {
                let ui_scope =
                    crate::services::collab::map_share_ticket_scope_to_ui(response.claims.scope);
                let badge = seaglass_ui::components::charts::ShareTicketBadge {
                    ticket_id: response.claims.ticket_id.clone(),
                    doc_id: response.claims.doc_id,
                    scope: ui_scope,
                    expires_epoch_secs: response.claims.expires_epoch_secs,
                    is_revoked: response.is_revoked,
                };
                guard.active_ticket_scope = Some(ui_scope);
                guard.share_tickets.push(badge);
                guard.status_message = Some(format!(
                    "Minted {} share ticket {}.",
                    ui_scope.label(),
                    response.claims.ticket_id
                ));
            }
            Err(error) => {
                guard.status_message = Some(error.to_string());
            }
        }
    });
}

pub(super) fn spawn_revoke_share_ticket(
    mut state_signal: Signal<seaglass_ui::components::charts::ChartStudioState>,
    input: RevokeShareTicketInput,
) {
    debug_assert_ne!(input.daemon_base_url.len(), 0);
    debug_assert_ne!(input.ticket_id.len(), 0);
    spawn(async move {
        state_signal.write().is_loading = true;
        let request = crate::services::collab::DaemonRevokeShareTicketRequestDto {
            ticket_id: input.ticket_id.clone(),
        };
        let result =
            crate::services::collab::revoke_share_ticket(&input.daemon_base_url, &request).await;
        let mut guard = state_signal.write();
        guard.is_loading = false;
        match result {
            Ok(response) => {
                for ticket in &mut guard.share_tickets {
                    if ticket.ticket_id == response.ticket_id {
                        ticket.is_revoked = response.is_revoked;
                    }
                }
                guard.status_message =
                    Some(format!("Revoked share ticket {}.", response.ticket_id));
            }
            Err(error) => {
                guard.status_message = Some(error.to_string());
            }
        }
    });
}
