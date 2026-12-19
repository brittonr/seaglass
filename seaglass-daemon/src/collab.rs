//! Reactive 6-type chart aggregation, 3-scope signed share tickets,
//! durable P2P sync state, and ephemeral presence hub for `seaglass-daemon`.

pub mod chartbins;
pub mod chartdto;
pub mod chartexec;
pub mod chartmath;
pub mod charts;
pub mod hubdto;
pub mod store;
pub mod ticketdto;
pub mod tickets;

pub use chartdto::{
    BarEntry, BoxPlotQuantiles, BrushFilterPromotion, ChartAggregateRequest,
    ChartAggregateResponse, ChartAggregationResult, ChartBrushSelection, ChartDataSeries,
    ChartKind, ChartPoint, ChartSpec, HeatmapCell, HistogramBin, DEFAULT_CHART_MAX_BINS,
    DEFAULT_CHART_MAX_POINTS, HARD_CHART_MAX_BINS, HARD_CHART_MAX_POINTS,
};
pub use chartexec::aggregate_chart_dataframe;
pub use charts::promote_brush_to_filter;
pub use hubdto::{
    PeerSyncRequest, PeerSyncResponse, PresenceCursorDto, PresenceListQuery, PresenceListResponse,
    PresenceUpsertRequest, TicketListItem, TicketListResponse, TicketMintHttpRequest,
    TicketMintHttpResponse, TicketRevokeRequest, TicketRevokeResponse, TicketVerifyHttpRequest,
    CRDT_SYNC_SCHEMA_VERSION, DEFAULT_PRESENCE_TTL_MS,
};
pub use store::MultiplayerHub;
pub use ticketdto::{
    MintTicketRequest, ShareTicketAction, ShareTicketClaims, ShareTicketScope,
    SignedShareTicketEnvelope, VerifyTicketDecision, VerifyTicketRequest, SHARE_TICKET_PREFIX,
    SHARE_TICKET_SCHEMA_VERSION,
};
pub use tickets::{mint_share_ticket, verify_share_ticket};
