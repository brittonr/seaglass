//! Pure flow-controls viewport derivations.
//!
//! The web shell adapts durable pipeline nodes into these minimal UI facts.

use crate::flow::geometry::{NODE_HEIGHT, NODE_WIDTH};
use crate::flow::state::VisualGraphState;
use crate::flow::types::UiPoint;

const FIT_PADDING_FRACTION: f32 = 0.1;
const MIN_FIT_ZOOM: f32 = 0.2;
const MAX_FIT_ZOOM: f32 = 2.0;
const PADDING_SIDE_COUNT: f32 = 2.0;
const DEFAULT_ZOOM: f32 = 1.0;
const ORIGIN: f32 = 0.0;
const ZOOM_STEP: f32 = 1.2;
const MAX_MANUAL_ZOOM: f32 = 3.0;
const ZOOM_PERCENT_FACTOR: f32 = 100.0;

/// Minimal node facts required by flow-control viewport fitting.
pub trait FlowControlsNodeView {
    fn flow_controls_position(&self) -> Option<UiPoint>;
}

/// Current flow-control viewport dimensions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlowViewport {
    pub width: f32,
    pub height: f32,
}

/// Bounding rectangle around positioned nodes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlowBoundingBox {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

/// View transform applied to the canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlowViewTransform {
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
}

#[derive(Clone, Copy)]
struct FitTransformInput {
    bounding_box: FlowBoundingBox,
    viewport: FlowViewport,
}

/// Calculate a bounding box around all positioned nodes.
pub fn calculate_bounding_box<N: FlowControlsNodeView>(nodes: &[N]) -> Option<FlowBoundingBox> {
    debug_assert!(nodes.iter().all(|node| {
        node.flow_controls_position()
            .is_none_or(|position| position.x.is_finite() && position.y.is_finite())
    }));

    let mut positions = nodes
        .iter()
        .filter_map(FlowControlsNodeView::flow_controls_position);
    let first_position = positions.next()?;
    let mut bounds = FlowBoundingBox {
        min_x: first_position.x,
        min_y: first_position.y,
        max_x: first_position.x + NODE_WIDTH,
        max_y: first_position.y + NODE_HEIGHT,
    };

    for position in positions {
        bounds.min_x = bounds.min_x.min(position.x);
        bounds.min_y = bounds.min_y.min(position.y);
        bounds.max_x = bounds.max_x.max(position.x + NODE_WIDTH);
        bounds.max_y = bounds.max_y.max(position.y + NODE_HEIGHT);
    }

    Some(bounds)
}

/// Calculate the fit-to-content transform, or reset when there are no positioned nodes.
pub fn fit_view_transform<N: FlowControlsNodeView>(
    nodes: &[N],
    viewport: FlowViewport,
) -> FlowViewTransform {
    match calculate_bounding_box(nodes) {
        Some(bounding_box) => calculate_fit_transform(FitTransformInput {
            bounding_box,
            viewport,
        }),
        None => reset_view_transform(),
    }
}

/// Default reset transform.
pub const fn reset_view_transform() -> FlowViewTransform {
    FlowViewTransform {
        zoom: DEFAULT_ZOOM,
        pan_x: ORIGIN,
        pan_y: ORIGIN,
    }
}

/// Apply a calculated transform to mutable visual state.
pub fn apply_view_transform(state: &mut VisualGraphState, transform: FlowViewTransform) {
    state.zoom = transform.zoom;
    state.pan_x = transform.pan_x;
    state.pan_y = transform.pan_y;
}

/// Calculate the next zoom value for the zoom-in control.
pub fn zoom_in_value(current_zoom: f32) -> f32 {
    debug_assert!(current_zoom.is_finite());

    (current_zoom * ZOOM_STEP).min(MAX_MANUAL_ZOOM)
}

/// Calculate the next zoom value for the zoom-out control.
pub fn zoom_out_value(current_zoom: f32) -> f32 {
    debug_assert!(current_zoom.is_finite());

    (current_zoom / ZOOM_STEP).max(MIN_FIT_ZOOM)
}

/// Convert zoom to the integer percentage shown in the controls.
pub fn zoom_percent(current_zoom: f32) -> i32 {
    let percent = current_zoom * ZOOM_PERCENT_FACTOR;
    if percent.is_finite() {
        percent as i32
    } else {
        i32::default()
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "fit planning uses finite checks and floating-point min/max APIs unavailable as stable const operations"
    )
)]
fn calculate_fit_transform(input: FitTransformInput) -> FlowViewTransform {
    let FlowBoundingBox {
        min_x,
        min_y,
        max_x,
        max_y,
    } = input.bounding_box;
    debug_assert!(min_x <= max_x);
    debug_assert!(min_y <= max_y);
    debug_assert!(input.viewport.width.is_finite());
    debug_assert!(input.viewport.height.is_finite());

    let content_width = max_x - min_x;
    let content_height = max_y - min_y;
    let padding_x = input.viewport.width * FIT_PADDING_FRACTION;
    let padding_y = input.viewport.height * FIT_PADDING_FRACTION;
    let available_width = input.viewport.width - PADDING_SIDE_COUNT * padding_x;
    let available_height = input.viewport.height - PADDING_SIDE_COUNT * padding_y;
    let zoom_x = if content_width > ORIGIN {
        available_width / content_width
    } else {
        DEFAULT_ZOOM
    };
    let zoom_y = if content_height > ORIGIN {
        available_height / content_height
    } else {
        DEFAULT_ZOOM
    };
    let zoom = zoom_x.min(zoom_y).clamp(MIN_FIT_ZOOM, MAX_FIT_ZOOM);
    let content_center_x = f32::midpoint(min_x, max_x);
    let content_center_y = f32::midpoint(min_y, max_y);
    let pan_x = input.viewport.width / PADDING_SIDE_COUNT - content_center_x * zoom;
    let pan_y = input.viewport.height / PADDING_SIDE_COUNT - content_center_y * zoom;

    FlowViewTransform { zoom, pan_x, pan_y }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODE_A_X: f32 = 10.0;
    const NODE_A_Y: f32 = 20.0;
    const NODE_B_X: f32 = 310.0;
    const NODE_B_Y: f32 = 220.0;
    const VIEWPORT_WIDTH: f32 = 800.0;
    const VIEWPORT_HEIGHT: f32 = 600.0;
    const EXPECTED_MIN_X: f32 = NODE_A_X;
    const EXPECTED_MIN_Y: f32 = NODE_A_Y;
    const EXPECTED_MAX_X: f32 = NODE_B_X + NODE_WIDTH;
    const EXPECTED_MAX_Y: f32 = NODE_B_Y + NODE_HEIGHT;
    const CURRENT_ZOOM: f32 = 1.0;
    const HIGH_ZOOM: f32 = 2.9;
    const LOW_ZOOM: f32 = 0.21;
    const EXPECTED_ZOOM_PERCENT: i32 = 125;
    const PERCENT_ZOOM: f32 = 1.25;

    #[derive(Debug, Clone, Copy)]
    struct TestNode {
        position: Option<UiPoint>,
    }

    impl TestNode {
        const fn positioned(x: f32, y: f32) -> Self {
            Self {
                position: Some(UiPoint::new(x, y)),
            }
        }

        const fn unpositioned() -> Self {
            Self { position: None }
        }
    }

    impl FlowControlsNodeView for TestNode {
        fn flow_controls_position(&self) -> Option<UiPoint> {
            self.position
        }
    }

    #[test]
    fn bounding_box_uses_positioned_nodes() {
        let nodes = vec![
            TestNode::positioned(NODE_A_X, NODE_A_Y),
            TestNode::unpositioned(),
            TestNode::positioned(NODE_B_X, NODE_B_Y),
        ];

        let bounds = calculate_bounding_box(&nodes).expect("positioned nodes should have bounds");

        assert_eq!(bounds.min_x, EXPECTED_MIN_X);
        assert_eq!(bounds.min_y, EXPECTED_MIN_Y);
        assert_eq!(bounds.max_x, EXPECTED_MAX_X);
        assert_eq!(bounds.max_y, EXPECTED_MAX_Y);
    }

    #[test]
    fn fit_view_transform_uses_padding_and_center() {
        let nodes = vec![
            TestNode::positioned(NODE_A_X, NODE_A_Y),
            TestNode::positioned(NODE_B_X, NODE_B_Y),
        ];
        let viewport = FlowViewport {
            width: VIEWPORT_WIDTH,
            height: VIEWPORT_HEIGHT,
        };

        let transform = fit_view_transform(&nodes, viewport);

        assert!(transform.zoom >= MIN_FIT_ZOOM);
        assert!(transform.zoom <= MAX_FIT_ZOOM);
        assert!(transform.pan_x.is_finite());
        assert!(transform.pan_y.is_finite());
    }

    #[test]
    fn fit_view_transform_resets_empty_or_unpositioned_nodes() {
        let viewport = FlowViewport {
            width: VIEWPORT_WIDTH,
            height: VIEWPORT_HEIGHT,
        };
        let empty_nodes = Vec::<TestNode>::new();
        let unpositioned_nodes = vec![TestNode::unpositioned()];

        assert_eq!(
            fit_view_transform(&empty_nodes, viewport),
            reset_view_transform()
        );
        assert_eq!(
            fit_view_transform(&unpositioned_nodes, viewport),
            reset_view_transform()
        );
    }

    #[test]
    fn zoom_controls_apply_bounds_and_percent() {
        assert_eq!(zoom_in_value(CURRENT_ZOOM), CURRENT_ZOOM * ZOOM_STEP);
        assert_eq!(zoom_in_value(HIGH_ZOOM), MAX_MANUAL_ZOOM);
        assert_eq!(zoom_out_value(LOW_ZOOM), MIN_FIT_ZOOM);
        assert_eq!(zoom_percent(PERCENT_ZOOM), EXPECTED_ZOOM_PERCENT);
        assert_eq!(zoom_percent(f32::INFINITY), i32::default());
    }

    #[test]
    fn apply_view_transform_updates_only_view_fields() {
        let mut state = VisualGraphState::default();
        let transform = FlowViewTransform {
            zoom: MAX_FIT_ZOOM,
            pan_x: NODE_A_X,
            pan_y: NODE_A_Y,
        };

        apply_view_transform(&mut state, transform);

        assert_eq!(state.zoom, transform.zoom);
        assert_eq!(state.pan_x, transform.pan_x);
        assert_eq!(state.pan_y, transform.pan_y);
    }
}
