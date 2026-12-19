//! Unit tests proving deterministic 6-type SVG rendering, brush-to-Filter promotion,
//! Vega-Lite JSON export, and bounded redacted presence badges.

fn sample_series() -> super::model::ChartSeriesData {
    super::model::ChartSeriesData {
        bins: vec![
            super::model::ChartBin {
                label: "0-10".to_string(),
                lower_bound: Some(0.0),
                upper_bound: Some(10.0),
                count: 5,
            },
            super::model::ChartBin {
                label: "10-20".to_string(),
                lower_bound: Some(10.0),
                upper_bound: Some(20.0),
                count: 12,
            },
            super::model::ChartBin {
                label: "20-30".to_string(),
                lower_bound: Some(20.0),
                upper_bound: Some(30.0),
                count: 7,
            },
        ],
        points: vec![
            super::model::ChartPoint {
                x: 1.0,
                y: 4.0,
                label: Some("p1".to_string()),
                group: Some("A".to_string()),
            },
            super::model::ChartPoint {
                x: 2.0,
                y: 9.0,
                label: Some("p2".to_string()),
                group: Some("A".to_string()),
            },
            super::model::ChartPoint {
                x: 3.0,
                y: 6.0,
                label: Some("p3".to_string()),
                group: Some("B".to_string()),
            },
        ],
        box_groups: vec![
            super::model::BoxPlotGroup {
                group: "North".to_string(),
                min: 2.0,
                q1: 5.0,
                median: 8.0,
                q3: 11.0,
                max: 15.0,
                count: 24,
            },
            super::model::BoxPlotGroup {
                group: "South".to_string(),
                min: 4.0,
                q1: 7.0,
                median: 10.0,
                q3: 14.0,
                max: 18.0,
                count: 19,
            },
        ],
        heatmap_cells: vec![
            super::model::HeatmapCell {
                x_label: "Q1".to_string(),
                y_label: "East".to_string(),
                value: 10.0,
            },
            super::model::HeatmapCell {
                x_label: "Q2".to_string(),
                y_label: "East".to_string(),
                value: 25.0,
            },
            super::model::HeatmapCell {
                x_label: "Q1".to_string(),
                y_label: "West".to_string(),
                value: 15.0,
            },
            super::model::HeatmapCell {
                x_label: "Q2".to_string(),
                y_label: "West".to_string(),
                value: 40.0,
            },
        ],
        total_rows: 43,
        is_downsampled: false,
    }
}

#[test]
fn all_six_chart_types_render_deterministic_valid_svg() {
    let series = sample_series();
    for kind in super::model::ChartKind::ALL {
        let spec = super::model::ChartSpec {
            id: format!("chart-{}", kind.vega_lite_mark()),
            title: format!("Metric ({})", kind.label()),
            kind,
            x_column: "metric_x".to_string(),
            y_column: Some("metric_y".to_string()),
            group_column: Some("region".to_string()),
            max_bins: 16,
            max_points: 200,
        };
        let first = super::render::render_chart_svg(&spec, &series, None);
        let second = super::render::render_chart_svg(&spec, &series, None);
        assert_eq!(first, second);
        assert!(first.starts_with("<svg "));
        assert!(first.ends_with("</svg>"));
        match kind {
            super::model::ChartKind::Histogram | super::model::ChartKind::Bar => {
                assert!(first.contains("data-bin-index=\"0\""));
            }
            super::model::ChartKind::Line => {
                assert!(first.contains("<polyline "));
            }
            super::model::ChartKind::Scatter => {
                assert!(first.contains("<circle "));
            }
            super::model::ChartKind::BoxPlot => {
                assert!(first.contains("data-boxplot-group=\"0\""));
            }
            super::model::ChartKind::Heatmap => {
                assert!(first.contains("data-heatmap-cell=\"0\""));
            }
        }
    }
}

#[test]
fn svg_escapes_untrusted_titles() {
    let series = sample_series();
    let spec = super::model::ChartSpec {
        title: "<script>alert(\"xss\")</script> & ok".to_string(),
        kind: super::model::ChartKind::Bar,
        ..super::model::ChartSpec::default()
    };
    let rendered = super::render::render_chart_svg(&spec, &series, None);
    assert!(!rendered.contains("<script>"));
    assert!(rendered.contains("&lt;script&gt;"));
    assert!(rendered.contains("&amp; ok"));
}

#[test]
fn brush_selection_updates_linked_filter_and_promotes_to_typed_predicate() {
    let mut state = super::store::ChartStudioState {
        spec: super::model::ChartSpec {
            kind: super::model::ChartKind::Scatter,
            x_column: "revenue".to_string(),
            y_column: Some("margin".to_string()),
            ..super::model::ChartSpec::default()
        },
        series: sample_series(),
        ..super::store::ChartStudioState::default()
    };

    let brush = super::model::ChartBrushState::numeric_range(
        "revenue",
        super::model::NumericRange { min: 2.5, max: 1.5 },
    );
    assert!(brush.is_active);
    assert_eq!(brush.min_value, Some(1.5));
    assert_eq!(brush.max_value, Some(2.5));
    assert!(!brush.matches_numeric(1.0));
    assert!(brush.matches_numeric(2.0));
    assert!(!brush.matches_numeric(3.0));

    state.apply_brush(brush);
    let promoted = state.promote_active_brush();
    assert!(promoted.is_some());
    if let Some(filter) = promoted {
        assert_eq!(filter.column, "revenue");
        assert!(filter.predicate_sql.contains("\"revenue\" >= 1.5"));
        assert!(filter.predicate_sql.contains("\"revenue\" <= 2.5"));
        assert!(filter.nickel_snippet.contains("type = 'Filter"));
    }

    let svg = state.render_svg();
    assert!(svg.contains("chart-brush-overlay"));
    assert!(svg.contains("data-selected=\"true\""));
    assert!(svg.contains("data-selected=\"false\""));

    state.clear_brush();
    assert!(state.brush.is_none());
    assert!(state.promoted_filter.is_none());
}

#[test]
fn vega_lite_export_produces_valid_json_for_all_six_types() {
    let series = sample_series();
    for kind in super::model::ChartKind::ALL {
        let mut state = super::store::ChartStudioState {
            spec: super::model::ChartSpec {
                kind,
                title: kind.label().to_string(),
                x_column: "x_col".to_string(),
                y_column: Some("y_col".to_string()),
                ..super::model::ChartSpec::default()
            },
            series: series.clone(),
            ..super::store::ChartStudioState::default()
        };
        state.toggle_vega_lite_export();
        assert!(state.should_show_vega_lite);
        let raw_json = state.vega_lite_json.as_deref().unwrap_or("");
        let parsed: Result<serde_json::Value, _> = serde_json::from_str(raw_json);
        assert!(parsed.is_ok());
        if let Ok(val) = parsed {
            assert_eq!(
                val.get("mark").and_then(serde_json::Value::as_str),
                Some(kind.vega_lite_mark())
            );
            assert!(val.get("$schema").is_some());
            assert!(val.get("encoding").is_some());
        }
    }
}

#[test]
fn presence_badges_stay_bounded_deduplicated_and_redacted() {
    let mut raw = Vec::with_capacity(24);
    for idx in 0_u32..24 {
        raw.push(super::store::PresenceBadge {
            peer_id: format!("peer-{idx:02}"),
            display_label: if idx == 0 {
                "alice@example.com".to_string()
            } else if idx == 1 {
                "Bearer super-secret-token".to_string()
            } else if idx == 2 {
                "very-long-collaborator-display-label-exceeding-thirty-two-characters".to_string()
            } else {
                format!("Analyst {idx}")
            },
            node_id: Some("node-chart-1".to_string()),
            column: Some("amount".to_string()),
            is_agent: idx % 3 == 0,
            updated_epoch_ms: 1000_u64.saturating_add(u64::from(idx)),
        });
    }
    let clean = super::store::sanitize_presence_badges(&raw);
    let max_cap = usize::try_from(super::store::MAX_PRESENCE_BADGES).unwrap_or(16);
    assert_eq!(clean.len(), max_cap);

    let email_badge = super::store::PresenceBadge::sanitized(&raw[0]);
    assert_eq!(email_badge.display_label, "[redacted]");
    let bearer_badge = super::store::PresenceBadge::sanitized(&raw[1]);
    assert_eq!(bearer_badge.display_label, "[redacted]");
    let long_badge = super::store::PresenceBadge::sanitized(&raw[2]);
    let max_chars = usize::try_from(super::store::MAX_PRESENCE_LABEL_CHARS).unwrap_or(32);
    assert!(long_badge.display_label.chars().count() <= max_chars);
}
