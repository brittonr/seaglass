//! Pure display logic for the application status bar.
//!
//! Functional core: derives status bar content from pipeline state.

use seaglass_types::pipeline::{NodeExecutionState, Pipeline};

/// Data needed to render the status bar.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusBarData {
    pub node_count: u32,
    pub active_node_name: Option<String>,
    pub row_count: Option<u64>,
    pub column_count: Option<u32>,
    pub transform_count: u32,
    pub validation_error_count: u32,
    pub is_running: bool,
}

/// Derive status bar data from the pipeline state.
pub fn compute_status_bar(pipeline: &Pipeline, selected_node_id: Option<&str>) -> StatusBarData {
    let node_count = pipeline.pipeline.len() as u32;

    let selected_node = selected_node_id.and_then(|id| pipeline.get_node_by_id(id));

    let active_node_name = selected_node.map(|n| n.name.clone());

    let row_count = selected_node
        .and_then(|n| n.output_df.as_ref())
        .map(|df| df.height() as u64);

    let column_count = selected_node
        .and_then(|n| n.output_df.as_ref())
        .map(|df| df.width() as u32);

    let transform_count: u32 = pipeline
        .pipeline
        .iter()
        .map(|n| n.transformations.len() as u32)
        .sum();

    let validation_error_count: u32 = pipeline
        .pipeline
        .iter()
        .filter_map(|n| n.validation_report.as_ref())
        .map(|r| r.errors.len() as u32)
        .sum();

    let is_running = pipeline
        .pipeline
        .iter()
        .any(|n| matches!(n.execution_state, NodeExecutionState::Running));

    StatusBarData {
        node_count,
        active_node_name,
        row_count,
        column_count,
        transform_count,
        validation_error_count,
        is_running,
    }
}

/// Format a duration in milliseconds for short display.
///
/// Returns e.g. `"340ms"`, `"1.2s"`, `"2m 15s"`.
pub fn format_duration_short(millis: u64) -> String {
    if millis < 1000 {
        format!("{millis}ms")
    } else if millis < 60_000 {
        let secs = millis as f64 / 1000.0;
        if secs < 10.0 {
            format!("{secs:.1}s")
        } else {
            format!("{:.0}s", secs)
        }
    } else {
        let minutes = millis / 60_000;
        let secs = (millis % 60_000) / 1000;
        format!("{minutes}m {secs}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_ms() {
        assert_eq!(format_duration_short(340), "340ms");
    }

    #[test]
    fn format_sub_10s() {
        assert_eq!(format_duration_short(1200), "1.2s");
    }

    #[test]
    fn format_over_10s() {
        assert_eq!(format_duration_short(15_000), "15s");
    }

    #[test]
    fn format_minutes() {
        assert_eq!(format_duration_short(135_000), "2m 15s");
    }

    #[test]
    fn format_zero() {
        assert_eq!(format_duration_short(0), "0ms");
    }

    #[test]
    fn empty_pipeline() {
        let pipeline = Pipeline::default();
        let data = compute_status_bar(&pipeline, None);
        assert_eq!(data.node_count, 0);
        assert!(data.active_node_name.is_none());
        assert!(data.row_count.is_none());
        assert_eq!(data.transform_count, 0);
        assert!(!data.is_running);
    }

    #[test]
    fn missing_selected_node_keeps_counts_without_active_node() {
        const EXISTING_NODE_COUNT: u32 = 1;

        let mut pipeline = Pipeline::default();
        pipeline
            .pipeline
            .push(seaglass_types::pipeline::Node::new(("existing").try_into().expect("valid fixture ID"), "Existing"));

        let data = compute_status_bar(&pipeline, Some("missing"));

        assert_eq!(data.node_count, EXISTING_NODE_COUNT);
        assert!(data.active_node_name.is_none());
        assert!(data.row_count.is_none());
        assert!(data.column_count.is_none());
        assert_eq!(data.transform_count, 0);
        assert_eq!(data.validation_error_count, 0);
        assert!(!data.is_running);
    }
}
