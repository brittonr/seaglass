//! Loopback-validated HTTP client, DTOs, and UI mappers for reactive charts, P2P sync, presence,
//! and 3-scope signed share tickets.

pub mod api;
pub mod mapping;
pub mod transport;
pub mod wire;

#[cfg(test)]
mod tests;

pub use api::{
    aggregate_chart, build_endpoint_url, build_presence_query_url, decode_chart_aggregate_response,
    decode_list_tickets_response, decode_mint_ticket_response, decode_p2p_sync_response,
    decode_presence_response, decode_revoke_ticket_response, decode_verify_ticket_response,
    fetch_p2p_presence, list_share_tickets, mint_share_ticket, publish_p2p_presence,
    revoke_share_ticket, sync_p2p_document, verify_share_ticket, ClientError, PresenceFetchRequest,
    PresenceQuerySpec, RouteSpec, ROUTE_CHARTS_AGGREGATE, ROUTE_P2P_PRESENCE, ROUTE_P2P_SYNC,
    ROUTE_SHARE_TICKETS, ROUTE_SHARE_TICKETS_REVOKE, ROUTE_SHARE_VERIFY,
};
pub use mapping::{
    map_aggregate_response_to_ui_state, map_kernel_kind_to_ui, map_kernel_series_to_ui,
    map_kernel_spec_to_ui, map_presence_response_to_badges, map_share_ticket_scope_to_ui,
    map_share_tickets_to_badges, map_ui_brush_to_kernel, map_ui_kind_to_kernel,
    map_ui_spec_to_kernel,
};
pub use wire::{
    DaemonChartAggregateRequestDto, DaemonChartAggregateResponseDto,
    DaemonListShareTicketsResponseDto, DaemonMintShareTicketRequestDto,
    DaemonMintShareTicketResponseDto, DaemonP2pSyncRequestDto, DaemonP2pSyncResponseDto,
    DaemonPresenceCursorDto, DaemonPresenceResponseDto, DaemonPublishPresenceRequestDto,
    DaemonRevokeShareTicketRequestDto, DaemonRevokeShareTicketResponseDto,
    DaemonShareTicketActionDto, DaemonShareTicketClaimsDto, DaemonShareTicketListEntryDto,
    DaemonShareTicketScopeDto, DaemonVerifyShareTicketRequestDto,
    DaemonVerifyShareTicketResponseDto,
};
