//! Reactive Dioxus studio panel bridging pure `seaglass-ui` 6-type charts to daemon collab routes.

mod dispatch;

use dioxus::prelude::*;

const DEFAULT_DOC_ID: &str = "workspace-main";
const DEFAULT_PEER_ID: &str = "studio-local-peer";
const DEFAULT_DISPLAY_LABEL: &str = "Studio Analyst";
const DEFAULT_SHARE_TTL_SECS: u64 = 3600;

/// Props for the reactive 6-type chart, brush cross-filter, and P2P collaboration panel.
#[derive(Props, Clone, PartialEq)]
pub struct ReactiveChartStudioPanelProps {
    #[props(default = crate::services::processports::DEFAULT_DAEMON_BASE_URL.to_string())]
    pub daemon_base_url: String,
    #[props(default = DEFAULT_DOC_ID.to_string())]
    pub doc_id: String,
    #[props(default = DEFAULT_PEER_ID.to_string())]
    pub peer_id: String,
    #[props(default = DEFAULT_DISPLAY_LABEL.to_string())]
    pub display_label: String,
    #[props(default)]
    pub is_agent: bool,
    #[props(default)]
    pub input_csv: Option<String>,
    #[props(default)]
    pub initial_spec: Option<seaglass_ui::components::charts::ChartSpec>,
    #[props(default)]
    pub on_filter_promoted:
        Option<EventHandler<seaglass_ui::components::charts::PromotedFilterPredicate>>,
    #[props(default)]
    pub testid: Option<&'static str>,
}

/// Pure Dioxus reactive studio component wiring `Signal<ChartStudioState>` to
/// `seaglass_ui::components::charts::ReactiveChartPanel` and loopback-validated daemon routes.
#[component]
pub fn ReactiveChartStudioPanel(props: ReactiveChartStudioPanelProps) -> Element {
    let initial_spec = props.initial_spec.clone().unwrap_or_default();
    let mut state = use_signal(move || seaglass_ui::components::charts::ChartStudioState {
        spec: initial_spec,
        series: seaglass_ui::components::charts::ChartSeriesData {
            bins: Vec::new(),
            points: Vec::new(),
            box_groups: Vec::new(),
            heatmap_cells: Vec::new(),
            total_rows: 0,
            is_downsampled: false,
        },
        brush: None,
        promoted_filter: None,
        vega_lite_json: None,
        should_show_vega_lite: false,
        presence: Vec::new(),
        share_tickets: Vec::new(),
        active_ticket_scope: None,
        sync_heads_count: 0,
        is_loading: false,
        status_message: None,
    });

    let on_select_kind = {
        let base_url = props.daemon_base_url.clone();
        let input_csv = props.input_csv.clone();
        move |kind: seaglass_ui::components::charts::ChartKind| {
            state.write().set_kind(kind);
            if input_csv.is_some() {
                dispatch::spawn_aggregate_chart(state, base_url.clone(), input_csv.clone());
            }
        }
    };
    let on_refresh_chart = {
        let base_url = props.daemon_base_url.clone();
        let input_csv = props.input_csv.clone();
        move |()| {
            dispatch::spawn_aggregate_chart(state, base_url.clone(), input_csv.clone());
        }
    };
    let on_toggle_vega_lite = move |()| {
        state.write().toggle_vega_lite_export();
    };
    let on_clear_brush = move |()| {
        state.write().clear_brush();
    };
    let on_promote_brush = {
        let upstream_handler = props.on_filter_promoted;
        move |predicate: seaglass_ui::components::charts::PromotedFilterPredicate| {
            state.write().promoted_filter = Some(predicate.clone());
            state.write().status_message = Some(format!(
                "Promoted brush on '{}' to Filter predicate.",
                predicate.column
            ));
            if let Some(handler) = upstream_handler {
                handler.call(predicate);
            }
        }
    };

    rsx! {
        div {
            class: "web-reactive-chart-studio-container",
            CollabActionsBar {
                panel_props: props.clone(),
                state,
            }
            seaglass_ui::components::charts::ReactiveChartPanel {
                state: state(),
                on_select_kind,
                on_toggle_vega_lite,
                on_promote_brush,
                on_clear_brush,
                on_refresh_chart,
                testid: props.testid.or(Some("web-reactive-chart-studio-panel")),
            }
        }
    }
}

#[component]
fn CollabActionsBar(
    panel_props: ReactiveChartStudioPanelProps,
    state: Signal<seaglass_ui::components::charts::ChartStudioState>,
) -> Element {
    let is_loading = state().is_loading;
    let latest_ticket_id = state()
        .share_tickets
        .iter()
        .find(|ticket| !ticket.is_revoked)
        .map(|ticket| ticket.ticket_id.clone());

    let sync_url = panel_props.daemon_base_url.clone();
    let sync_doc = panel_props.doc_id.clone();
    let sync_peer = panel_props.peer_id.clone();

    let presence_url = panel_props.daemon_base_url.clone();
    let presence_doc = panel_props.doc_id.clone();
    let presence_peer = panel_props.peer_id.clone();
    let presence_label = panel_props.display_label.clone();
    let is_agent_presence = panel_props.is_agent;

    let mint_url = panel_props.daemon_base_url.clone();
    let mint_doc = panel_props.doc_id.clone();
    let revoke_url = panel_props.daemon_base_url.clone();

    rsx! {
        div {
            class: "web-reactive-chart-collab-actions",
            seaglass_ui::components::buttons::Button {
                variant: seaglass_ui::components::buttons::ButtonVariant::Secondary,
                scale: seaglass_ui::components::buttons::ButtonSize::Small,
                is_disabled: is_loading,
                onclick: move |_| {
                    dispatch::spawn_sync_p2p(
                        state,
                        dispatch::SyncP2pInput {
                            daemon_base_url: sync_url.clone(),
                            doc_id: sync_doc.clone(),
                            peer_id: sync_peer.clone(),
                        },
                    );
                },
                "Sync CRDT"
            }
            seaglass_ui::components::buttons::Button {
                variant: seaglass_ui::components::buttons::ButtonVariant::Secondary,
                scale: seaglass_ui::components::buttons::ButtonSize::Small,
                is_disabled: is_loading,
                onclick: move |_| {
                    dispatch::spawn_publish_presence(
                        state,
                        dispatch::PublishPresenceInput {
                            daemon_base_url: presence_url.clone(),
                            doc_id: presence_doc.clone(),
                            peer_id: presence_peer.clone(),
                            display_label: presence_label.clone(),
                            is_agent: is_agent_presence,
                        },
                    );
                },
                "Publish Presence"
            }
            seaglass_ui::components::buttons::Button {
                variant: seaglass_ui::components::buttons::ButtonVariant::Primary,
                scale: seaglass_ui::components::buttons::ButtonSize::Small,
                is_disabled: is_loading,
                onclick: move |_| {
                    dispatch::spawn_mint_share_ticket(
                        state,
                        dispatch::MintShareTicketInput {
                            daemon_base_url: mint_url.clone(),
                            doc_id: mint_doc.clone(),
                            scope: crate::services::collab::DaemonShareTicketScopeDto::ReadOnlyDashboard,
                            ttl_secs: DEFAULT_SHARE_TTL_SECS,
                        },
                    );
                },
                "Mint Share Ticket"
            }
            if let Some(ticket_id) = latest_ticket_id {
                seaglass_ui::components::buttons::Button {
                    variant: seaglass_ui::components::buttons::ButtonVariant::Secondary,
                    scale: seaglass_ui::components::buttons::ButtonSize::Small,
                    is_disabled: is_loading,
                    onclick: move |_| {
                        dispatch::spawn_revoke_share_ticket(
                            state,
                            dispatch::RevokeShareTicketInput {
                                daemon_base_url: revoke_url.clone(),
                                ticket_id: ticket_id.clone(),
                            },
                        );
                    },
                    "Revoke Ticket"
                }
            }
        }
    }
}
