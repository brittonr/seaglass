//! Integration tests for `POST /charts/aggregate` (all 6 chart types, Vega-Lite JSON,
//! LTTB downsampling, and brush-to-Filter promotion).

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt as _;
use seaglass_daemon::collab::{ChartAggregateResponse, ChartDataSeries, ChartKind};
use seaglass_daemon::routes::collab::build_router;
use seaglass_daemon::state::AppState;
use tower::ServiceExt as _;

fn test_router() -> axum::Router {
    let state = Arc::new(AppState::new_at(
        "test-daemon-charts-01".to_string(),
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

#[tokio::test]
async fn chart_aggregate_route_supports_all_six_types_vegalite_and_brush_promotion() {
    let router = test_router();
    let csv =
        "region,x,y\nNorth,1,10\nNorth,2,20\nNorth,3,30\nSouth,4,40\nSouth,5,50\nSouth,6,60\n";

    let specs = [
        (ChartKind::Histogram, "x", None, None),
        (ChartKind::Bar, "region", Some("y"), None),
        (ChartKind::Line, "x", Some("y"), None),
        (ChartKind::Scatter, "x", Some("y"), None),
        (ChartKind::BoxPlot, "region", Some("y"), Some("region")),
        (ChartKind::Heatmap, "x", Some("y"), None),
    ];

    for (kind, x_col, y_col, group_col) in specs {
        let body = serde_json::json!({
            "spec": {
                "id": format!("c_{}", kind.as_str()),
                "title": format!("Test {}", kind.as_str()),
                "kind": kind.as_str(),
                "x_column": x_col,
                "y_column": y_col,
                "group_column": group_col,
                "max_bins": 3,
                "max_points": 4
            },
            "input_csv": csv,
            "brush": {
                "column": "x",
                "min_value": 1.0,
                "max_value": 5.0,
                "categories": []
            }
        });
        let (status, json) = post_json(&router, "/charts/aggregate", body).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "chart kind {} failed",
            kind.as_str()
        );
        let parsed: ChartAggregateResponse =
            serde_json::from_value(json).expect("deserialize chart response");
        assert_eq!(parsed.result.total_rows, 5);
        assert_eq!(parsed.vega_lite["mark"]["type"], kind.vega_lite_mark());
        let promo = parsed
            .brush_promotion
            .expect("brush promotion must be present");
        assert_eq!(promo.predicate_sql, "x >= 1 AND x <= 5");
        assert!(promo.nickel_snippet.contains("type = \"Filter\""));

        match (kind, parsed.result.series) {
            (ChartKind::Histogram, ChartDataSeries::Histogram { bins }) => {
                assert_eq!(bins.len(), 3);
            }
            (ChartKind::Bar, ChartDataSeries::Bar { entries }) => {
                assert_eq!(entries.len(), 2);
            }
            (ChartKind::Line, ChartDataSeries::Line { points }) => {
                assert_eq!(points.len(), 4);
                assert!(parsed.result.downsampled);
            }
            (ChartKind::Scatter, ChartDataSeries::Scatter { points }) => {
                assert_eq!(points.len(), 4);
            }
            (ChartKind::BoxPlot, ChartDataSeries::BoxPlot { groups }) => {
                assert_eq!(groups.len(), 2);
            }
            (ChartKind::Heatmap, ChartDataSeries::Heatmap { cells, .. }) => {
                assert_ne!(cells.len(), 0);
            }
            other => panic!("unexpected series for {kind:?}: {other:?}"),
        }
    }
}
