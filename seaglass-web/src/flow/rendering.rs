//! Rendering functions for nodes and connections in the flow view
//!
//! Functional core: pure rendering logic that produces RSX elements.

use crate::flow::state::VisualGraphState;
use crate::flow::types::UiPoint;
use dioxus::prelude::*;
use seaglass_display_model::flow_logic::{bezier_midpoint, compute_bezier_path, format_edge_label};
use seaglass_types::pipeline::Node;
use seaglass_kernel::editor::PortRole;
// Matches .port-join and .port-unmatched in pipeline-canvas.css.
const SECONDARY_PORT_OFFSET_Y: f32 = 12.0;

/// Center of a visible port in graph world coordinates.
pub(super) fn port_world_position(node: &Node, role: PortRole) -> UiPoint {
    let mut position = match role {
        PortRole::MatchedOutput | PortRole::UnmatchedOutput => node.output_port_position(),
        PortRole::PrimaryInput | PortRole::JoinInput => node.input_port_position(),
    };
    if matches!(role, PortRole::JoinInput | PortRole::UnmatchedOutput) {
        position.y += SECONDARY_PORT_OFFSET_Y;
    }
    crate::flow::types::position_to_ui_point(position)
}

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
        for node in pipeline {
            {connection_for_source(pipeline, node, &node.input_source, false, zoom)}
            {node.join_source.as_ref().and_then(|source| connection_for_source(pipeline, node, source, true, zoom))}
        }
    }
}

fn connection_for_source(
    pipeline: &[Node],
    target: &Node,
    input: &seaglass_kernel::pipeline::InputSource,
    join: bool,
    zoom: f32,
) -> Option<Element> {
    let source_id = input.get_node_id()?;
    let source = pipeline.iter().find(|candidate| candidate.id == source_id)?;
    let source_role = if input.is_unmatched() {
        seaglass_kernel::editor::PortRole::UnmatchedOutput
    } else {
        seaglass_kernel::editor::PortRole::MatchedOutput
    };
    let target_role = if join {
        seaglass_kernel::editor::PortRole::JoinInput
    } else {
        seaglass_kernel::editor::PortRole::PrimaryInput
    };
    if !crate::flow::events::port_available(source, source_role)
        || !crate::flow::events::port_available(target, target_role) {
        return None;
    }
    Some(render_connection(source, target, input.is_unmatched(), join, zoom))
}

fn enabled_split(node: &Node) -> Option<&seaglass_types::pipeline::Transformation> {
    node.transformations.iter().find(|transformation| {
        transformation.enabled
            && transformation.type_name == seaglass_types::parsed::TransformationType::ConditionalSplit
    })
}

fn split_branch_label(node: &Node, parameter: &str, fallback: &str) -> String {
    enabled_split(node)
        .and_then(|transformation| transformation.params.as_ref())
        .and_then(|params| params.get(parameter))
        .map(|label| label.trim())
        .filter(|label| !label.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

fn render_connection(source: &Node, target: &Node, unmatched: bool, join: bool, zoom: f32) -> Element {
    let source_role = if unmatched { PortRole::UnmatchedOutput } else { PortRole::MatchedOutput };
    let target_role = if join { PortRole::JoinInput } else { PortRole::PrimaryInput };
    let start = port_world_position(source, source_role);
    let end = port_world_position(target, target_role);
    let d = compute_bezier_path(start.x, start.y, end.x, end.y);
    let label = if unmatched {
        format!(
            "\u{2717} {}",
            split_branch_label(source, "label_unmatched", "unmatched")
        )
    } else if enabled_split(source).is_some() {
        format!(
            "\u{2713} {}",
            split_branch_label(source, "label_matched", "matched")
        )
    } else {
        format_edge_label(&source.name)
    };
    let (mid_x, mid_y) = bezier_midpoint(start.x, start.y, end.x, end.y);
    let label_y = mid_y - 8.0;
    let role = if join { "join" } else { "primary" };
    let edge_test_id = format!("flow-edge-{role}-{}-{}", source.id, target.id);
    let edge_class = if unmatched { "edge-path edge-unmatched" } else { "edge-path" };
    let stroke_color = if unmatched { "var(--color-warning, #e8a838)" } else { "var(--color-text)" };
    let dash_array = if unmatched { "6,3" } else { "" };
    rsx! {
        path {
            key: "edge-{role}-{target.id}-{source.id}",
            class: "{edge_class}",
            "data-testid": "{edge_test_id}",
            d: "{d}",
            stroke: "{stroke_color}",
            stroke_width: "2",
            stroke_dasharray: "{dash_array}",
            fill: "none",
            marker_end: "url(#arrowhead)",
        }
        if zoom > 0.6 {
            text {
                key: "edge-label-{role}-{target.id}-{source.id}",
                class: "edge-label",
                x: "{mid_x}",
                y: "{label_y}",
                text_anchor: "middle",
                "{label}"
            }
        }
    }
}

/// Render preview wire while connecting nodes as a dashed bezier curve.
///
/// When a keyboard connect candidate is active, the wire draws to that
/// candidate's input port instead of following the mouse.
pub fn render_preview_line(pipeline: &[Node], visual_state: &VisualGraphState) -> Option<Element> {
    let (from_idx, is_output) = visual_state.connecting_from?;
    let node = pipeline.get(from_idx.index())?;
    let role = visual_state.connecting_from_role.unwrap_or(if is_output {
        seaglass_kernel::editor::PortRole::MatchedOutput
    } else {
        seaglass_kernel::editor::PortRole::PrimaryInput
    });
    if !crate::flow::events::port_available(node, role) {
        return None;
    }
    let start = port_world_position(node, role);

    let end = visual_state.keyboard_connect_candidate.as_deref()
        .and_then(|candidate_id| pipeline.iter().find(|node| node.id == candidate_id))
        .and_then(|candidate| {
            let opposite_role = if role.is_output() {
                seaglass_kernel::editor::PortRole::PrimaryInput
            } else {
                seaglass_kernel::editor::PortRole::MatchedOutput
            };
            if !crate::flow::events::port_available(candidate, opposite_role) {
                return None;
            }
            Some(port_world_position(candidate, opposite_role))
        })
        .unwrap_or_else(|| visual_state.snapped_position.unwrap_or(visual_state.mouse_position));
    let preview_idx = from_idx.index();
    let d = compute_bezier_path(start.x, start.y, end.x, end.y);

    Some(rsx!(path {
        key: "preview-line-{preview_idx}",
        class: "wire-preview",
        d: "{d}",
        stroke: "var(--color-border)",
        stroke_width: "2",
        stroke_dasharray: "5,5",
        fill: "none",
        marker_end: "url(#arrowhead-preview)",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn split_node(params: &[(&str, &str)]) -> Node {
        let mut node = Node::new("split".try_into().expect("valid fixture ID"), "split");
        let mut transformation =
            seaglass_types::pipeline::Transformation::new("ConditionalSplit", "", "");
        transformation.params = Some(
            params
                .iter()
                .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
                .collect::<HashMap<_, _>>(),
        );
        node.transformations.push(transformation);
        node
    }

    #[test]
    fn split_connection_labels_use_declared_branch_labels() {
        let node = split_node(&[
            ("label_matched", "adults"),
            ("label_unmatched", "minors"),
        ]);
        assert_eq!(split_branch_label(&node, "label_matched", "matched"), "adults");
        assert_eq!(split_branch_label(&node, "label_unmatched", "unmatched"), "minors");
    }

    #[test]
    fn split_connection_labels_fall_back_when_blank() {
        let node = split_node(&[("label_matched", "  ")]);
        assert_eq!(split_branch_label(&node, "label_matched", "matched"), "matched");
        assert_eq!(split_branch_label(&node, "label_unmatched", "unmatched"), "unmatched");
    }
}
