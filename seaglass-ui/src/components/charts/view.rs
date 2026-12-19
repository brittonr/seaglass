//! Pure Dioxus reactive 6-type chart panel with brush cross-filtering, Vega-Lite export, and presence pills.

use dioxus::prelude::*;

/// Props for the pure reactive chart studio panel in `seaglass-ui`.
#[derive(Props, Clone, PartialEq)]
pub struct ReactiveChartPanelProps {
    pub state: super::store::ChartStudioState,
    #[props(default)]
    pub on_select_kind: Option<EventHandler<super::model::ChartKind>>,
    #[props(default)]
    pub on_toggle_vega_lite: Option<EventHandler<()>>,
    #[props(default)]
    pub on_promote_brush: Option<EventHandler<super::model::PromotedFilterPredicate>>,
    #[props(default)]
    pub on_clear_brush: Option<EventHandler<()>>,
    #[props(default)]
    pub on_refresh_chart: Option<EventHandler<()>>,
    #[props(default)]
    pub testid: Option<&'static str>,
}

/// Reusable pure Dioxus panel rendering all 6 deterministic SVG chart types, Vega-Lite export,
/// brush cross-filtering + `Promote Brush to Filter`, and bounded collaborator/agent presence pills.
#[component]
pub fn ReactiveChartPanel(props: ReactiveChartPanelProps) -> Element {
    let svg_markup = props.state.render_svg();
    let active_brush = props.state.brush.clone();
    let promoted = props.state.promoted_filter.clone();
    let can_promote = active_brush
        .as_ref()
        .is_some_and(|brush| brush.is_active && brush.promote_to_filter().is_some());

    rsx! {
        div {
            class: "reactive-chart-panel",
            "data-testid": props.testid.unwrap_or("reactive-chart-panel"),
            ChartKindSelectorBar {
                active_kind: props.state.spec.kind,
                is_loading: props.state.is_loading,
                can_promote,
                should_show_vega_lite: props.state.should_show_vega_lite,
                on_select_kind: props.on_select_kind,
                on_toggle_vega_lite: props.on_toggle_vega_lite,
                on_clear_brush: props.on_clear_brush,
                on_refresh_chart: props.on_refresh_chart,
                active_brush: active_brush.clone(),
                on_promote_brush: props.on_promote_brush,
            }
            PresencePillsStrip {
                presence: props.state.presence.clone(),
                sync_heads_count: props.state.sync_heads_count,
                active_scope: props.state.active_ticket_scope,
            }
            if let Some(status) = props.state.status_message.clone() {
                crate::components::alerts::Alert {
                    variant: crate::components::alerts::AlertVariant::Info,
                    title: Some("Chart & Collab Status".to_string()),
                    "{status}"
                }
            }
            crate::components::cards::Card {
                variant: crate::components::cards::CardVariant::Default,
                padding: crate::components::cards::CardPadding::Small,
                class: "reactive-chart-svg-card".to_string(),
                div {
                    class: "reactive-chart-viewport",
                    "data-testid": "reactive-chart-svg-viewport",
                    dangerous_inner_html: "{svg_markup}",
                }
            }
            if let Some(filter) = promoted {
                PromotedFilterCard { filter }
            }
            if props.state.should_show_vega_lite {
                if let Some(json_text) = props.state.vega_lite_json.clone() {
                    VegaLiteExportCard { json_text }
                }
            }
            if !props.state.share_tickets.is_empty() {
                ShareTicketsStrip { tickets: props.state.share_tickets.clone() }
            }
        }
    }
}

#[component]
fn ChartKindSelectorBar(
    active_kind: super::model::ChartKind,
    is_loading: bool,
    can_promote: bool,
    should_show_vega_lite: bool,
    on_select_kind: Option<EventHandler<super::model::ChartKind>>,
    on_toggle_vega_lite: Option<EventHandler<()>>,
    on_clear_brush: Option<EventHandler<()>>,
    on_refresh_chart: Option<EventHandler<()>>,
    active_brush: Option<super::model::ChartBrushState>,
    on_promote_brush: Option<EventHandler<super::model::PromotedFilterPredicate>>,
) -> Element {
    let vega_label = if should_show_vega_lite {
        "Hide Vega-Lite JSON"
    } else {
        "Export Vega-Lite JSON"
    };

    rsx! {
        crate::components::cards::Card {
            variant: crate::components::cards::CardVariant::Secondary,
            padding: crate::components::cards::CardPadding::Small,
            class: "reactive-chart-toolbar".to_string(),
            div { class: "reactive-chart-kind-row",
                for kind in super::model::ChartKind::ALL {
                    crate::components::buttons::Button {
                        variant: if kind == active_kind {
                            crate::components::buttons::ButtonVariant::Primary
                        } else {
                            crate::components::buttons::ButtonVariant::Secondary
                        },
                        scale: crate::components::buttons::ButtonSize::Small,
                        is_disabled: is_loading,
                        onclick: move |_| {
                            if let Some(handler) = on_select_kind {
                                handler.call(kind);
                            }
                        },
                        "{kind.label()}"
                    }
                }
            }
            div { class: "reactive-chart-actions-row",
                if let Some(handler) = on_refresh_chart {
                    crate::components::buttons::Button {
                        variant: crate::components::buttons::ButtonVariant::Primary,
                        scale: crate::components::buttons::ButtonSize::Small,
                        is_disabled: is_loading,
                        onclick: move |_| handler.call(()),
                        "Refresh Chart"
                    }
                }
                if let Some(handler) = on_toggle_vega_lite {
                    crate::components::buttons::Button {
                        variant: crate::components::buttons::ButtonVariant::Secondary,
                        scale: crate::components::buttons::ButtonSize::Small,
                        onclick: move |_| handler.call(()),
                        "{vega_label}"
                    }
                }
                if let Some(handler) = on_promote_brush {
                    crate::components::buttons::Button {
                        variant: crate::components::buttons::ButtonVariant::Primary,
                        scale: crate::components::buttons::ButtonSize::Small,
                        is_disabled: !can_promote,
                        onclick: move |_| {
                            if let Some(promoted) = active_brush
                                .as_ref()
                                .and_then(super::model::ChartBrushState::promote_to_filter)
                            {
                                handler.call(promoted);
                            }
                        },
                        "Promote Brush to Filter"
                    }
                }
                if let Some(handler) = on_clear_brush {
                    crate::components::buttons::Button {
                        variant: crate::components::buttons::ButtonVariant::Secondary,
                        scale: crate::components::buttons::ButtonSize::Small,
                        is_disabled: !can_promote,
                        onclick: move |_| handler.call(()),
                        "Clear Brush"
                    }
                }
            }
        }
    }
}

#[component]
fn PresencePillsStrip(
    presence: Vec<super::store::PresenceBadge>,
    sync_heads_count: u32,
    active_scope: Option<super::store::ShareTicketScopeView>,
) -> Element {
    rsx! {
        div {
            class: "reactive-chart-presence-strip",
            "data-testid": "reactive-chart-presence-strip",
            crate::components::badges::Badge {
                variant: crate::components::badges::BadgeVariant::Info,
                scale: crate::components::badges::BadgeSize::Small,
                "CRDT Heads: {sync_heads_count}"
            }
            if let Some(scope) = active_scope {
                crate::components::badges::Badge {
                    variant: crate::components::badges::BadgeVariant::Success,
                    scale: crate::components::badges::BadgeSize::Small,
                    "Scope: {scope.label()}"
                }
            }
            for badge in presence {
                crate::components::badges::Badge {
                    key: "{badge.peer_id}",
                    variant: if badge.is_agent {
                        crate::components::badges::BadgeVariant::Primary
                    } else {
                        crate::components::badges::BadgeVariant::Secondary
                    },
                    scale: crate::components::badges::BadgeSize::Small,
                    if badge.is_agent {
                        "AGENT {badge.display_label}"
                    } else {
                        "PEER {badge.display_label}"
                    }
                }
            }
        }
    }
}

#[component]
fn PromotedFilterCard(filter: super::model::PromotedFilterPredicate) -> Element {
    rsx! {
        crate::components::cards::Card {
            variant: crate::components::cards::CardVariant::Secondary,
            padding: crate::components::cards::CardPadding::Small,
            class: "reactive-chart-promoted-filter".to_string(),
            div { class: "studio-section-title", "Promoted Brush Filter ({filter.column})" }
            pre { class: "reactive-chart-filter-sql", "{filter.predicate_sql}" }
            pre { class: "reactive-chart-filter-nickel", "{filter.nickel_snippet}" }
        }
    }
}

#[component]
fn VegaLiteExportCard(json_text: String) -> Element {
    rsx! {
        crate::components::cards::Card {
            variant: crate::components::cards::CardVariant::Secondary,
            padding: crate::components::cards::CardPadding::Small,
            class: "reactive-chart-vegalite-export".to_string(),
            div { class: "studio-section-title", "Vega-Lite v5 Specification JSON" }
            pre { class: "reactive-chart-vegalite-pre", "{json_text}" }
        }
    }
}

#[component]
fn ShareTicketsStrip(tickets: Vec<super::store::ShareTicketBadge>) -> Element {
    rsx! {
        div { class: "reactive-chart-share-tickets",
            for ticket in tickets {
                crate::components::badges::Badge {
                    key: "{ticket.ticket_id}",
                    variant: if ticket.is_revoked {
                        crate::components::badges::BadgeVariant::Error
                    } else {
                        crate::components::badges::BadgeVariant::Success
                    },
                    scale: crate::components::badges::BadgeSize::Small,
                    if ticket.is_revoked {
                        "REVOKED {ticket.ticket_id}"
                    } else {
                        "{ticket.scope.label()} ({ticket.ticket_id})"
                    }
                }
            }
        }
    }
}
