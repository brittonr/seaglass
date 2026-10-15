//! Persistent status bar at the bottom of the application.
//!
//! Imperative shell: reads pipeline state via radio, renders status segments.

use crate::hooks::use_pipeline_radios;
use dioxus::prelude::*;
use seaglass_viewmodel::display::status_bar_logic::compute_status_bar;

/// Application status bar — always visible at the bottom of the viewport.
///
/// Shows: active node name, row×col count, node/transform totals, error count.
#[component]
pub fn StatusBar() -> Element {
    let (global_radio, _command_history_radio) = use_pipeline_radios();
    let pipeline_state = global_radio.read();

    let data = compute_status_bar(&pipeline_state, pipeline_state.selected_node_id.as_deref());
    let node_label = data
        .active_node_name
        .as_deref()
        .unwrap_or("No node selected");
    let data_label = match (data.row_count, data.column_count) {
        (Some(rows), Some(cols)) => format!("{rows} rows × {cols} cols"),
        _ => "No data".to_string(),
    };
    let (ns, ts) = (
        if data.node_count == 1 { "" } else { "s" },
        if data.transform_count == 1 { "" } else { "s" },
    );
    let pipeline_label = format!(
        "{} node{ns} · {} transform{ts}",
        data.node_count, data.transform_count
    );

    rsx! {
        div {
            class: "status-bar",
            "data-testid": "status-bar",

            span { class: "status-bar-item", "Node: {node_label}" }
            span { class: "status-bar-separator", "|" }
            span { class: "status-bar-item", "{data_label}" }
            span { class: "status-bar-separator", "|" }
            span { class: "status-bar-item", "{pipeline_label}" }

            if data.validation_error_count > 0 {
                span { class: "status-bar-separator", "|" }
                {
                    let err_count = data.validation_error_count;
                    let suffix = if err_count == 1 { "" } else { "s" };
                    rsx! {
                        span {
                            class: "status-bar-item status-bar-errors",
                            "⚠ {err_count} error{suffix}"
                        }
                    }
                }
            }

            if data.is_running {
                span { class: "status-bar-separator", "|" }
                span {
                    class: "status-bar-item status-bar-running",
                    "▶ Running..."
                }
            }
        }
    }
}
