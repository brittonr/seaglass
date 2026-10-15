//! User interaction helpers for the flow view.
//!
//! Functional core: pure hit-testing and connection logic with no side effects.

type GraphNodeIndex = crate::flow::types::GraphNodeIndex;
type NodeOrdinal = crate::flow::types::NodeOrdinal;
type PendingPort = crate::flow::types::PendingPort;
type PortKind = crate::flow::types::PortKind;
type PortRef = crate::flow::types::PortRef;
type UiPoint = crate::flow::types::UiPoint;

const MAGNETIC_SNAP_DISTANCE: f32 = crate::flow::types::constants::MAGNETIC_SNAP_DISTANCE;

const PORT_HIT_RADIUS: f32 = 10.0;
const SQUARED_DISTANCE_EXPONENT: i32 = 2;
const ZERO_DISTANCE: f32 = 0.0;

/// Node data needed by flow hit-testing without depending on runtime node types.
pub trait FlowHitNode {
    fn flow_id(&self) -> &str;
    fn flow_top_left(&self) -> UiPoint;
    fn flow_input_port(&self) -> UiPoint;
    fn flow_output_port(&self) -> UiPoint;
}

/// Borrowed node view for UI-model-only callers and tests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowNodeView<'a> {
    pub id: &'a str,
    pub top_left: UiPoint,
    pub input_port: UiPoint,
    pub output_port: UiPoint,
}

impl<'a> FlowNodeView<'a> {
    pub fn from_top_left(id: &'a str, top_left: UiPoint) -> Self {
        Self {
            id,
            top_left,
            input_port: UiPoint::new(
                top_left.x + crate::flow::geometry::INPUT_PORT_OFFSET_X,
                top_left.y + crate::flow::geometry::INPUT_PORT_OFFSET_Y,
            ),
            output_port: UiPoint::new(
                top_left.x + crate::flow::geometry::OUTPUT_PORT_OFFSET_X,
                top_left.y + crate::flow::geometry::OUTPUT_PORT_OFFSET_Y,
            ),
        }
    }

    pub const fn from_ports(
        id: &'a str,
        top_left: UiPoint,
        input_port: UiPoint,
        output_port: UiPoint,
    ) -> Self {
        Self {
            id,
            top_left,
            input_port,
            output_port,
        }
    }
}

impl FlowHitNode for FlowNodeView<'_> {
    fn flow_id(&self) -> &str {
        self.id
    }

    fn flow_top_left(&self) -> UiPoint {
        self.top_left
    }

    fn flow_input_port(&self) -> UiPoint {
        self.input_port
    }

    fn flow_output_port(&self) -> UiPoint {
        self.output_port
    }
}

/// Active compatibility port connection state: node index and whether it's an output port.
pub type ConnectingPort = Option<(GraphNodeIndex, bool)>;

/// A finalized connection between two nodes: (source_id, target_id).
pub type ConnectionPair = Option<(String, String)>;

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

fn node_ordinal_from_usize(index: usize) -> Option<NodeOrdinal> {
    u32::try_from(index).ok().map(NodeOrdinal::new)
}

fn node_at<N: FlowHitNode>(nodes: &[N], index: NodeOrdinal) -> Option<&N> {
    nodes.get(index.as_usize()?)
}

fn port_position<N: FlowHitNode>(node: &N, kind: PortKind) -> UiPoint {
    if kind.is_output() {
        node.flow_output_port()
    } else {
        node.flow_input_port()
    }
}

fn compatible_connection<N: FlowHitNode>(
    start_ref: PortRef,
    clicked_ref: PortRef,
    nodes: &[N],
) -> (PendingPort, ConnectionPair) {
    let (source_index, target_index) = if start_ref.is_output() {
        (start_ref.node(), clicked_ref.node())
    } else {
        (clicked_ref.node(), start_ref.node())
    };

    if let (Some(source_node), Some(target_node)) =
        (node_at(nodes, source_index), node_at(nodes, target_index))
    {
        let connection = (
            source_node.flow_id().to_string(),
            target_node.flow_id().to_string(),
        );
        return (None, Some(connection));
    }

    (None, None)
}

/// Determines whether point `p1` is within the port hit radius of `p2`.
pub fn is_near_point(p1: UiPoint, p2: UiPoint) -> bool {
    distance_between(p1, p2) < PORT_HIT_RADIUS
}

/// Finds the nearest port on another node using stable flow facts.
pub fn find_nearest_connectable_port<N: FlowHitNode>(
    position: UiPoint,
    connecting_from: PendingPort,
    nodes: &[N],
) -> Option<UiPoint> {
    debug_assert!(MAGNETIC_SNAP_DISTANCE > ZERO_DISTANCE);
    let mut nearest_distance = MAGNETIC_SNAP_DISTANCE;
    let mut nearest_point = None;

    if let Some(start_ref) = connecting_from {
        let from_index = start_ref.node();
        let _from_node = node_at(nodes, from_index)?;
        let from_index_usize = from_index.as_usize()?;

        for (node_index, node) in nodes.iter().enumerate() {
            if node_index != from_index_usize {
                let target_kind = if start_ref.is_output() {
                    PortKind::Input
                } else {
                    PortKind::Output
                };
                let candidate_point_px = port_position(node, target_kind);

                let distance = distance_between(position, candidate_point_px);
                debug_assert!(distance.is_finite());
                if distance < nearest_distance {
                    nearest_distance = distance;
                    nearest_point = Some(candidate_point_px);
                }
            }
        }
    }
    nearest_point
}

/// Finds the nearest port on another node for legacy graph-index callers.
pub fn find_nearest_port<N: FlowHitNode>(
    position: UiPoint,
    connecting_from: Option<(GraphNodeIndex, bool)>,
    nodes: &[N],
) -> Option<UiPoint> {
    find_nearest_connectable_port(
        position,
        crate::flow::adapter::graph::pending_to_fact(connecting_from),
        nodes,
    )
}

/// Check if a point is inside a node's rectangular bounds.
pub fn point_in_node_rect(point: UiPoint, node_top_left: UiPoint) -> bool {
    point.x >= node_top_left.x
        && point.x <= node_top_left.x + crate::flow::geometry::NODE_WIDTH
        && point.y >= node_top_left.y
        && point.y <= node_top_left.y + crate::flow::geometry::NODE_HEIGHT
}

/// Find which node contains the click position using stable flow facts.
pub fn find_clicked_node_ordinal<N: FlowHitNode>(
    click_pos: UiPoint,
    nodes: &[N],
) -> Option<NodeOrdinal> {
    for (node_index, node) in nodes.iter().enumerate() {
        if point_in_node_rect(click_pos, node.flow_top_left()) {
            return node_ordinal_from_usize(node_index);
        }
    }
    None
}

/// Find which node (if any) contains the click position for legacy graph callers.
pub fn find_clicked_node<N: FlowHitNode>(
    click_pos: UiPoint,
    nodes: &[N],
) -> Option<GraphNodeIndex> {
    find_clicked_node_ordinal(click_pos, nodes).and_then(crate::flow::adapter::graph::fact_to_node)
}

/// Find which port contains the click position using stable flow facts.
pub fn find_clicked_flow_port<N: FlowHitNode>(click_pos: UiPoint, nodes: &[N]) -> Option<PortRef> {
    for (node_index, node) in nodes.iter().enumerate() {
        let node_fact = node_ordinal_from_usize(node_index)?;
        let input_pos = node.flow_input_port();
        let output_pos = node.flow_output_port();

        if is_near_point(click_pos, input_pos) {
            return Some(PortRef::new(node_fact, PortKind::Input));
        } else if is_near_point(click_pos, output_pos) {
            return Some(PortRef::new(node_fact, PortKind::Output));
        }
    }
    None
}

/// Find which port, if any, contains the click position for legacy graph callers.
pub fn find_clicked_port<N: FlowHitNode>(
    click_pos: UiPoint,
    nodes: &[N],
) -> Option<(GraphNodeIndex, bool)> {
    find_clicked_flow_port(click_pos, nodes).and_then(crate::flow::adapter::graph::fact_to_port)
}

/// Handle port connection using stable flow facts.
pub fn handle_flow_port_connection<N: FlowHitNode>(
    clicked_ref: PortRef,
    connecting_from: PendingPort,
    nodes: &[N],
) -> (PendingPort, ConnectionPair) {
    if node_at(nodes, clicked_ref.node()).is_none() {
        return (connecting_from, None);
    }

    if let Some(start_ref) = connecting_from {
        if start_ref.kind() != clicked_ref.kind() {
            compatible_connection(start_ref, clicked_ref, nodes)
        } else {
            (connecting_from, None)
        }
    } else {
        (Some(clicked_ref), None)
    }
}

/// Handle port connection and return connection info for legacy graph callers.
pub fn handle_port_connection<N: FlowHitNode>(
    clicked_node_idx: GraphNodeIndex,
    is_output: bool,
    connecting_from: Option<(GraphNodeIndex, bool)>,
    nodes: &[N],
) -> (ConnectingPort, ConnectionPair) {
    let Some(clicked_ref) = crate::flow::adapter::graph::port_to_fact(clicked_node_idx, is_output)
    else {
        return (connecting_from, None);
    };
    let (new_connecting, connection) = handle_flow_port_connection(
        clicked_ref,
        crate::flow::adapter::graph::pending_to_fact(connecting_from),
        nodes,
    );

    (
        crate::flow::adapter::graph::fact_to_pending(new_connecting),
        connection,
    )
}
