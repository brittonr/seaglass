//! Unit tests for loopback URL validation, 1:1 collab route codecs, and 6-type chart mappers.

#[test]
fn collab_endpoint_url_enforces_loopback_fail_closed() {
    let ok_local = super::api::build_endpoint_url(super::api::RouteSpec {
        base_url: "http://127.0.0.1:4190/",
        route: super::api::ROUTE_CHARTS_AGGREGATE,
        should_allow_non_loopback: false,
    });
    assert_eq!(
        ok_local.as_deref(),
        Ok("http://127.0.0.1:4190/charts/aggregate")
    );

    let ok_ipv6 = super::api::build_endpoint_url(super::api::RouteSpec {
        base_url: "http://[::1]:4190",
        route: super::api::ROUTE_P2P_SYNC,
        should_allow_non_loopback: false,
    });
    assert_eq!(ok_ipv6.as_deref(), Ok("http://[::1]:4190/p2p/sync"));

    let rejected_remote = super::api::build_endpoint_url(super::api::RouteSpec {
        base_url: "https://evil.example.com",
        route: super::api::ROUTE_SHARE_TICKETS,
        should_allow_non_loopback: false,
    });
    assert!(rejected_remote.is_err());

    let rejected_userinfo = super::api::build_endpoint_url(super::api::RouteSpec {
        base_url: "http://localhost@evil.example.com:4190",
        route: super::api::ROUTE_SHARE_VERIFY,
        should_allow_non_loopback: false,
    });
    assert!(rejected_userinfo.is_err());
}

#[test]
fn presence_query_url_encodes_doc_id_safely() {
    let url = super::api::build_presence_query_url(super::api::PresenceQuerySpec {
        base_url: "http://localhost:4190",
        doc_id: "doc/alpha & beta",
        should_allow_non_loopback: false,
    });
    assert_eq!(
        url.as_deref(),
        Ok("http://localhost:4190/p2p/presence?doc_id=doc%2Falpha%20%26%20beta")
    );
}

#[test]
fn share_ticket_and_p2p_sync_codecs_align_with_daemon_wire_shapes() {
    let mint_json = r#"{
        "ticket": "sgt1.ZmFrZQ==",
        "claims": {
            "schema_version": "seaglass.p2p-share-ticket.v1",
            "ticket_id": "tkt-01",
            "doc_id": "doc-main",
            "scope": "interactive_filter",
            "issued_epoch_secs": 1700000000,
            "expires_epoch_secs": 1700003600,
            "allowed_capabilities": ["read_dashboard", "interactive_filter"]
        },
        "revoked": false
    }"#;
    let minted = super::api::decode_mint_ticket_response(mint_json);
    assert!(minted.is_ok());
    if let Ok(resp) = minted {
        assert_eq!(resp.claims.ticket_id, "tkt-01");
        assert_eq!(
            resp.claims.scope,
            super::wire::DaemonShareTicketScopeDto::InteractiveFilter
        );
        assert!(!resp.is_revoked);
    }

    let verify_json = r#"{
        "allowed": false,
        "reason": "host_connector action is always denied for remote share tickets"
    }"#;
    let verified = super::api::decode_verify_ticket_response(verify_json);
    assert!(verified.is_ok());
    if let Ok(resp) = verified {
        assert!(!resp.is_allowed);
        assert!(resp.reason.is_some());
    }

    let sync_json = r#"{
        "schema_version": "seaglass.crdt-sync-batch.v1",
        "doc_id": "doc-main",
        "converged_heads_hex": ["aaaa", "bbbb"],
        "delta_base64": "AQID",
        "change_count": 3
    }"#;
    let synced = super::api::decode_p2p_sync_response(sync_json);
    assert!(synced.is_ok());
    if let Ok(resp) = synced {
        assert_eq!(resp.converged_heads_hex.len(), 2);
        assert_eq!(resp.change_count, 3);
    }

    let revoke_json = r#"{"ticket_id": "tkt-01", "revoked": true}"#;
    let revoked = super::api::decode_revoke_ticket_response(revoke_json);
    assert!(revoked.is_ok());
    if let Ok(resp) = revoked {
        assert!(resp.is_revoked);
    }
}

fn sample_basic_series_fixtures() -> Vec<(
    seaglass_kernel::chart::ChartKind,
    seaglass_kernel::chart::ChartDataSeries,
)> {
    vec![
        (
            seaglass_kernel::chart::ChartKind::Histogram,
            seaglass_kernel::chart::ChartDataSeries::Histogram {
                bins: vec![seaglass_kernel::chart::HistogramBin {
                    bin_start: 0.0,
                    bin_end: 10.0,
                    count: 5,
                }],
            },
        ),
        (
            seaglass_kernel::chart::ChartKind::Bar,
            seaglass_kernel::chart::ChartDataSeries::Bar {
                entries: vec![seaglass_kernel::chart::BarEntry {
                    category: "East".to_string(),
                    value: 42.0,
                    count: 3,
                }],
            },
        ),
        (
            seaglass_kernel::chart::ChartKind::Line,
            seaglass_kernel::chart::ChartDataSeries::Line {
                points: vec![seaglass_kernel::chart::ChartPoint {
                    x: 1.0,
                    y: 2.0,
                    label: None,
                }],
            },
        ),
    ]
}

fn sample_matrix_series_fixtures() -> Vec<(
    seaglass_kernel::chart::ChartKind,
    seaglass_kernel::chart::ChartDataSeries,
)> {
    vec![
        (
            seaglass_kernel::chart::ChartKind::Scatter,
            seaglass_kernel::chart::ChartDataSeries::Scatter {
                points: vec![seaglass_kernel::chart::ChartPoint {
                    x: 3.0,
                    y: 7.0,
                    label: Some("pt".to_string()),
                }],
            },
        ),
        (
            seaglass_kernel::chart::ChartKind::BoxPlot,
            seaglass_kernel::chart::ChartDataSeries::BoxPlot {
                groups: vec![seaglass_kernel::chart::BoxPlotQuantiles {
                    group: "G1".to_string(),
                    count: 9,
                    min: 1.0,
                    q1: 3.0,
                    median: 5.0,
                    q3: 7.0,
                    max: 9.0,
                }],
            },
        ),
        (
            seaglass_kernel::chart::ChartKind::Heatmap,
            seaglass_kernel::chart::ChartDataSeries::Heatmap {
                cells: vec![seaglass_kernel::chart::HeatmapCell {
                    x_bin: 0,
                    y_bin: 0,
                    x_start: 0.0,
                    x_end: 5.0,
                    y_start: 0.0,
                    y_end: 5.0,
                    count: 4,
                }],
                x_bins: 1,
                y_bins: 1,
            },
        ),
    ]
}

#[test]
fn chart_aggregate_mapper_handles_all_six_series_and_renders_svg() {
    let mut fixtures = sample_basic_series_fixtures();
    fixtures.extend(sample_matrix_series_fixtures());
    for (kind, series) in fixtures {
        let agg = seaglass_kernel::chart::ChartAggregationResult {
            spec: seaglass_kernel::chart::ChartSpec {
                id: "c1".to_string(),
                title: "Mapped Chart".to_string(),
                kind,
                x_column: "x".to_string(),
                y_column: Some("y".to_string()),
                group_column: None,
                max_bins: 12,
                max_points: 100,
            },
            total_rows: 10,
            valid_rows: 10,
            downsampled: false,
            series,
        };
        let resp = super::wire::DaemonChartAggregateResponseDto {
            result: agg,
            vega_lite: serde_json::json!({"mark": kind.vega_lite_mark()}),
            brush_promotion: Some(seaglass_kernel::chart::BrushFilterPromotion {
                column: "x".to_string(),
                predicate_sql: "\"x\" >= 1".to_string(),
                nickel_snippet: "{ type = 'Filter }".to_string(),
            }),
        };
        let mut state = seaglass_ui::components::charts::ChartStudioState::default();
        super::mapping::map_aggregate_response_to_ui_state(&mut state, &resp);
        let svg = state.render_svg();
        assert!(svg.starts_with("<svg "));
        assert!(svg.ends_with("</svg>"));
        assert!(state.promoted_filter.is_some());
    }
}

#[test]
fn presence_mapper_redacts_sensitive_labels() {
    let resp = super::wire::DaemonPresenceResponseDto {
        doc_id: "doc-1".to_string(),
        active_peers: vec![
            super::wire::DaemonPresenceCursorDto {
                peer_id: "peer-1".to_string(),
                display_label: "secret-user@corp.example".to_string(),
                node_id: Some("n1".to_string()),
                column: Some("col_a".to_string()),
                is_agent: false,
                updated_epoch_ms: 500,
            },
            super::wire::DaemonPresenceCursorDto {
                peer_id: "agent-1".to_string(),
                display_label: "Synthesis Agent".to_string(),
                node_id: Some("n2".to_string()),
                column: None,
                is_agent: true,
                updated_epoch_ms: 900,
            },
        ],
    };
    let badges = super::mapping::map_presence_response_to_badges(&resp);
    assert_eq!(badges.len(), 2);
    assert_eq!(badges[0].peer_id, "agent-1");
    assert!(badges[0].is_agent);
    assert_eq!(badges[1].display_label, "[redacted]");
}
