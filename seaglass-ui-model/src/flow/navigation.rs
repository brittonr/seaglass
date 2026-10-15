//! Pure flow graph navigation facts.
//!
//! Search, status filtering, dependency jumps, minimap projection, and
//! jump-to-node viewport planning live here so web shells only adapt explicit
//! graph facts and apply returned intents.

use crate::flow::controls_model::{FlowBoundingBox, FlowViewTransform, FlowViewport};
use crate::flow::geometry::{NODE_HEIGHT, NODE_WIDTH};
use crate::flow::types::UiPoint;
use std::cmp::Ordering;
use std::collections::BTreeSet;

const CENTER_DIVISOR: f32 = 2.0;
const DEFAULT_NAVIGATION_ZOOM: f32 = 1.0;
const SEARCH_EMPTY_QUERY_SCORE: u16 = 0;
const SEARCH_EXACT_LABEL_SCORE: u16 = 1;
const SEARCH_LABEL_PREFIX_SCORE: u16 = 2;
const SEARCH_LABEL_CONTAINS_SCORE: u16 = 3;
const SEARCH_KIND_CONTAINS_SCORE: u16 = 4;
const SEARCH_STATUS_CONTAINS_SCORE: u16 = 5;
const MINIMAP_ORIGIN: f32 = 0.0;
const MAX_MINIMAP_GRAPH_SPAN_PX: f32 = 1_000_000.0;

/// Stable navigation status used by filters and search.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeNavigationStatus {
    /// No execution or diagnostic state is active.
    Idle,
    /// Node is currently executing.
    Running,
    /// Node completed successfully.
    Completed,
    /// Node output came from cache.
    Cached,
    /// Node is dirty and should be recalculated.
    Dirty,
    /// Node has an execution or validation error.
    Error,
    /// Shell did not provide diagnostics for this node.
    #[default]
    Unknown,
}

impl NodeNavigationStatus {
    /// Human-readable lowercase label used by search and data attributes.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new navigation states must fail compilation until their stable search label is defined"
        )
    )]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Cached => "cached",
            Self::Dirty => "dirty",
            Self::Error => "error",
            Self::Unknown => "unknown",
        }
    }
}

/// Status filter for navigation results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationStatusFilter {
    /// Include every node regardless of status.
    Any,
    /// Include only nodes with this status.
    Only(NodeNavigationStatus),
}

impl NavigationStatusFilter {
    /// Return whether a status passes this filter.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new navigation filter variants must fail compilation until inclusion semantics are defined"
        )
    )]
    pub const fn matches(self, status: NodeNavigationStatus) -> bool {
        match self {
            Self::Any => true,
            Self::Only(expected) => expected as u8 == status as u8,
        }
    }

    /// Label used by accessible UI controls.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new navigation filter variants must fail compilation until their accessible label is defined"
        )
    )]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Any => "all",
            Self::Only(status) => status.label(),
        }
    }
}

/// Minimal graph facts required by navigation.
pub trait FlowNavigationNodeView {
    /// Stable node identifier.
    fn navigation_id(&self) -> &str;

    /// Visible node label.
    fn navigation_label(&self) -> &str;

    /// Transformation/type/source label.
    fn navigation_kind(&self) -> &str;

    /// Optional status facts. Missing diagnostics map to `Unknown`.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "missing optional diagnostics safely fail closed to the explicit Unknown state"
        )
    )]
    fn navigation_status(&self) -> Option<NodeNavigationStatus> {
        None
    }

    /// Optional node position in world/canvas coordinates.
    fn navigation_position(&self) -> Option<UiPoint>;
}

/// Search field that produced a match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationMatchedField {
    /// Query was empty and the node was included by filter.
    All,
    /// Display label matched.
    Label,
    /// Node kind/type matched.
    Kind,
    /// Status label matched.
    Status,
}

/// A deterministic node search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationSearchResult {
    pub node_id: String,
    pub label: String,
    pub kind: String,
    pub status: NodeNavigationStatus,
    pub rank: u16,
    pub matched_field: NavigationMatchedField,
}

/// Directed edge facts for dependency navigation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationEdge {
    pub source_id: String,
    pub target_id: String,
}

impl NavigationEdge {
    /// Create a dependency edge from upstream/source to downstream/target.
    pub fn new(source_id: impl Into<String>, target_id: impl Into<String>) -> Self {
        Self {
            source_id: source_id.into(),
            target_id: target_id.into(),
        }
    }
}

/// Direction for dependency jump planning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DependencyDirection {
    /// Jump to a direct upstream dependency.
    Upstream,
    /// Jump to a direct downstream dependent.
    Downstream,
}

/// Structured fail-closed diagnostics for navigation actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationDiagnostic {
    /// Requested node does not exist in current graph facts.
    MissingTarget { node_id: String },
    /// Requested node exists but is hidden by the active filter.
    HiddenByFilter {
        node_id: String,
        filter: NavigationStatusFilter,
    },
    /// Requested node exists but has no position facts.
    MissingPosition { node_id: String },
    /// Requested node position has non-finite coordinates.
    NonFinitePosition { node_id: String },
    /// Viewport facts are invalid.
    InvalidViewport,
    /// Zoom is invalid.
    InvalidZoom,
    /// No dependency target exists for the selected node and direction.
    NoDependencyTarget {
        node_id: String,
        direction: DependencyDirection,
    },
    /// Minimap bounds cannot be represented finitely.
    GraphBoundsNotFinite,
}

/// Planned shell action for focusing a node.
#[derive(Debug, Clone, PartialEq)]
pub enum NavigationActionPlan {
    /// Select the node and apply the viewport transform.
    FocusNode {
        node_id: String,
        transform: FlowViewTransform,
    },
    /// Do not mutate shell state; report why.
    NoOp { diagnostic: NavigationDiagnostic },
}

/// Projected minimap point for a node.
#[derive(Debug, Clone, PartialEq)]
pub struct MinimapNodeProjection {
    pub node_id: String,
    pub x: f32,
    pub y: f32,
    pub status: NodeNavigationStatus,
}

/// Minimap projection facts.
#[derive(Debug, Clone, PartialEq)]
pub struct MinimapProjection {
    pub bounds: Option<FlowBoundingBox>,
    pub nodes: Vec<MinimapNodeProjection>,
}

#[derive(Debug, Clone)]
struct NavigationItem {
    id: String,
    label: String,
    kind: String,
    status: NodeNavigationStatus,
    position: Option<UiPoint>,
}

impl NavigationItem {
    fn from_node<N: FlowNavigationNodeView>(node: &N) -> Option<Self> {
        let id = node.navigation_id().trim();
        if id.is_empty() {
            return None;
        }

        Some(Self {
            id: id.to_string(),
            label: node.navigation_label().trim().to_string(),
            kind: node.navigation_kind().trim().to_string(),
            status: node.navigation_status().unwrap_or_default(),
            position: node.navigation_position(),
        })
    }
}

/// Search nodes by label, kind, and status with deterministic tie-breaks.
pub fn search_nodes<N: FlowNavigationNodeView>(
    nodes: &[N],
    query: &str,
    filter: NavigationStatusFilter,
) -> Vec<NavigationSearchResult> {
    let normalized_query = normalized_query(query);
    let mut results: Vec<NavigationSearchResult> = nodes
        .iter()
        .filter_map(NavigationItem::from_node)
        .filter(|item| filter.matches(item.status))
        .filter_map(|item| search_result_for_item(item, &normalized_query))
        .collect();

    results.sort_by(compare_search_results);
    results
}

/// Return direct dependency targets for a node in stable ID order.
pub fn dependency_targets(
    edges: &[NavigationEdge],
    node_id: &str,
    direction: DependencyDirection,
) -> Vec<String> {
    let mut targets = BTreeSet::new();
    for edge in edges {
        match direction {
            DependencyDirection::Upstream if edge.target_id == node_id => {
                targets.insert(edge.source_id.clone());
            }
            DependencyDirection::Downstream if edge.source_id == node_id => {
                targets.insert(edge.target_id.clone());
            }
            _ => {}
        }
    }
    targets.into_iter().collect()
}

/// Explicit facts for one direct dependency jump.
pub struct DependencyJumpRequest<'a, N> {
    pub nodes: &'a [N],
    pub edges: &'a [NavigationEdge],
    pub node_id: &'a str,
    pub direction: DependencyDirection,
    pub filter: NavigationStatusFilter,
    pub viewport: FlowViewport,
    pub zoom: f32,
}

/// Plan a fail-closed jump to a direct upstream or downstream dependency.
pub fn plan_dependency_jump<N: FlowNavigationNodeView>(
    request: DependencyJumpRequest<'_, N>,
) -> NavigationActionPlan {
    let targets = dependency_targets(request.edges, request.node_id, request.direction);
    for target_id in targets {
        let plan = plan_jump_to_node(
            request.nodes,
            &target_id,
            request.filter,
            request.viewport,
            request.zoom,
        );
        if matches!(plan, NavigationActionPlan::FocusNode { .. }) {
            return plan;
        }
    }

    NavigationActionPlan::NoOp {
        diagnostic: NavigationDiagnostic::NoDependencyTarget {
            node_id: request.node_id.to_string(),
            direction: request.direction,
        },
    }
}

/// Plan a fail-closed jump to one node.
pub fn plan_jump_to_node<N: FlowNavigationNodeView>(
    nodes: &[N],
    target_id: &str,
    filter: NavigationStatusFilter,
    viewport: FlowViewport,
    zoom: f32,
) -> NavigationActionPlan {
    let Some(item) = find_item(nodes, target_id) else {
        return NavigationActionPlan::NoOp {
            diagnostic: NavigationDiagnostic::MissingTarget {
                node_id: target_id.to_string(),
            },
        };
    };

    if !filter.matches(item.status) {
        return NavigationActionPlan::NoOp {
            diagnostic: NavigationDiagnostic::HiddenByFilter {
                node_id: item.id,
                filter,
            },
        };
    }

    let Some(position) = item.position else {
        return NavigationActionPlan::NoOp {
            diagnostic: NavigationDiagnostic::MissingPosition { node_id: item.id },
        };
    };

    if !position.x.is_finite() || !position.y.is_finite() {
        return NavigationActionPlan::NoOp {
            diagnostic: NavigationDiagnostic::NonFinitePosition { node_id: item.id },
        };
    }

    if !valid_viewport(viewport) {
        return NavigationActionPlan::NoOp {
            diagnostic: NavigationDiagnostic::InvalidViewport,
        };
    }

    if !valid_zoom(zoom) {
        return NavigationActionPlan::NoOp {
            diagnostic: NavigationDiagnostic::InvalidZoom,
        };
    }

    NavigationActionPlan::FocusNode {
        node_id: item.id,
        transform: focus_transform(position, viewport, zoom),
    }
}

/// Project visible positioned nodes into minimap coordinates.
pub fn project_minimap<N: FlowNavigationNodeView>(
    nodes: &[N],
    target: FlowViewport,
    filter: NavigationStatusFilter,
) -> Result<MinimapProjection, NavigationDiagnostic> {
    if !valid_viewport(target) {
        return Err(NavigationDiagnostic::InvalidViewport);
    }

    let mut items: Vec<NavigationItem> = nodes
        .iter()
        .filter_map(NavigationItem::from_node)
        .filter(|item| filter.matches(item.status))
        .filter(|item| item.position.is_some())
        .collect();
    items.sort_by(|left, right| left.id.cmp(&right.id));

    if items.is_empty() {
        return Ok(MinimapProjection {
            bounds: None,
            nodes: Vec::new(),
        });
    }

    let bounds = minimap_bounds(&items)?;
    let scale = minimap_scale(bounds, target)?;
    let nodes = minimap_points(&items, bounds, scale)?;

    Ok(MinimapProjection {
        bounds: Some(bounds),
        nodes,
    })
}

/// Convenience default zoom for shells that do not expose explicit zoom facts.
pub const fn default_navigation_zoom() -> f32 {
    DEFAULT_NAVIGATION_ZOOM
}

fn normalized_query(query: &str) -> String {
    query.trim().to_lowercase()
}

fn search_result_for_item(
    item: NavigationItem,
    normalized_query: &str,
) -> Option<NavigationSearchResult> {
    let (rank, matched_field) = match_score(&item, normalized_query)?;
    Some(NavigationSearchResult {
        node_id: item.id,
        label: item.label,
        kind: item.kind,
        status: item.status,
        rank,
        matched_field,
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "case-insensitive search ranking allocates normalized labels through non-const string APIs"
    )
)]
fn match_score(
    item: &NavigationItem,
    normalized_query: &str,
) -> Option<(u16, NavigationMatchedField)> {
    if normalized_query.is_empty() {
        return Some((SEARCH_EMPTY_QUERY_SCORE, NavigationMatchedField::All));
    }

    let label = item.label.to_lowercase();
    let kind = item.kind.to_lowercase();
    let status = item.status.label();

    if label == normalized_query {
        return Some((SEARCH_EXACT_LABEL_SCORE, NavigationMatchedField::Label));
    }
    if label.starts_with(normalized_query) {
        return Some((SEARCH_LABEL_PREFIX_SCORE, NavigationMatchedField::Label));
    }
    if label.contains(normalized_query) {
        return Some((SEARCH_LABEL_CONTAINS_SCORE, NavigationMatchedField::Label));
    }
    if kind.contains(normalized_query) {
        return Some((SEARCH_KIND_CONTAINS_SCORE, NavigationMatchedField::Kind));
    }
    if status.contains(normalized_query) {
        return Some((SEARCH_STATUS_CONTAINS_SCORE, NavigationMatchedField::Status));
    }

    None
}

fn compare_search_results(
    left: &NavigationSearchResult,
    right: &NavigationSearchResult,
) -> Ordering {
    left.rank
        .cmp(&right.rank)
        .then_with(|| left.label.to_lowercase().cmp(&right.label.to_lowercase()))
        .then_with(|| left.kind.to_lowercase().cmp(&right.kind.to_lowercase()))
        .then_with(|| left.node_id.cmp(&right.node_id))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "navigation lookup dispatches through runtime node-view trait and iterator APIs"
    )
)]
fn find_item<N: FlowNavigationNodeView>(nodes: &[N], target_id: &str) -> Option<NavigationItem> {
    nodes
        .iter()
        .filter_map(NavigationItem::from_node)
        .find(|item| item.id == target_id)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "floating-point finite validation is not available through a stable const API"
    )
)]
fn valid_viewport(viewport: FlowViewport) -> bool {
    viewport.width.is_finite()
        && viewport.height.is_finite()
        && viewport.width > MINIMAP_ORIGIN
        && viewport.height > MINIMAP_ORIGIN
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "floating-point finite validation is not available through a stable const API"
    )
)]
fn valid_zoom(zoom: f32) -> bool {
    zoom.is_finite() && zoom > MINIMAP_ORIGIN
}

const fn focus_transform(
    position: UiPoint,
    viewport: FlowViewport,
    zoom: f32,
) -> FlowViewTransform {
    let node_center_x = position.x + NODE_WIDTH / CENTER_DIVISOR;
    let node_center_y = position.y + NODE_HEIGHT / CENTER_DIVISOR;
    let pan_x = viewport.width / CENTER_DIVISOR - node_center_x * zoom;
    let pan_y = viewport.height / CENTER_DIVISOR - node_center_y * zoom;
    FlowViewTransform { zoom, pan_x, pan_y }
}

fn minimap_bounds(items: &[NavigationItem]) -> Result<FlowBoundingBox, NavigationDiagnostic> {
    let first = first_positioned_item(items)?;
    let first_position = first
        .position
        .ok_or(NavigationDiagnostic::GraphBoundsNotFinite)?;
    let mut bounds = FlowBoundingBox {
        min_x: first_position.x,
        min_y: first_position.y,
        max_x: first_position.x + NODE_WIDTH,
        max_y: first_position.y + NODE_HEIGHT,
    };

    for item in items {
        let position = finite_position(item)?;
        bounds.min_x = bounds.min_x.min(position.x);
        bounds.min_y = bounds.min_y.min(position.y);
        bounds.max_x = bounds.max_x.max(position.x + NODE_WIDTH);
        bounds.max_y = bounds.max_y.max(position.y + NODE_HEIGHT);
    }

    if bounds_are_finite(bounds) {
        return Ok(bounds);
    }

    Err(NavigationDiagnostic::GraphBoundsNotFinite)
}

fn first_positioned_item(
    items: &[NavigationItem],
) -> Result<&NavigationItem, NavigationDiagnostic> {
    items
        .iter()
        .find(|item| item.position.is_some())
        .ok_or(NavigationDiagnostic::GraphBoundsNotFinite)
}

fn finite_position(item: &NavigationItem) -> Result<UiPoint, NavigationDiagnostic> {
    let position = item
        .position
        .ok_or_else(|| NavigationDiagnostic::MissingPosition {
            node_id: item.id.clone(),
        })?;
    if position.x.is_finite() && position.y.is_finite() {
        return Ok(position);
    }

    Err(NavigationDiagnostic::NonFinitePosition {
        node_id: item.id.clone(),
    })
}

fn bounds_are_finite(bounds: FlowBoundingBox) -> bool {
    bounds.min_x.is_finite()
        && bounds.min_y.is_finite()
        && bounds.max_x.is_finite()
        && bounds.max_y.is_finite()
        && bounds.min_x <= bounds.max_x
        && bounds.min_y <= bounds.max_y
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "minimap scaling uses floating-point finite and min operations unavailable as stable const APIs"
    )
)]
fn minimap_scale(
    bounds: FlowBoundingBox,
    target: FlowViewport,
) -> Result<f32, NavigationDiagnostic> {
    let content_width = bounds.max_x - bounds.min_x;
    let content_height = bounds.max_y - bounds.min_y;
    if !content_width.is_finite() || !content_height.is_finite() {
        return Err(NavigationDiagnostic::GraphBoundsNotFinite);
    }
    if content_width <= MINIMAP_ORIGIN || content_height <= MINIMAP_ORIGIN {
        return Err(NavigationDiagnostic::GraphBoundsNotFinite);
    }
    if content_width > MAX_MINIMAP_GRAPH_SPAN_PX || content_height > MAX_MINIMAP_GRAPH_SPAN_PX {
        return Err(NavigationDiagnostic::GraphBoundsNotFinite);
    }

    let scale = (target.width / content_width).min(target.height / content_height);
    if scale.is_finite() && scale > MINIMAP_ORIGIN {
        return Ok(scale);
    }

    Err(NavigationDiagnostic::GraphBoundsNotFinite)
}

fn minimap_points(
    items: &[NavigationItem],
    bounds: FlowBoundingBox,
    scale: f32,
) -> Result<Vec<MinimapNodeProjection>, NavigationDiagnostic> {
    let mut points = Vec::with_capacity(items.len());
    for item in items {
        let position = finite_position(item)?;
        points.push(MinimapNodeProjection {
            node_id: item.id.clone(),
            x: (position.x - bounds.min_x) * scale,
            y: (position.y - bounds.min_y) * scale,
            status: item.status,
        });
    }
    Ok(points)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT_WIDTH: f32 = 800.0;
    const VIEWPORT_HEIGHT: f32 = 600.0;
    const MINIMAP_WIDTH: f32 = 160.0;
    const MINIMAP_HEIGHT: f32 = 120.0;
    const NODE_A_X: f32 = 10.0;
    const NODE_A_Y: f32 = 20.0;
    const NODE_B_X: f32 = 220.0;
    const NODE_B_Y: f32 = 90.0;
    const NODE_C_X: f32 = 440.0;
    const NODE_C_Y: f32 = 180.0;
    const EXPECTED_FOCUS_PAN_X: f32 = VIEWPORT_WIDTH / CENTER_DIVISOR
        - (NODE_B_X + NODE_WIDTH / CENTER_DIVISOR) * DEFAULT_NAVIGATION_ZOOM;
    const EXPECTED_FOCUS_PAN_Y: f32 = VIEWPORT_HEIGHT / CENTER_DIVISOR
        - (NODE_B_Y + NODE_HEIGHT / CENTER_DIVISOR) * DEFAULT_NAVIGATION_ZOOM;
    const FIRST_RESULT_INDEX: usize = 0;
    const SECOND_RESULT_INDEX: usize = 1;
    const THIRD_RESULT_INDEX: usize = 2;
    const EMPTY_RESULT_COUNT: usize = 0;
    const ERROR_RESULT_COUNT: usize = 1;
    const OVERSIZED_POSITION: f32 = f32::MAX;

    #[derive(Debug, Clone)]
    struct TestNode {
        id: &'static str,
        label: &'static str,
        kind: &'static str,
        status: Option<NodeNavigationStatus>,
        position: Option<UiPoint>,
    }

    impl TestNode {
        const fn new(
            id: &'static str,
            label: &'static str,
            kind: &'static str,
            status: Option<NodeNavigationStatus>,
            position: Option<UiPoint>,
        ) -> Self {
            Self {
                id,
                label,
                kind,
                status,
                position,
            }
        }
    }

    impl FlowNavigationNodeView for TestNode {
        fn navigation_id(&self) -> &str {
            self.id
        }

        fn navigation_label(&self) -> &str {
            self.label
        }

        fn navigation_kind(&self) -> &str {
            self.kind
        }

        fn navigation_status(&self) -> Option<NodeNavigationStatus> {
            self.status
        }

        fn navigation_position(&self) -> Option<UiPoint> {
            self.position
        }
    }

    fn viewport() -> FlowViewport {
        FlowViewport {
            width: VIEWPORT_WIDTH,
            height: VIEWPORT_HEIGHT,
        }
    }

    fn minimap_viewport() -> FlowViewport {
        FlowViewport {
            width: MINIMAP_WIDTH,
            height: MINIMAP_HEIGHT,
        }
    }

    fn positioned_node(
        id: &'static str,
        label: &'static str,
        kind: &'static str,
        status: NodeNavigationStatus,
        x: f32,
        y: f32,
    ) -> TestNode {
        TestNode::new(id, label, kind, Some(status), Some(UiPoint::new(x, y)))
    }

    fn sample_nodes() -> Vec<TestNode> {
        vec![
            positioned_node(
                "node-a",
                "Load customers",
                "Source",
                NodeNavigationStatus::Completed,
                NODE_A_X,
                NODE_A_Y,
            ),
            positioned_node(
                "node-b",
                "Filter active customers",
                "Filter",
                NodeNavigationStatus::Running,
                NODE_B_X,
                NODE_B_Y,
            ),
            positioned_node(
                "node-c",
                "Export active customers",
                "Sink",
                NodeNavigationStatus::Error,
                NODE_C_X,
                NODE_C_Y,
            ),
        ]
    }

    fn sample_edges() -> Vec<NavigationEdge> {
        vec![
            NavigationEdge::new("node-a", "node-b"),
            NavigationEdge::new("node-b", "node-c"),
        ]
    }

    #[test]
    fn search_ranks_name_type_and_status_matches_deterministically() {
        let mut nodes = sample_nodes();
        nodes.push(positioned_node(
            "node-aa",
            "Load accounts",
            "Source",
            NodeNavigationStatus::Completed,
            NODE_C_X,
            NODE_A_Y,
        ));

        let load_results = search_nodes(&nodes, "load", NavigationStatusFilter::Any);
        let filter_results = search_nodes(&nodes, "sink", NavigationStatusFilter::Any);
        let error_results = search_nodes(&nodes, "error", NavigationStatusFilter::Any);

        assert_eq!(load_results[FIRST_RESULT_INDEX].node_id, "node-aa");
        assert_eq!(load_results[SECOND_RESULT_INDEX].node_id, "node-a");
        assert_eq!(
            filter_results[FIRST_RESULT_INDEX].matched_field,
            NavigationMatchedField::Kind
        );
        assert_eq!(
            error_results[FIRST_RESULT_INDEX].matched_field,
            NavigationMatchedField::Status
        );
    }

    #[test]
    fn status_filter_returns_only_matching_nodes() {
        let results = search_nodes(
            &sample_nodes(),
            "customers",
            NavigationStatusFilter::Only(NodeNavigationStatus::Error),
        );

        assert_eq!(results.len(), ERROR_RESULT_COUNT);
        assert_eq!(results[FIRST_RESULT_INDEX].node_id, "node-c");
    }

    #[test]
    fn dependency_jump_and_selected_focus_plan_viewport_targets() {
        let upstream = plan_dependency_jump(DependencyJumpRequest {
            nodes: &sample_nodes(),
            edges: &sample_edges(),
            node_id: "node-b",
            direction: DependencyDirection::Upstream,
            filter: NavigationStatusFilter::Any,
            viewport: viewport(),
            zoom: default_navigation_zoom(),
        });
        let focus = plan_jump_to_node(
            &sample_nodes(),
            "node-b",
            NavigationStatusFilter::Any,
            viewport(),
            default_navigation_zoom(),
        );

        assert!(matches!(
            upstream,
            NavigationActionPlan::FocusNode { ref node_id, .. } if node_id == "node-a"
        ));
        assert!(matches!(
            focus,
            NavigationActionPlan::FocusNode { ref node_id, transform }
                if node_id == "node-b"
                    && transform.pan_x == EXPECTED_FOCUS_PAN_X
                    && transform.pan_y == EXPECTED_FOCUS_PAN_Y
        ));
    }

    #[test]
    fn minimap_projects_large_graph_to_target_bounds() {
        let projection = project_minimap(
            &sample_nodes(),
            minimap_viewport(),
            NavigationStatusFilter::Any,
        )
        .expect("valid minimap projection should succeed");

        assert_eq!(projection.nodes.len(), sample_nodes().len());
        assert_eq!(projection.nodes[FIRST_RESULT_INDEX].node_id, "node-a");
        assert!(projection.nodes[THIRD_RESULT_INDEX].x <= MINIMAP_WIDTH);
        assert!(projection.nodes[THIRD_RESULT_INDEX].y <= MINIMAP_HEIGHT);
        assert!(projection.bounds.is_some());
    }

    #[test]
    fn deleted_nodes_empty_graph_and_filtered_targets_fail_closed() {
        let missing = plan_jump_to_node(
            &sample_nodes(),
            "missing-node",
            NavigationStatusFilter::Any,
            viewport(),
            default_navigation_zoom(),
        );
        let hidden = plan_jump_to_node(
            &sample_nodes(),
            "node-b",
            NavigationStatusFilter::Only(NodeNavigationStatus::Error),
            viewport(),
            default_navigation_zoom(),
        );
        let empty = search_nodes(&Vec::<TestNode>::new(), "node", NavigationStatusFilter::Any);

        assert!(matches!(
            missing,
            NavigationActionPlan::NoOp {
                diagnostic: NavigationDiagnostic::MissingTarget { .. }
            }
        ));
        assert!(matches!(
            hidden,
            NavigationActionPlan::NoOp {
                diagnostic: NavigationDiagnostic::HiddenByFilter { .. }
            }
        ));
        assert_eq!(empty.len(), EMPTY_RESULT_COUNT);
    }

    #[test]
    fn invalid_viewport_missing_diagnostics_and_missing_position_fail_closed() {
        let missing_diagnostic = TestNode::new(
            "node-unknown",
            "Unknown status",
            "Transform",
            None,
            Some(UiPoint::new(NODE_A_X, NODE_A_Y)),
        );
        let unpositioned = TestNode::new(
            "node-unpositioned",
            "Unpositioned",
            "Transform",
            Some(NodeNavigationStatus::Idle),
            None,
        );
        let invalid_viewport = FlowViewport {
            width: MINIMAP_ORIGIN,
            height: VIEWPORT_HEIGHT,
        };

        let unknown_results = search_nodes(
            &[missing_diagnostic],
            "unknown",
            NavigationStatusFilter::Only(NodeNavigationStatus::Unknown),
        );
        let missing_position = plan_jump_to_node(
            &[unpositioned],
            "node-unpositioned",
            NavigationStatusFilter::Any,
            viewport(),
            default_navigation_zoom(),
        );
        let invalid = plan_jump_to_node(
            &sample_nodes(),
            "node-a",
            NavigationStatusFilter::Any,
            invalid_viewport,
            default_navigation_zoom(),
        );

        assert_eq!(unknown_results.len(), ERROR_RESULT_COUNT);
        assert!(matches!(
            missing_position,
            NavigationActionPlan::NoOp {
                diagnostic: NavigationDiagnostic::MissingPosition { .. }
            }
        ));
        assert_eq!(
            invalid,
            NavigationActionPlan::NoOp {
                diagnostic: NavigationDiagnostic::InvalidViewport,
            },
        );
    }

    #[test]
    fn oversized_or_non_finite_graph_bounds_fail_closed() {
        let oversized = vec![
            positioned_node(
                "node-small",
                "Small",
                "Source",
                NodeNavigationStatus::Idle,
                NODE_A_X,
                NODE_A_Y,
            ),
            positioned_node(
                "node-huge",
                "Huge",
                "Sink",
                NodeNavigationStatus::Idle,
                OVERSIZED_POSITION,
                NODE_B_Y,
            ),
        ];
        let non_finite = vec![TestNode::new(
            "node-infinite",
            "Infinite",
            "Transform",
            Some(NodeNavigationStatus::Idle),
            Some(UiPoint::new(f32::INFINITY, NODE_A_Y)),
        )];

        let oversized_error =
            project_minimap(&oversized, minimap_viewport(), NavigationStatusFilter::Any)
                .expect_err("oversized graph bounds should fail closed");
        let non_finite_jump = plan_jump_to_node(
            &non_finite,
            "node-infinite",
            NavigationStatusFilter::Any,
            viewport(),
            default_navigation_zoom(),
        );

        assert_eq!(oversized_error, NavigationDiagnostic::GraphBoundsNotFinite);
        assert!(matches!(
            non_finite_jump,
            NavigationActionPlan::NoOp {
                diagnostic: NavigationDiagnostic::NonFinitePosition { .. }
            }
        ));
    }
}
