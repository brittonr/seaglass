//! Rendering functions for nodes and connections in the flow view
//!
//! Functional core: pure rendering logic that produces RSX elements.

use crate::flow::state::VisualGraphState;
use crate::flow::types::UiPoint;
use dioxus::prelude::*;
use seaglass_display_model::flow_logic::{bezier_midpoint, compute_bezier_path, format_edge_label};
use seaglass_types::pipeline::Node;

/// Render SVG `<defs>` block with arrowhead markers.
pub fn render_edge_markers() -> Element {
    rsx! {
        defs {
            // Arrowhead for committed connections
            marker {
                id: "arrowhead",
                marker_width: "8",
                marker_height: "6",
                ref_x: "8",
                ref_y: "3",
                orient: "auto",
                marker_units: "userSpaceOnUse",

                path {
                    d: "M 0,0 L 8,3 L 0,6 Z",
                    fill: "var(--color-text, #e0e0e0)",
                }
            }

            // Arrowhead for the preview wire (lighter color)
            marker {
                id: "arrowhead-preview",
                marker_width: "8",
                marker_height: "6",
                ref_x: "8",
                ref_y: "3",
                orient: "auto",
                marker_units: "userSpaceOnUse",

                path {
                    d: "M 0,0 L 8,3 L 0,6 Z",
                    fill: "var(--color-border, #333)",
                }
            }
        }
    }
}

/// Render connection paths between nodes as cubic bezier curves.
///
/// When `zoom > 0.6`, a text label showing the source node name is
/// placed at the bezier midpoint.
pub fn render_connection_lines(pipeline: &[Node], zoom: f32) -> Element {
    rsx! {
        {pipeline.iter().filter_map(|node| {
            if node.input_source.is_node() {
                let source_id = node.input_source.get_node_id()?;
                let is_unmatched = node.input_source.is_unmatched();

                // Find source node by ID
                let source_node = pipeline.iter().find(|n| n.id == source_id)?;

                // For unmatched edges, start from the unmatched port position
                let start_pos = if is_unmatched {
                    source_node.unmatched_port_position()
                } else {
                    source_node.output_port_position()
                };
                let end_pos = node.input_port_position();

                // Convert to UiPoint
                let start: UiPoint = crate::flow::types::position_to_ui_point(start_pos);
                let end: UiPoint = crate::flow::types::position_to_ui_point(end_pos);

                let d = compute_bezier_path(start.x, start.y, end.x, end.y);

                // Edge label at midpoint (only at readable zoom levels)
                let is_label_visible = zoom > 0.6;
                let label_text = if is_unmatched {
                    "\u{2717} unmatched".to_string()
                } else if source_node.has_conditional_split() {
                    "\u{2713} matched".to_string()
                } else {
                    format_edge_label(&source_node.name)
                };
                let (mid_x, mid_y) = bezier_midpoint(start.x, start.y, end.x, end.y);
                let label_y = mid_y - 8.0;

                let edge_test_id = format!("flow-edge-{}-{}", source_id, node.id);

                // Unmatched edges are dashed + orange
                let (stroke_color, dash_array, edge_class) = if is_unmatched {
                    ("var(--color-warning, #e8a838)", "6,3", "edge-path edge-unmatched")
                } else {
                    ("var(--color-text)", "", "edge-path")
                };

                Some(rsx!(
                    path {
                        key: "edge-{node.id}-{source_id}",
                        class: "{edge_class}",
                        "data-testid": "{edge_test_id}",
                        d: "{d}",
                        stroke: "{stroke_color}",
                        stroke_width: "2",
                        stroke_dasharray: "{dash_array}",
                        fill: "none",
                        marker_end: "url(#arrowhead)",
                    }

                    if is_label_visible {
                        text {
                            key: "edge-label-{node.id}-{source_id}",
                            class: "edge-label",
                            x: "{mid_x}",
                            y: "{label_y}",
                            text_anchor: "middle",
                            "{label_text}"
                        }
                    }
                ))
            } else {
                None
            }
        })}
    }
}

/// Render preview wire while connecting nodes as a dashed bezier curve.
///
/// When a keyboard connect candidate is active, the wire draws to that
/// candidate's input port instead of following the mouse.
pub fn render_preview_line(pipeline: &[Node], visual_state: &VisualGraphState) -> Option<Element> {
    visual_state.connecting_from.map(|(from_idx, is_output)| {
        let node = &pipeline[from_idx.index()];
        let start: UiPoint = if is_output {
            crate::flow::types::position_to_ui_point(node.output_port_position())
        } else {
            crate::flow::types::position_to_ui_point(node.input_port_position())
        };

        // If keyboard candidate exists, draw to its port position
        let end = if let Some(ref candidate_id) = visual_state.keyboard_connect_candidate {
            pipeline
                .iter()
                .find(|n| &n.id == candidate_id)
                .map(|candidate| {
                    if is_output {
                        crate::flow::types::position_to_ui_point(candidate.input_port_position())
                    } else {
                        crate::flow::types::position_to_ui_point(candidate.output_port_position())
                    }
                })
                .unwrap_or(visual_state.mouse_position)
        } else {
            visual_state
                .snapped_position
                .unwrap_or(visual_state.mouse_position)
        };

        let preview_idx = from_idx.index();
        let d = compute_bezier_path(start.x, start.y, end.x, end.y);

        rsx!(path {
            key: "preview-line-{preview_idx}",
            class: "wire-preview",
            d: "{d}",
            stroke: "var(--color-border)",
            stroke_width: "2",
            stroke_dasharray: "5,5",
            fill: "none",
            marker_end: "url(#arrowhead-preview)",
        })
    })
}
