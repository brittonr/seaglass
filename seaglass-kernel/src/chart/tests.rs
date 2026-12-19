//! Unit tests for 6-type chart aggregation, Vega-Lite export, and brush promotion.

use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

use super::{
    aggregate_bar, aggregate_boxplot, aggregate_heatmap, aggregate_histogram, aggregate_line,
    aggregate_scatter, downsample_lttb, matches_brush_category, matches_brush_numeric,
    promote_brush_to_filter, ChartBrushSelection, ChartDataSeries, ChartKind, ChartPoint,
    ChartSpec,
};

fn base_spec(kind: ChartKind) -> ChartSpec {
    ChartSpec {
        id: "chart_main".to_string(),
        title: "Metric Overview".to_string(),
        kind,
        x_column: "amount".to_string(),
        y_column: Some("score".to_string()),
        group_column: None,
        max_bins: 4,
        max_points: 10,
    }
}

#[test]
fn histogram_bins_deterministically_and_ignores_non_finite() {
    let spec = base_spec(ChartKind::Histogram);
    let values = [0.0, 2.5, 5.0, 7.5, 10.0, f64::NAN, f64::INFINITY];
    let result = aggregate_histogram(&spec, &values).expect("histogram should succeed");
    assert_eq!(result.total_rows, 7);
    assert_eq!(result.valid_rows, 5);
    assert!(!result.downsampled);
    match result.series {
        ChartDataSeries::Histogram { bins } => {
            assert_eq!(bins.len(), 4);
            let total: u64 = bins.iter().map(|b| b.count).sum();
            assert_eq!(total, 5);
            assert!((bins[0].bin_start - 0.0).abs() < 1e-9);
            assert!((bins[3].bin_end - 10.0).abs() < 1e-9);
        }
        other => panic!("expected histogram series, got {other:?}"),
    }
}

#[test]
fn bar_rolls_up_sorted_categories_and_caps_at_max_bins() {
    let mut spec = base_spec(ChartKind::Bar);
    spec.max_bins = 2;
    let rows = [("b", 3.0), ("a", 2.0), ("b", 4.0), ("c", 9.0)];
    let result = aggregate_bar(&spec, &rows).expect("bar should succeed");
    assert_eq!(result.valid_rows, 4);
    assert!(result.downsampled);
    match result.series {
        ChartDataSeries::Bar { entries } => {
            assert_eq!(entries.len(), 2);
            assert_eq!(entries[0].category, "a");
            assert!((entries[0].value - 2.0).abs() < 1e-9);
            assert_eq!(entries[1].category, "b");
            assert!((entries[1].value - 7.0).abs() < 1e-9);
            assert_eq!(entries[1].count, 2);
        }
        other => panic!("expected bar series, got {other:?}"),
    }
}

#[test]
fn line_and_scatter_downsample_deterministically_with_lttb() {
    let mut points = Vec::new();
    for i in 0..100_u32 {
        let x = f64::from(i);
        let y = if i == 50 { 100.0 } else { libm::sin(x * 0.2) };
        points.push(ChartPoint { x, y, label: None });
    }
    let down = downsample_lttb(&points, 10);
    assert_eq!(down.len(), 10);
    assert!((down[0].x - 0.0).abs() < 1e-9);
    assert!((down[9].x - 99.0).abs() < 1e-9);
    assert!(down.iter().any(|p| (p.y - 100.0).abs() < 1e-9));

    let line_res = aggregate_line(&base_spec(ChartKind::Line), &points).expect("line ok");
    assert!(line_res.downsampled);
    let scatter_res =
        aggregate_scatter(&base_spec(ChartKind::Scatter), &points).expect("scatter ok");
    assert!(scatter_res.downsampled);
}

#[test]
fn boxplot_computes_exact_five_number_quantiles() {
    let spec = base_spec(ChartKind::BoxPlot);
    let rows = [
        ("east", 10.0),
        ("east", 20.0),
        ("east", 30.0),
        ("east", 40.0),
        ("east", 50.0),
    ];
    let result = aggregate_boxplot(&spec, &rows).expect("boxplot ok");
    match result.series {
        ChartDataSeries::BoxPlot { groups } => {
            assert_eq!(groups.len(), 1);
            let q = &groups[0];
            assert_eq!(q.group, "east");
            assert_eq!(q.count, 5);
            assert!((q.min - 10.0).abs() < 1e-9);
            assert!((q.q1 - 20.0).abs() < 1e-9);
            assert!((q.median - 30.0).abs() < 1e-9);
            assert!((q.q3 - 40.0).abs() < 1e-9);
            assert!((q.max - 50.0).abs() < 1e-9);
        }
        other => panic!("expected boxplot series, got {other:?}"),
    }
}

#[test]
fn heatmap_bins_2d_coordinates_deterministically() {
    let mut spec = base_spec(ChartKind::Heatmap);
    spec.max_bins = 2;
    let pts = [(0.0, 0.0), (0.2, 0.2), (10.0, 10.0), (f64::NAN, 1.0)];
    let result = aggregate_heatmap(&spec, &pts).expect("heatmap ok");
    assert_eq!(result.total_rows, 4);
    assert_eq!(result.valid_rows, 3);
    match result.series {
        ChartDataSeries::Heatmap {
            cells,
            x_bins,
            y_bins,
        } => {
            assert_eq!(x_bins, 2);
            assert_eq!(y_bins, 2);
            assert_eq!(cells.len(), 2);
            assert_eq!(cells[0].count, 2);
            assert_eq!(cells[1].count, 1);
        }
        other => panic!("expected heatmap series, got {other:?}"),
    }
}

#[test]
fn vega_lite_export_produces_valid_json_for_all_six_kinds() {
    let kinds = [
        ChartKind::Histogram,
        ChartKind::Bar,
        ChartKind::Line,
        ChartKind::Scatter,
        ChartKind::BoxPlot,
        ChartKind::Heatmap,
    ];
    for kind in kinds {
        let spec = base_spec(kind);
        let raw_json = spec.to_vega_lite_json();
        let parsed: serde_json::Value =
            serde_json::from_str(&raw_json).expect("vega-lite json must parse");
        let from_struct =
            serde_json::to_value(spec.to_vega_lite_spec()).expect("struct json must serialize");
        assert_eq!(parsed, from_struct);
        assert_eq!(parsed["mark"]["type"], kind.vega_lite_mark());
    }
}

#[test]
fn brush_promotion_builds_sql_and_nickel_and_rejects_invalid_inputs() {
    let brush = ChartBrushSelection {
        column: "region".to_string(),
        min_value: Some(10.0),
        max_value: Some(25.0),
        categories: vec!["North".to_string(), "O'Hare".to_string()],
    };
    assert!(matches_brush_numeric(&brush, 15.0));
    assert!(!matches_brush_numeric(&brush, 30.0));
    assert!(matches_brush_category(&brush, "North"));
    assert!(!matches_brush_category(&brush, "South"));

    let promoted = promote_brush_to_filter(&brush).expect("brush promotion should succeed");
    assert_eq!(
        promoted.predicate_sql,
        "region >= 10 AND region <= 25 AND region IN ('North', 'O''Hare')"
    );
    assert!(promoted.nickel_snippet.contains("type = \"Filter\""));

    let empty = ChartBrushSelection {
        column: "region".to_string(),
        min_value: None,
        max_value: None,
        categories: Vec::new(),
    };
    assert!(promote_brush_to_filter(&empty).is_err());

    let bad_col = ChartBrushSelection {
        column: "region; DROP TABLE x".to_string(),
        min_value: Some(1.0),
        max_value: None,
        categories: Vec::new(),
    };
    assert!(promote_brush_to_filter(&bad_col).is_err());
}
