//! Flow node layout helpers.
//!
//! Functional core: deterministic layout calculations over minimal UI node views.

type SerPoint = crate::flow::types::SerPoint;
type UiPoint = crate::flow::types::UiPoint;

const MAX_SEARCH_RINGS: i32 = 100;
const DEFAULT_NODE_SPACING: f32 = 150.0;
const DEFAULT_LAYOUT_START_X: f32 = 100.0;
const DEFAULT_LAYOUT_START_Y: f32 = 100.0;
const NODE_COLLISION_DIVISOR: f32 = 2.0;
const SQUARED_DISTANCE_EXPONENT: i32 = 2;
const ZERO_DISTANCE: f32 = 0.0;
const NODE_COLLISION_RADIUS: f32 = crate::flow::geometry::NODE_WIDTH / NODE_COLLISION_DIVISOR;
const POSITIVE_RING_DIRECTION: i32 = 1;
const NEGATIVE_RING_DIRECTION: i32 = -1;
#[derive(Clone, Copy)]
struct RingDirection {
    x_multiplier: i32,
    y_multiplier: i32,
}

#[derive(Clone, Copy)]
struct CandidateSearch {
    ring: i32,
    ring_offset: i32,
}

const RING_DIRECTIONS: &[RingDirection] = &[
    RingDirection {
        x_multiplier: POSITIVE_RING_DIRECTION,
        y_multiplier: POSITIVE_RING_DIRECTION,
    },
    RingDirection {
        x_multiplier: NEGATIVE_RING_DIRECTION,
        y_multiplier: POSITIVE_RING_DIRECTION,
    },
    RingDirection {
        x_multiplier: NEGATIVE_RING_DIRECTION,
        y_multiplier: NEGATIVE_RING_DIRECTION,
    },
    RingDirection {
        x_multiplier: POSITIVE_RING_DIRECTION,
        y_multiplier: NEGATIVE_RING_DIRECTION,
    },
];

/// Minimal mutable node position interface for flow layout.
pub trait FlowLayoutNode {
    fn flow_position(&self) -> Option<UiPoint>;
    fn set_flow_position(&mut self, position: UiPoint);
}

/// Concrete layout node for UI-model-only callers and tests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutNode {
    pub position: Option<UiPoint>,
}

impl LayoutNode {
    pub const fn new(position: Option<UiPoint>) -> Self {
        Self { position }
    }
}

impl FlowLayoutNode for LayoutNode {
    fn flow_position(&self) -> Option<UiPoint> {
        self.position
    }

    fn set_flow_position(&mut self, position: UiPoint) {
        self.position = Some(position);
    }
}

const fn default_layout_start() -> UiPoint {
    UiPoint::new(DEFAULT_LAYOUT_START_X, DEFAULT_LAYOUT_START_Y)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "floating-point power and square-root operations are not available as stable const APIs"
    )
)]
fn distance_between(p1: UiPoint, p2: UiPoint) -> f32 {
    ((p1.x - p2.x).powi(SQUARED_DISTANCE_EXPONENT) + (p1.y - p2.y).powi(SQUARED_DISTANCE_EXPONENT))
        .sqrt()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "platform-width and floating-point coordinate casts remain runtime numeric operations"
    )
)]
fn grid_position(node_index: usize, column_count: i32) -> UiPoint {
    debug_assert!(column_count > 0, "grid column count must be positive");
    let row = (node_index as i32) / column_count;
    let col = (node_index as i32) % column_count;
    UiPoint::new(
        DEFAULT_LAYOUT_START_X + (col as f32 * DEFAULT_NODE_SPACING),
        DEFAULT_LAYOUT_START_Y + (row as f32 * DEFAULT_NODE_SPACING),
    )
}

fn grid_column_count(node_count: usize) -> i32 {
    (node_count as f32).sqrt().ceil() as i32
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "ring placement uses runtime integer-to-float coordinate conversion"
    )
)]
fn candidate_position(search: CandidateSearch, direction: RingDirection) -> UiPoint {
    debug_assert!(search.ring >= 0);
    debug_assert!(search.ring_offset >= 0);
    UiPoint::new(
        DEFAULT_LAYOUT_START_X
            + (DEFAULT_NODE_SPACING * (search.ring_offset * direction.x_multiplier) as f32),
        DEFAULT_LAYOUT_START_Y
            + (DEFAULT_NODE_SPACING * (search.ring * direction.y_multiplier) as f32),
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "rotated ring placement uses runtime integer-to-float coordinate conversion"
    )
)]
fn rotated_candidate_position(search: CandidateSearch, direction: RingDirection) -> UiPoint {
    debug_assert!(search.ring >= 0);
    debug_assert!(search.ring_offset >= 0);
    UiPoint::new(
        DEFAULT_LAYOUT_START_X
            + (DEFAULT_NODE_SPACING * (search.ring * direction.x_multiplier) as f32),
        DEFAULT_LAYOUT_START_Y
            + (DEFAULT_NODE_SPACING * (search.ring_offset * direction.y_multiplier) as f32),
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "collision checks dispatch through runtime layout-node trait methods and iterators"
    )
)]
fn is_position_free<N: FlowLayoutNode>(test_position: UiPoint, nodes: &[N]) -> bool {
    nodes.iter().all(|node| {
        let existing_position = node.flow_position().unwrap_or_else(default_layout_start);
        distance_between(test_position, existing_position) > NODE_COLLISION_RADIUS
    })
}

/// Arranges nodes in a simple grid layout.
pub fn arrange_nodes_in_grid<N: FlowLayoutNode>(nodes: &mut [N]) {
    if nodes.is_empty() {
        return;
    }

    let column_count = grid_column_count(nodes.len());
    if column_count <= 0 {
        return;
    }

    for (node_index, node) in nodes.iter_mut().enumerate() {
        node.set_flow_position(grid_position(node_index, column_count));
    }
}

/// Finds a free position for a newly created node so that it does not overlap existing nodes.
pub fn find_free_position<N: FlowLayoutNode>(nodes: &[N]) -> SerPoint {
    debug_assert!(MAX_SEARCH_RINGS > 0);
    debug_assert!(DEFAULT_NODE_SPACING > ZERO_DISTANCE);
    let mut ring = 0;
    while ring < MAX_SEARCH_RINGS {
        for ring_offset in 0..=ring {
            for &direction in RING_DIRECTIONS {
                let search = CandidateSearch { ring, ring_offset };
                let candidate = candidate_position(search, direction);
                if is_position_free(candidate, nodes) {
                    return SerPoint::from(candidate);
                }

                let rotated = rotated_candidate_position(search, direction);
                if is_position_free(rotated, nodes) {
                    return SerPoint::from(rotated);
                }
            }
        }
        ring += 1;
    }

    SerPoint::from(UiPoint::new(
        DEFAULT_LAYOUT_START_X + (DEFAULT_NODE_SPACING * MAX_SEARCH_RINGS as f32),
        DEFAULT_LAYOUT_START_Y + (DEFAULT_NODE_SPACING * MAX_SEARCH_RINGS as f32),
    ))
}
