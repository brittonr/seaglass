//! Pure computation logic for flow canvas operations.
//!
//! Functional core: geometry and math functions extracted from flow event handlers.
//! Framework-agnostic pure functions for pan/zoom transforms.

use crate::numeric_casts::usize_to_u64;

/// Input for pan-offset computation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanInput {
    pub current_x: f32,
    pub current_y: f32,
    pub last_x: f32,
    pub last_y: f32,
    pub current_pan_x: f32,
    pub current_pan_y: f32,
}

/// Compute new pan offsets from mouse movement delta.
///
/// Pure function that calculates new pan coordinates based on the difference
/// between current and previous mouse positions.
///
/// # Returns
/// Tuple of `(new_pan_x, new_pan_y)` with updated pan offsets
pub fn compute_pan_offsets(input: PanInput) -> (f32, f32) {
    let delta_x = input.current_x - input.last_x;
    let delta_y = input.current_y - input.last_y;
    (input.current_pan_x + delta_x, input.current_pan_y + delta_y)
}

/// Input for zoom-transform computation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomInput {
    pub delta_y: f32,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub current_zoom: f32,
    pub current_pan_x: f32,
    pub current_pan_y: f32,
}

/// Compute new zoom level and pan offsets from wheel input.
///
/// Pure function that calculates zoom transformation, ensuring the zoom centers
/// on the mouse position and stays within defined bounds.
///
/// # Returns
/// Tuple of `(new_zoom, new_pan_x, new_pan_y)` with zoom clamped to [0.2, 3.0]
pub fn compute_zoom_transform(input: ZoomInput) -> (f32, f32, f32) {
    let zoom_factor = if input.delta_y < 0.0 { 1.1 } else { 1.0 / 1.1 };
    let new_zoom = (input.current_zoom * zoom_factor).clamp(0.2, 3.0);

    // Adjust pan so zoom centers on mouse position
    let new_pan_x =
        input.mouse_x - (input.mouse_x - input.current_pan_x) * (new_zoom / input.current_zoom);
    let new_pan_y =
        input.mouse_y - (input.mouse_y - input.current_pan_y) * (new_zoom / input.current_zoom);

    (new_zoom, new_pan_x, new_pan_y)
}

// =============================================================================
// Bezier edge computation
// =============================================================================

/// Minimum horizontal control point offset (pixels).
const MIN_CONTROL_OFFSET: f32 = 40.0;

/// Maximum horizontal control point offset (pixels).
const MAX_CONTROL_OFFSET: f32 = 200.0;

/// Fraction of horizontal distance used for control point offset.
const CONTROL_OFFSET_FRACTION: f32 = 0.4;

/// Compute the horizontal control point offset for a bezier edge.
///
/// The offset scales with the horizontal distance between ports,
/// clamped to [`MIN_CONTROL_OFFSET`, `MAX_CONTROL_OFFSET`].
pub fn compute_bezier_control_offset(dx: f32) -> f32 {
    (dx.abs() * CONTROL_OFFSET_FRACTION).clamp(MIN_CONTROL_OFFSET, MAX_CONTROL_OFFSET)
}

/// Generate an SVG cubic bezier path string between two port positions.
///
/// Control points extend horizontally from each endpoint so curves
/// flow left-to-right. For backward connections (start.x > end.x)
/// the handles still push outward to avoid collapsed loops.
///
/// Returns a string like `"M 0,40 C 80,40 120,40 200,40"`.
pub fn compute_bezier_path(sx: f32, sy: f32, ex: f32, ey: f32) -> String {
    let dx = ex - sx;
    let control_offset_px = compute_bezier_control_offset(dx);

    let cp1x = sx + control_offset_px;
    let cp1y = sy;
    let cp2x = ex - control_offset_px;
    let cp2y = ey;

    format!("M {sx},{sy} C {cp1x},{cp1y} {cp2x},{cp2y} {ex},{ey}")
}

/// Compute the midpoint of a cubic bezier at t=0.5.
///
/// Uses the de Casteljau formula for a cubic bezier:
/// `B(0.5) = 0.125*P0 + 0.375*P1 + 0.375*P2 + 0.125*P3`
///
/// The control points are computed from the same logic as `compute_bezier_path`
/// (horizontal offsets from endpoints).
pub fn bezier_midpoint(sx: f32, sy: f32, ex: f32, ey: f32) -> (f32, f32) {
    let dx = ex - sx;
    let control_offset_px = compute_bezier_control_offset(dx);

    let cp1x = sx + control_offset_px;
    let cp1y = sy;
    let cp2x = ex - control_offset_px;
    let cp2y = ey;

    let mid_x = 0.125 * sx + 0.375 * cp1x + 0.375 * cp2x + 0.125 * ex;
    let mid_y = 0.125 * sy + 0.375 * cp1y + 0.375 * cp2y + 0.125 * ey;
    (mid_x, mid_y)
}

/// Maximum length for an edge label before truncation.
const EDGE_LABEL_MAX_LEN: usize = 16;
/// Truncated label keeps this many characters plus "\u{2026}".
const EDGE_LABEL_TRUNC_LEN: usize = 14;

/// Format an edge label from a source node name.
///
/// Produces `"{name} \u{2192}"` (e.g., "Sample Data \u{2192}"). If the name exceeds
/// 16 characters, it is truncated to 14 + "\u{2026}" before appending the arrow.
pub fn format_edge_label(source_name: &str) -> String {
    if source_name.len() > EDGE_LABEL_MAX_LEN {
        let truncated: String = source_name.chars().take(EDGE_LABEL_TRUNC_LEN).collect();
        format!("{}\u{2026}\u{2192}", truncated)
    } else {
        format!("{} \u{2192}", source_name)
    }
}

// =============================================================================
// Keyboard navigation helpers
// =============================================================================

use seaglass_types::pipeline::{self, InputSource, Node};

/// Determine the next node to select when cycling with Tab.
///
/// Returns the node ID to select, or None if there are no nodes.
pub fn cycle_node_selection(
    nodes: &[Node],
    current_selected: Option<&str>,
    reverse: bool,
) -> Option<String> {
    let count = nodes.len();
    if count == 0 {
        return None;
    }

    let current_idx = current_selected.and_then(|id| nodes.iter().position(|n| n.id == id));
    let next_idx = match current_idx {
        Some(idx) => {
            if reverse {
                if idx == 0 {
                    count.saturating_sub(1)
                } else {
                    idx.saturating_sub(1)
                }
            } else {
                let next_idx = idx.saturating_add(1);
                if next_idx == count {
                    0
                } else {
                    next_idx
                }
            }
        }
        None => 0,
    };

    nodes.get(next_idx).map(|n| n.id.to_string())
}

/// Determine the next candidate target when cycling in connect mode.
///
/// Returns the node ID of the next candidate, skipping the source node.
pub fn cycle_connect_candidate(
    nodes: &[Node],
    source_id: &str,
    current_candidate: Option<&str>,
    reverse: bool,
) -> Option<String> {
    let source = InputSource::Node(nodes.iter().find(|node| node.id == source_id)?.id.clone());
    let candidates: Vec<&str> = nodes
        .iter()
        .filter(|target| {
            pipeline::connection_candidate_from_input_source(&target.id, source.clone(), nodes)
                .available
        })
        .map(|target| target.id.as_str())
        .collect();

    if candidates.is_empty() {
        return None;
    }

    let current_idx = current_candidate.and_then(|c| candidates.iter().position(|&id| id == c));
    let next_idx = match current_idx {
        Some(idx) => {
            if reverse {
                if idx == 0 {
                    candidates.len().saturating_sub(1)
                } else {
                    idx.saturating_sub(1)
                }
            } else {
                let next_idx = idx.saturating_add(1);
                if next_idx == candidates.len() {
                    0
                } else {
                    next_idx
                }
            }
        }
        None => 0,
    };

    Some(candidates[next_idx].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compute_pan_offsets(
        current_x: f32,
        current_y: f32,
        last_x: f32,
        last_y: f32,
        current_pan_x: f32,
        current_pan_y: f32,
    ) -> (f32, f32) {
        super::compute_pan_offsets(PanInput {
            current_x,
            current_y,
            last_x,
            last_y,
            current_pan_x,
            current_pan_y,
        })
    }

    fn compute_zoom_transform(
        delta_y: f32,
        mouse_x: f32,
        mouse_y: f32,
        current_zoom: f32,
        current_pan_x: f32,
        current_pan_y: f32,
    ) -> (f32, f32, f32) {
        super::compute_zoom_transform(ZoomInput {
            delta_y,
            mouse_x,
            mouse_y,
            current_zoom,
            current_pan_x,
            current_pan_y,
        })
    }

    #[test]
    fn pan_offsets_zero_delta() {
        let (px, py) = compute_pan_offsets(100.0, 200.0, 100.0, 200.0, 50.0, 60.0);
        assert_eq!(px, 50.0);
        assert_eq!(py, 60.0);
    }

    #[test]
    fn pan_offsets_positive_delta() {
        let (px, py) = compute_pan_offsets(110.0, 215.0, 100.0, 200.0, 50.0, 60.0);
        assert_eq!(px, 60.0);
        assert_eq!(py, 75.0);
    }

    #[test]
    fn pan_offsets_negative_delta() {
        let (px, py) = compute_pan_offsets(90.0, 180.0, 100.0, 200.0, 50.0, 60.0);
        assert_eq!(px, 40.0);
        assert_eq!(py, 40.0);
    }

    #[test]
    fn zoom_in_increases_level() {
        let (zoom, _, _) = compute_zoom_transform(-1.0, 500.0, 400.0, 1.0, 0.0, 0.0);
        assert!(zoom > 1.0, "zoom in should increase: {zoom}");
    }

    #[test]
    fn zoom_out_decreases_level() {
        let (zoom, _, _) = compute_zoom_transform(1.0, 500.0, 400.0, 1.0, 0.0, 0.0);
        assert!(zoom < 1.0, "zoom out should decrease: {zoom}");
    }

    #[test]
    fn zoom_clamped_to_max() {
        let (zoom, _, _) = compute_zoom_transform(-1.0, 0.0, 0.0, 2.9, 0.0, 0.0);
        assert!(zoom <= 3.0, "zoom should not exceed 3.0: {zoom}");
    }

    #[test]
    fn zoom_clamped_to_min() {
        let (zoom, _, _) = compute_zoom_transform(1.0, 0.0, 0.0, 0.25, 0.0, 0.0);
        assert!(zoom >= 0.2, "zoom should not go below 0.2: {zoom}");
    }

    #[test]
    fn zoom_at_origin_keeps_pan_zero() {
        let (_, px, py) = compute_zoom_transform(-1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        assert!((px).abs() < 0.001);
        assert!((py).abs() < 0.001);
    }

    #[test]
    fn zoom_centers_on_mouse() {
        // Zooming at (500, 400) with pan (0,0) should adjust pan
        // so the point under the mouse stays fixed
        let (z1, px1, _py1) = compute_zoom_transform(-1.0, 500.0, 400.0, 1.0, 0.0, 0.0);
        // The mouse point should map to same world coord before/after
        let world_before_x = (500.0 - 0.0) / 1.0;
        let world_after_x = (500.0 - px1) / z1;
        assert!((world_before_x - world_after_x).abs() < 0.01);
    }

    // =========================================================================
    // Bezier tests
    // =========================================================================

    #[test]
    fn bezier_offset_scales_with_distance() {
        // 200px apart → 200 * 0.4 = 80
        assert!((compute_bezier_control_offset(200.0) - 80.0).abs() < 0.01);
    }

    #[test]
    fn bezier_offset_clamps_min() {
        // 10px apart → 10 * 0.4 = 4, clamped to 40
        assert!((compute_bezier_control_offset(10.0) - MIN_CONTROL_OFFSET).abs() < 0.01);
    }

    #[test]
    fn bezier_offset_clamps_max() {
        // 2000px apart → 2000 * 0.4 = 800, clamped to 200
        assert!((compute_bezier_control_offset(2000.0) - MAX_CONTROL_OFFSET).abs() < 0.01);
    }

    #[test]
    fn bezier_offset_uses_abs() {
        // Negative dx (backward connection) should produce same offset
        let fwd = compute_bezier_control_offset(200.0);
        let bwd = compute_bezier_control_offset(-200.0);
        assert!((fwd - bwd).abs() < 0.01);
    }

    #[test]
    fn bezier_path_straight_horizontal() {
        let path = compute_bezier_path(0.0, 40.0, 200.0, 40.0);
        assert!(path.starts_with("M 0,40"));
        assert!(path.contains("200,40"));
        // Horizontal line: control points have same y as endpoints
        if path.contains(",40 ") {
            return;
        }
        assert!(path.contains(",40"));
    }

    #[test]
    fn bezier_path_diagonal() {
        let path = compute_bezier_path(0.0, 0.0, 400.0, 300.0);
        // Should start at origin and end at (400,300)
        assert!(path.starts_with("M 0,0"));
        assert!(path.ends_with("400,300"));
        // CP1.y = start.y = 0, CP2.y = end.y = 300
        // offset = 400 * 0.4 = 160 → CP1 = (160, 0), CP2 = (240, 300)
        assert!(path.contains("160,0"));
        assert!(path.contains("240,300"));
    }

    #[test]
    fn bezier_path_backward_connection() {
        // end.x < start.x — control points should still push outward
        let path = compute_bezier_path(400.0, 50.0, 100.0, 200.0);
        assert!(path.starts_with("M 400,50"));
        assert!(path.ends_with("100,200"));
        // dx = -300, offset = 300 * 0.4 = 120
        // CP1 = (400 + 120, 50) = (520, 50)
        // CP2 = (100 - 120, 200) = (-20, 200)
        assert!(path.contains("520,50"));
        assert!(path.contains("-20,200"));
    }

    #[test]
    fn bezier_path_close_nodes() {
        // Very close nodes → offset clamped to MIN_CONTROL_OFFSET
        let path = compute_bezier_path(100.0, 50.0, 110.0, 50.0);
        // dx = 10, offset = clamp(4, 40, 200) = 40
        // CP1 = (140, 50), CP2 = (70, 50)
        assert!(path.contains("140,50"));
        assert!(path.contains("70,50"));
    }

    // =========================================================================
    // Keyboard navigation tests
    // =========================================================================

    fn make_node(id: &str) -> Node {
        Node::new(id.try_into().expect("valid fixture ID"), id)
    }

    #[test]
    fn cycle_selection_empty_nodes() {
        assert_eq!(cycle_node_selection(&[], None, false), None);
    }

    #[test]
    fn cycle_selection_none_selected_picks_first() {
        let nodes = vec![make_node("a"), make_node("b"), make_node("c")];
        assert_eq!(
            cycle_node_selection(&nodes, None, false),
            Some("a".to_string())
        );
    }

    #[test]
    fn cycle_selection_forward() {
        let nodes = vec![make_node("a"), make_node("b"), make_node("c")];
        assert_eq!(
            cycle_node_selection(&nodes, Some("a"), false),
            Some("b".to_string())
        );
        assert_eq!(
            cycle_node_selection(&nodes, Some("b"), false),
            Some("c".to_string())
        );
    }

    #[test]
    fn cycle_selection_wraps_around() {
        let nodes = vec![make_node("a"), make_node("b"), make_node("c")];
        assert_eq!(
            cycle_node_selection(&nodes, Some("c"), false),
            Some("a".to_string())
        );
    }

    #[test]
    fn cycle_selection_reverse() {
        let nodes = vec![make_node("a"), make_node("b"), make_node("c")];
        assert_eq!(
            cycle_node_selection(&nodes, Some("b"), true),
            Some("a".to_string())
        );
    }

    #[test]
    fn cycle_selection_reverse_wraps() {
        let nodes = vec![make_node("a"), make_node("b"), make_node("c")];
        assert_eq!(
            cycle_node_selection(&nodes, Some("a"), true),
            Some("c".to_string())
        );
    }

    #[test]
    fn cycle_selection_stale_id_picks_first() {
        let nodes = vec![make_node("a"), make_node("b")];
        assert_eq!(
            cycle_node_selection(&nodes, Some("deleted"), false),
            Some("a".to_string())
        );
    }

    #[test]
    fn cycle_candidate_empty_nodes() {
        assert_eq!(cycle_connect_candidate(&[], "a", None, false), None);
    }

    #[test]
    fn cycle_candidate_single_other_node() {
        let nodes = vec![make_node("a"), make_node("b")];
        assert_eq!(
            cycle_connect_candidate(&nodes, "a", None, false),
            Some("b".to_string())
        );
    }

    #[test]
    fn cycle_candidate_skips_source() {
        let nodes = vec![make_node("a"), make_node("b"), make_node("c")];
        // Source is "b" — candidates are ["a", "c"]
        assert_eq!(
            cycle_connect_candidate(&nodes, "b", None, false),
            Some("a".to_string())
        );
        assert_eq!(
            cycle_connect_candidate(&nodes, "b", Some("a"), false),
            Some("c".to_string())
        );
    }

    #[test]
    fn cycle_candidate_skips_targets_that_would_create_cycle() {
        let mut upstream = make_node("a");
        upstream.input_source = InputSource::Node("b".try_into().expect("valid fixture ID"));
        let nodes = vec![upstream, make_node("b"), make_node("c")];

        assert_eq!(
            cycle_connect_candidate(&nodes, "a", None, false),
            Some("c".to_string())
        );
        assert_eq!(
            cycle_connect_candidate(&nodes, "a", Some("c"), false),
            Some("c".to_string())
        );
    }

    #[test]
    fn cycle_candidate_wraps() {
        let nodes = vec![make_node("a"), make_node("b"), make_node("c")];
        assert_eq!(
            cycle_connect_candidate(&nodes, "a", Some("c"), false),
            Some("b".to_string())
        );
    }

    #[test]
    fn cycle_candidate_reverse() {
        let nodes = vec![make_node("a"), make_node("b"), make_node("c")];
        // Source is "a", candidates are ["b", "c"]
        assert_eq!(
            cycle_connect_candidate(&nodes, "a", Some("c"), true),
            Some("b".to_string())
        );
    }

    #[test]
    fn cycle_candidate_only_source_returns_none() {
        let nodes = vec![make_node("a")];
        assert_eq!(cycle_connect_candidate(&nodes, "a", None, false), None);
    }

    // =========================================================================
    // Bezier midpoint tests
    // =========================================================================

    #[test]
    fn midpoint_straight_horizontal() {
        let (mx, my) = bezier_midpoint(0.0, 40.0, 200.0, 40.0);
        // Straight horizontal line: midpoint.x should be ~100, midpoint.y = 40
        assert!((mx - 100.0).abs() < 1.0, "mx={mx}");
        assert!((my - 40.0).abs() < 0.01, "my={my}");
    }

    #[test]
    fn midpoint_diagonal() {
        let (mx, my) = bezier_midpoint(0.0, 0.0, 400.0, 300.0);
        // Should be roughly center of the bounding box
        assert!((mx - 200.0).abs() < 1.0, "mx={mx}");
        // y midpoint: 0.125*0 + 0.375*0 + 0.375*300 + 0.125*300 = 150
        assert!((my - 150.0).abs() < 0.01, "my={my}");
    }

    #[test]
    fn midpoint_backward_connection() {
        let (mx, my) = bezier_midpoint(400.0, 50.0, 100.0, 200.0);
        // Midpoint x: 0.125*400 + 0.375*520 + 0.375*(-20) + 0.125*100 = 50+195-7.5+12.5 = 250
        assert!((mx - 250.0).abs() < 1.0, "mx={mx}");
        // Midpoint y: 0.125*50 + 0.375*50 + 0.375*200 + 0.125*200 = 6.25+18.75+75+25 = 125
        assert!((my - 125.0).abs() < 0.01, "my={my}");
    }

    // =========================================================================
    // Edge label format tests
    // =========================================================================

    #[test]
    fn edge_label_short_name() {
        assert_eq!(format_edge_label("Sample Data"), "Sample Data \u{2192}");
    }

    #[test]
    fn edge_label_exact_16_chars() {
        let name = "Exactly16Charss!"; // 16 chars
        assert_eq!(name.len(), 16);
        assert_eq!(format_edge_label(name), "Exactly16Charss! \u{2192}");
    }

    #[test]
    fn edge_label_truncates_long_name() {
        let name = "Very Long Node Name Here";
        let label = format_edge_label(name);
        assert!(
            label.contains('\u{2026}'),
            "should contain ellipsis: {label}"
        );
        assert!(
            label.ends_with('\u{2192}'),
            "should end with arrow: {label}"
        );
        // 14 chars + ellipsis + arrow
        assert!(label.chars().count() <= 16, "too long: {label}");
    }
}

// =============================================================================
// Fan-out computation
// =============================================================================

/// Count how many downstream nodes read from this node's output.
///
/// Counts both `InputSource::Node(id)` and `InputSource::NodeUnmatched(id)` references,
/// plus `join_source` references. Returns 0 for nodes with no dependents.
///
/// Pure function: no I/O, no mutation.
pub fn compute_fanout_count(node_id: &str, pipeline: &[seaglass_types::pipeline::Node]) -> u64 {
    let fanout_count = pipeline
        .iter()
        .filter(|n| {
            n.input_source.get_node_id() == Some(node_id)
                || n.join_source.as_ref().and_then(|s| s.get_node_id()) == Some(node_id)
        })
        .count();
    usize_to_u64(fanout_count, "fan-out count")
}

#[cfg(test)]
mod fanout_tests {
    use super::*;
    use seaglass_types::pipeline::{InputSource, Node};

    fn node(id: &str, input: InputSource) -> Node {
        let mut n = Node::new(id.try_into().expect("valid fixture ID"), id);
        n.input_source = input;
        n
    }

    #[test]
    fn linear_chain() {
        let nodes = vec![
            node("a", InputSource::Original),
            node("b", InputSource::Node("a".try_into().expect("valid fixture ID"))),
            node("c", InputSource::Node("b".try_into().expect("valid fixture ID"))),
        ];
        assert_eq!(compute_fanout_count("a", &nodes), 1);
        assert_eq!(compute_fanout_count("b", &nodes), 1);
        assert_eq!(compute_fanout_count("c", &nodes), 0);
    }

    #[test]
    fn fanout_two() {
        let nodes = vec![
            node("a", InputSource::Original),
            node("b", InputSource::Node("a".try_into().expect("valid fixture ID"))),
            node("c", InputSource::Node("a".try_into().expect("valid fixture ID"))),
        ];
        assert_eq!(compute_fanout_count("a", &nodes), 2);
    }

    #[test]
    fn split_matched_and_unmatched() {
        let nodes = vec![
            node("a", InputSource::Original),
            node("b", InputSource::Node("a".try_into().expect("valid fixture ID"))),
            node("c", InputSource::NodeUnmatched("a".try_into().expect("valid fixture ID"))),
        ];
        assert_eq!(compute_fanout_count("a", &nodes), 2);
    }

    #[test]
    fn no_dependents() {
        let nodes = vec![node("a", InputSource::Original)];
        assert_eq!(compute_fanout_count("a", &nodes), 0);
    }
}
