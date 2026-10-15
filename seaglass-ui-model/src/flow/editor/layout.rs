//! Editor auto-layout core owned by the UI model.
//!
//! Functional core: converts explicit graph facts plus layout configuration into
//! deterministic placement decisions. Compatibility adapters in other crates own
//! graph-specific reads and writes.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

const DEFAULT_HORIZONTAL_SPACING_PX: f32 = 120.0;
const DEFAULT_VERTICAL_SPACING_PX: f32 = 60.0;
const DEFAULT_GRID_SIZE_PX: f32 = 0.0;
const DEFAULT_NODE_WIDTH_PX: f32 = 200.0;
const DEFAULT_NODE_HEIGHT_PX: f32 = 120.0;
const DEFAULT_MAX_LAYOUT_NODE_COUNT: usize = 10_000;
const MIN_POSITIVE_LAYOUT_VALUE_PX: f32 = 0.0;
const MIN_LAYOUT_NODE_COUNT: usize = 1;
const MIN_GRID_SIZE_PX: f32 = 0.0;
const SOURCE_IN_DEGREE: usize = 0;
const FIRST_RANK_INDEX: usize = 0;
const DEFAULT_ORDER_INDEX: usize = 0;
const INITIAL_COMPONENT_BASE_PX: f32 = 0.0;
const UNCONNECTED_BARYCENTER: f64 = 0.0;
const H_SPACING_FIELD: &str = "h_spacing";
const V_SPACING_FIELD: &str = "v_spacing";
const NODE_WIDTH_FIELD: &str = "node_width";
const NODE_HEIGHT_FIELD: &str = "node_height";
const SOURCE_ENDPOINT: &str = "source";
const TARGET_ENDPOINT: &str = "target";

/// Layout flow direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutDirection {
    /// Sources on the left, sinks on the right.
    LeftToRight,
    /// Sources on top, sinks on the bottom.
    TopToBottom,
}

/// Sentinel position that marks a node as "unpositioned" for partial layout.
pub const UNPOSITIONED: (f32, f32) = (f32::MIN, f32::MIN);

/// Configuration for the editor auto-layout algorithm.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConfig {
    /// Flow direction.
    pub direction: LayoutDirection,
    /// Minimum horizontal gap between node columns in pixels.
    pub h_spacing: f32,
    /// Minimum vertical gap between node rows in pixels.
    pub v_spacing: f32,
    /// Snap grid cell size in pixels. `0.0` means no snapping.
    pub grid_size: f32,
    /// Estimated node width in pixels for spacing calculations.
    pub node_width: f32,
    /// Estimated node height in pixels for spacing calculations.
    pub node_height: f32,
    /// If true, skip nodes that already have a non-sentinel position.
    pub partial: bool,
    /// Maximum supported graph size for one layout plan.
    pub max_nodes: usize,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            direction: LayoutDirection::LeftToRight,
            h_spacing: DEFAULT_HORIZONTAL_SPACING_PX,
            v_spacing: DEFAULT_VERTICAL_SPACING_PX,
            grid_size: DEFAULT_GRID_SIZE_PX,
            node_width: DEFAULT_NODE_WIDTH_PX,
            node_height: DEFAULT_NODE_HEIGHT_PX,
            partial: false,
            max_nodes: DEFAULT_MAX_LAYOUT_NODE_COUNT,
        }
    }
}

/// Coordinate value for grid snapping.
#[derive(Debug, Clone, Copy)]
pub struct GridCoordinatePx(f32);

impl From<f32> for GridCoordinatePx {
    fn from(value_pixels: f32) -> Self {
        Self(value_pixels)
    }
}

/// Grid cell size for snapping.
#[derive(Debug, Clone, Copy)]
pub struct GridSizePx(f32);

impl From<f32> for GridSizePx {
    fn from(grid_cell_px: f32) -> Self {
        Self(grid_cell_px)
    }
}

/// Position fact or placement in editor world pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorLayoutPosition {
    /// Horizontal position in pixels.
    pub x_pixels: f32,
    /// Vertical position in pixels.
    pub y_pixels: f32,
}

impl EditorLayoutPosition {
    /// Create a position from pixel coordinates.
    pub const fn new(x_pixels: f32, y_pixels: f32) -> Self {
        Self { x_pixels, y_pixels }
    }

    /// Create the sentinel unpositioned value used by partial layout.
    pub const fn unpositioned() -> Self {
        Self::new(UNPOSITIONED.0, UNPOSITIONED.1)
    }

    /// Return this position as the legacy tuple shape.
    pub const fn as_tuple(self) -> (f32, f32) {
        (self.x_pixels, self.y_pixels)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "tuple floating-point equality uses PartialEq, which is not a stable const trait"
        )
    )]
    fn is_unpositioned(self) -> bool {
        self.as_tuple() == UNPOSITIONED
    }

    fn is_finite(self) -> bool {
        self.x_pixels.is_finite() && self.y_pixels.is_finite()
    }
}

/// One node available to the editor layout core.
#[derive(Debug, Clone, PartialEq)]
pub struct EditorLayoutNodeFact {
    node_id: String,
    position: Option<EditorLayoutPosition>,
}

impl EditorLayoutNodeFact {
    /// Create a node fact.
    pub fn new(node_id: impl Into<String>, position: Option<EditorLayoutPosition>) -> Self {
        Self {
            node_id: node_id.into(),
            position,
        }
    }

    /// Stable node identifier consumed by graph and placement decisions.
    pub fn node_id(&self) -> &str {
        &self.node_id
    }

    /// Current node position when the adapter can supply one.
    pub fn position(&self) -> Option<EditorLayoutPosition> {
        self.position
    }
}

/// Directed edge fact between two editor layout nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorLayoutEdgeFact {
    source_node_id: String,
    target_node_id: String,
}

impl EditorLayoutEdgeFact {
    /// Create an edge fact from source node to target node.
    pub fn new(source_node_id: impl Into<String>, target_node_id: impl Into<String>) -> Self {
        Self {
            source_node_id: source_node_id.into(),
            target_node_id: target_node_id.into(),
        }
    }

    /// Source node identifier.
    pub fn source_node_id(&self) -> &str {
        &self.source_node_id
    }

    /// Target node identifier.
    pub fn target_node_id(&self) -> &str {
        &self.target_node_id
    }
}

/// Complete graph facts required by editor layout.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditorLayoutGraphFacts {
    nodes: Vec<EditorLayoutNodeFact>,
    edges: Vec<EditorLayoutEdgeFact>,
}

impl EditorLayoutGraphFacts {
    /// Create graph facts from node and edge facts.
    pub fn new(nodes: Vec<EditorLayoutNodeFact>, edges: Vec<EditorLayoutEdgeFact>) -> Self {
        Self { nodes, edges }
    }

    /// Node facts supplied to the layout core.
    pub fn nodes(&self) -> &[EditorLayoutNodeFact] {
        &self.nodes
    }

    /// Edge facts supplied to the layout core.
    pub fn edges(&self) -> &[EditorLayoutEdgeFact] {
        &self.edges
    }
}

/// Placement decision for one non-pinned node.
#[derive(Debug, Clone, PartialEq)]
pub struct EditorLayoutPlacement {
    node_id: String,
    position: EditorLayoutPosition,
}

impl EditorLayoutPlacement {
    /// Create a placement decision.
    pub fn new(node_id: impl Into<String>, position: EditorLayoutPosition) -> Self {
        Self {
            node_id: node_id.into(),
            position,
        }
    }

    /// Node receiving this placement.
    pub fn node_id(&self) -> &str {
        &self.node_id
    }

    /// Position assigned by the layout core.
    pub fn position(&self) -> EditorLayoutPosition {
        self.position
    }
}

/// Explicit editor layout failure with ownership context in each diagnostic.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EditorLayoutError {
    /// Spacing or node-size configuration is invalid.
    #[error("spacing config owner rejected {field}: {value} must be finite and positive")]
    InvalidPositiveSpacing { field: &'static str, value: f32 },
    /// Grid snapping configuration is invalid.
    #[error("snapping adapter owner rejected grid_size: {value} must be finite and non-negative")]
    InvalidGridSize { value: f32 },
    /// A node fact has no stable identifier.
    #[error("graph fact owner rejected empty node id")]
    EmptyNodeId,
    /// Graph facts contain the same node more than once.
    #[error("graph fact owner rejected duplicate node id `{node_id}`")]
    DuplicateNodeId { node_id: String },
    /// An edge references a node that was not supplied as a node fact.
    #[error(
        "graph fact owner rejected edge {edge_index}: {endpoint} endpoint `{node_id}` is not in node facts"
    )]
    UnknownEdgeEndpoint {
        edge_index: usize,
        endpoint: &'static str,
        node_id: String,
    },
    /// Directed graph facts contain a cycle that cannot be ranked.
    #[error("layout algorithm owner rejected graph facts: cycle detected in editor layout graph")]
    CycleDetected,
    /// Partial layout was requested but a node lacks a current position fact.
    #[error("placement owner rejected missing position for partially pinned node `{node_id}`")]
    MissingPosition { node_id: String },
    /// A supplied position cannot be used for deterministic placement.
    #[error(
        "placement owner rejected non-finite position for node `{node_id}`: ({x_pixels}, {y_pixels})"
    )]
    NonFinitePosition {
        node_id: String,
        x_pixels: f32,
        y_pixels: f32,
    },
    /// Graph facts exceed the configured bounded layout size.
    #[error(
        "graph fact owner rejected {node_count} nodes: max supported layout nodes is {max_node_count}"
    )]
    UnsupportedGraphSize {
        node_count: usize,
        max_node_count: usize,
    },
    /// A compatibility adapter tried to write a placement to an unknown node.
    #[error("compatibility adapter owner rejected placement for unknown node `{node_id}`")]
    CompatibilityAdapterMissingNode { node_id: String },
}

#[derive(Debug)]
struct LayoutGraph {
    successors: HashMap<String, Vec<String>>,
    predecessors: HashMap<String, Vec<String>>,
    in_degree: HashMap<String, usize>,
}

#[derive(Debug, Clone, Copy)]
struct LayoutSteps {
    rank_step_pixels: f32,
    cross_step_pixels: f32,
}

struct LayoutInputs<'a> {
    config: &'a LayoutConfig,
    pinned: &'a HashSet<String>,
    ranks: &'a HashMap<String, usize>,
    rank_buckets: &'a [Vec<String>],
    successors: &'a HashMap<String, Vec<String>>,
}

struct ComponentLayoutInput<'a> {
    component: &'a [String],
    config: &'a LayoutConfig,
    pinned: &'a HashSet<String>,
    ranks: &'a HashMap<String, usize>,
    rank_buckets: &'a [Vec<String>],
    steps: LayoutSteps,
    component_base_px: f32,
}

struct NodePlacement {
    rank_index: usize,
    order_in_rank_index: usize,
    steps: LayoutSteps,
    component_base_px: f32,
}

/// Snap a coordinate to the nearest grid boundary.
pub fn snap_to_grid(
    value_pixels: impl Into<GridCoordinatePx>,
    grid_cell_px: impl Into<GridSizePx>,
) -> f32 {
    let value_pixels = value_pixels.into().0;
    let grid_cell_px = grid_cell_px.into().0;

    if grid_cell_px <= MIN_GRID_SIZE_PX {
        return value_pixels;
    }
    (value_pixels / grid_cell_px).round() * grid_cell_px
}

/// Compute editor layout placements from explicit graph facts.
pub fn compute_editor_layout(
    facts: &EditorLayoutGraphFacts,
    config: &LayoutConfig,
) -> Result<Vec<EditorLayoutPlacement>, EditorLayoutError> {
    validate_layout_config(config)?;
    let node_ids = validate_graph_facts(facts, config)?;
    if node_ids.is_empty() {
        return Ok(Vec::new());
    }

    let pinned = collect_pinned_nodes(facts, config.partial)?;
    let layout_graph = build_layout_graph(facts, &node_ids);
    let ranks = assign_ranks(&node_ids, &layout_graph)?;
    let mut rank_buckets = build_rank_buckets(&ranks);
    reorder_rank_buckets(&mut rank_buckets, &layout_graph);

    Ok(layout_components(
        &node_ids,
        LayoutInputs {
            config,
            pinned: &pinned,
            ranks: &ranks,
            rank_buckets: &rank_buckets,
            successors: &layout_graph.successors,
        },
    ))
}

fn validate_layout_config(config: &LayoutConfig) -> Result<(), EditorLayoutError> {
    validate_positive_spacing(H_SPACING_FIELD, config.h_spacing)?;
    validate_positive_spacing(V_SPACING_FIELD, config.v_spacing)?;
    validate_positive_spacing(NODE_WIDTH_FIELD, config.node_width)?;
    validate_positive_spacing(NODE_HEIGHT_FIELD, config.node_height)?;
    if !config.grid_size.is_finite() || config.grid_size < MIN_GRID_SIZE_PX {
        return Err(EditorLayoutError::InvalidGridSize {
            value: config.grid_size,
        });
    }
    if config.max_nodes < MIN_LAYOUT_NODE_COUNT {
        return Err(EditorLayoutError::UnsupportedGraphSize {
            node_count: MIN_LAYOUT_NODE_COUNT,
            max_node_count: config.max_nodes,
        });
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "floating-point finite validation is not available through a stable const API"
    )
)]
fn validate_positive_spacing(field: &'static str, value: f32) -> Result<(), EditorLayoutError> {
    if value.is_finite() && value > MIN_POSITIVE_LAYOUT_VALUE_PX {
        return Ok(());
    }
    Err(EditorLayoutError::InvalidPositiveSpacing { field, value })
}

fn validate_graph_facts(
    facts: &EditorLayoutGraphFacts,
    config: &LayoutConfig,
) -> Result<Vec<String>, EditorLayoutError> {
    if facts.nodes().len() > config.max_nodes {
        return Err(EditorLayoutError::UnsupportedGraphSize {
            node_count: facts.nodes().len(),
            max_node_count: config.max_nodes,
        });
    }
    let mut node_ids = BTreeSet::new();
    for node in facts.nodes() {
        if node.node_id().is_empty() {
            return Err(EditorLayoutError::EmptyNodeId);
        }
        if !node_ids.insert(node.node_id()) {
            return Err(EditorLayoutError::DuplicateNodeId {
                node_id: node.node_id().to_string(),
            });
        }
        if let Some(position) = node.position() {
            validate_position(node.node_id(), position)?;
        }
    }

    for (edge_index, edge) in facts.edges().iter().enumerate() {
        validate_edge_endpoint(
            &node_ids,
            edge_index,
            SOURCE_ENDPOINT,
            edge.source_node_id(),
        )?;
        validate_edge_endpoint(
            &node_ids,
            edge_index,
            TARGET_ENDPOINT,
            edge.target_node_id(),
        )?;
    }

    Ok(node_ids.into_iter().map(str::to_string).collect())
}

fn validate_position(
    node_id: &str,
    position: EditorLayoutPosition,
) -> Result<(), EditorLayoutError> {
    if position.is_finite() {
        return Ok(());
    }
    Err(EditorLayoutError::NonFinitePosition {
        node_id: node_id.to_string(),
        x_pixels: position.x_pixels,
        y_pixels: position.y_pixels,
    })
}

fn validate_edge_endpoint(
    node_ids: &BTreeSet<&str>,
    edge_index: usize,
    endpoint: &'static str,
    node_id: &str,
) -> Result<(), EditorLayoutError> {
    if node_ids.contains(node_id) {
        return Ok(());
    }
    Err(EditorLayoutError::UnknownEdgeEndpoint {
        edge_index,
        endpoint,
        node_id: node_id.to_string(),
    })
}

fn collect_pinned_nodes(
    facts: &EditorLayoutGraphFacts,
    is_partial: bool,
) -> Result<HashSet<String>, EditorLayoutError> {
    let mut pinned = HashSet::new();
    if !is_partial {
        return Ok(pinned);
    }

    for node in facts.nodes() {
        let Some(position) = node.position() else {
            return Err(EditorLayoutError::MissingPosition {
                node_id: node.node_id().to_string(),
            });
        };
        if !position.is_unpositioned() {
            pinned.insert(node.node_id().to_string());
        }
    }
    Ok(pinned)
}

fn build_layout_graph(facts: &EditorLayoutGraphFacts, node_ids: &[String]) -> LayoutGraph {
    let mut successors = HashMap::new();
    let mut predecessors = HashMap::new();
    let mut in_degree = HashMap::new();

    for node_id in node_ids {
        in_degree.insert(node_id.clone(), SOURCE_IN_DEGREE);
    }

    for edge in facts.edges() {
        successors
            .entry(edge.source_node_id().to_string())
            .or_insert_with(Vec::new)
            .push(edge.target_node_id().to_string());
        predecessors
            .entry(edge.target_node_id().to_string())
            .or_insert_with(Vec::new)
            .push(edge.source_node_id().to_string());
        let target_degree = in_degree
            .entry(edge.target_node_id().to_string())
            .or_insert(SOURCE_IN_DEGREE);
        *target_degree = target_degree.saturating_add(1);
    }

    sort_adjacency(&mut successors);
    sort_adjacency(&mut predecessors);

    LayoutGraph {
        successors,
        predecessors,
        in_degree,
    }
}

fn sort_adjacency(adjacency: &mut HashMap<String, Vec<String>>) {
    for targets in adjacency.values_mut() {
        targets.sort();
    }
}

fn assign_ranks(
    node_ids: &[String],
    layout_graph: &LayoutGraph,
) -> Result<HashMap<String, usize>, EditorLayoutError> {
    let mut ranks = HashMap::new();
    let mut queue = initialize_rank_queue(node_ids, &layout_graph.in_degree, &mut ranks);
    let mut remaining_in_degree = layout_graph.in_degree.clone();
    let mut processed = HashSet::with_capacity(node_ids.len());

    while let Some(current) = queue.pop_front() {
        if !processed.insert(current.clone()) {
            continue;
        }
        let current_rank = ranks.get(&current).copied().unwrap_or(FIRST_RANK_INDEX);
        let Some(successors) = layout_graph.successors.get(&current) else {
            continue;
        };

        for successor in successors {
            update_rank(&mut ranks, successor, current_rank.saturating_add(1));
            let Some(degree) = remaining_in_degree.get_mut(successor) else {
                continue;
            };
            *degree = degree.saturating_sub(1);
            if *degree == SOURCE_IN_DEGREE {
                queue.push_back(successor.clone());
            }
        }
    }

    if processed.len() != node_ids.len() {
        return Err(EditorLayoutError::CycleDetected);
    }

    Ok(ranks)
}

fn initialize_rank_queue(
    node_ids: &[String],
    in_degree: &HashMap<String, usize>,
    ranks: &mut HashMap<String, usize>,
) -> VecDeque<String> {
    let mut queue = VecDeque::new();

    for node_id in node_ids {
        if in_degree.get(node_id).copied().unwrap_or(SOURCE_IN_DEGREE) == SOURCE_IN_DEGREE {
            queue.push_back(node_id.clone());
            ranks.insert(node_id.clone(), FIRST_RANK_INDEX);
        }
    }

    queue
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "rank updates insert owned node identifiers through runtime hash-map APIs"
    )
)]
fn update_rank(ranks: &mut HashMap<String, usize>, node_id: &str, rank: usize) {
    let existing = ranks.entry(node_id.to_string()).or_insert(FIRST_RANK_INDEX);
    if rank > *existing {
        *existing = rank;
    }
}

fn build_rank_buckets(ranks: &HashMap<String, usize>) -> Vec<Vec<String>> {
    let max_rank = ranks.values().copied().max().unwrap_or(FIRST_RANK_INDEX);
    let bucket_count = max_rank.saturating_add(1);
    let mut rank_buckets = vec![Vec::new(); bucket_count];

    for (node_id, rank) in ranks {
        rank_buckets[*rank].push(node_id.clone());
    }

    for bucket in &mut rank_buckets {
        bucket.sort();
    }

    rank_buckets
}

fn reorder_rank_buckets(rank_buckets: &mut [Vec<String>], layout_graph: &LayoutGraph) {
    for rank_idx in 1..rank_buckets.len() {
        let previous_rank_idx = rank_idx.saturating_sub(1);
        let prev_order: HashMap<String, usize> = rank_buckets[previous_rank_idx]
            .iter()
            .enumerate()
            .map(|(idx, node_id)| (node_id.clone(), idx))
            .collect();

        let mut barycenters: Vec<(String, f64)> = rank_buckets[rank_idx]
            .iter()
            .map(|node_id| {
                (
                    node_id.clone(),
                    predecessor_barycenter(layout_graph, node_id, &prev_order),
                )
            })
            .collect();

        barycenters.sort_by(|left, right| left.1.partial_cmp(&right.1).unwrap_or(Ordering::Equal));
        rank_buckets[rank_idx] = barycenters
            .into_iter()
            .map(|(node_id, _barycenter)| node_id)
            .collect();
    }
}

fn predecessor_barycenter(
    layout_graph: &LayoutGraph,
    node_id: &str,
    prev_order: &HashMap<String, usize>,
) -> f64 {
    let Some(predecessors) = layout_graph.predecessors.get(node_id) else {
        return UNCONNECTED_BARYCENTER;
    };

    let mut predecessor_positions = Vec::with_capacity(predecessors.len());
    for predecessor in predecessors {
        if let Some(position) = prev_order.get(predecessor) {
            predecessor_positions.push(*position as f64);
        }
    }

    if predecessor_positions.is_empty() {
        return UNCONNECTED_BARYCENTER;
    }

    predecessor_positions.iter().sum::<f64>() / predecessor_positions.len() as f64
}

fn layout_components(node_ids: &[String], input: LayoutInputs<'_>) -> Vec<EditorLayoutPlacement> {
    let steps = axis_steps(input.config);
    let components = find_components(node_ids, input.successors);
    let mut placements = Vec::with_capacity(node_ids.len());
    let mut component_base_px = INITIAL_COMPONENT_BASE_PX;

    for component in &components {
        component_base_px = layout_component(
            &mut placements,
            ComponentLayoutInput {
                component,
                config: input.config,
                pinned: input.pinned,
                ranks: input.ranks,
                rank_buckets: input.rank_buckets,
                steps,
                component_base_px,
            },
        );
    }

    placements
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new layout directions must fail compilation until axis spacing semantics are defined"
    )
)]
const fn axis_steps(config: &LayoutConfig) -> LayoutSteps {
    match config.direction {
        LayoutDirection::LeftToRight => LayoutSteps {
            rank_step_pixels: config.node_width + config.h_spacing,
            cross_step_pixels: config.node_height + config.v_spacing,
        },
        LayoutDirection::TopToBottom => LayoutSteps {
            rank_step_pixels: config.node_height + config.v_spacing,
            cross_step_pixels: config.node_width + config.h_spacing,
        },
    }
}

fn layout_component(
    placements: &mut Vec<EditorLayoutPlacement>,
    input: ComponentLayoutInput<'_>,
) -> f32 {
    let mut max_cross_pixels = input.component_base_px;

    for node_id in input.component {
        if input.pinned.contains(node_id) {
            continue;
        }

        let rank = input
            .ranks
            .get(node_id)
            .copied()
            .unwrap_or(FIRST_RANK_INDEX);
        let order_in_rank = input.rank_buckets[rank]
            .iter()
            .position(|id| id == node_id)
            .unwrap_or(DEFAULT_ORDER_INDEX);
        let position = node_position(
            input.config,
            NodePlacement {
                rank_index: rank,
                order_in_rank_index: order_in_rank,
                steps: input.steps,
                component_base_px: input.component_base_px,
            },
        );
        let position = snap_position_if_needed(input.config, position);
        placements.push(EditorLayoutPlacement::new(node_id, position));

        let cross_pos_pixels = cross_position(input.config, position);
        max_cross_pixels = max_cross_pixels.max(cross_pos_pixels);
    }

    max_cross_pixels + input.steps.cross_step_pixels
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "index-to-pixel conversion is platform numeric work and new directions require explicit coordinate mapping"
    )
)]
fn node_position(config: &LayoutConfig, placement: NodePlacement) -> EditorLayoutPosition {
    let rank_axis_px = placement.rank_index as f32 * placement.steps.rank_step_pixels;
    let cross_axis_px = placement.order_in_rank_index as f32 * placement.steps.cross_step_pixels
        + placement.component_base_px;

    match config.direction {
        LayoutDirection::LeftToRight => EditorLayoutPosition::new(rank_axis_px, cross_axis_px),
        LayoutDirection::TopToBottom => EditorLayoutPosition::new(cross_axis_px, rank_axis_px),
    }
}

fn snap_position_if_needed(
    config: &LayoutConfig,
    position: EditorLayoutPosition,
) -> EditorLayoutPosition {
    if config.grid_size <= MIN_GRID_SIZE_PX {
        return position;
    }

    EditorLayoutPosition::new(
        snap_to_grid(position.x_pixels, config.grid_size),
        snap_to_grid(position.y_pixels, config.grid_size),
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new layout directions must fail compilation until cross-axis extent semantics are defined"
    )
)]
const fn cross_position(config: &LayoutConfig, position: EditorLayoutPosition) -> f32 {
    match config.direction {
        LayoutDirection::LeftToRight => position.y_pixels + config.node_height,
        LayoutDirection::TopToBottom => position.x_pixels + config.node_width,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::allocation_in_loop,
        reason = "each bounded disconnected component owns one output vector in the returned component collection"
    )
)]
fn find_components(
    node_ids: &[String],
    successors: &HashMap<String, Vec<String>>,
) -> Vec<Vec<String>> {
    let mut adjacency: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for node_id in node_ids {
        adjacency.entry(node_id.as_str()).or_default();
    }
    for (source, targets) in successors {
        for target in targets {
            adjacency
                .entry(source.as_str())
                .or_default()
                .insert(target.as_str());
            adjacency
                .entry(target.as_str())
                .or_default()
                .insert(source.as_str());
        }
    }

    let mut visited = BTreeSet::new();
    let mut components = Vec::with_capacity(node_ids.len());

    for node_id in node_ids {
        if visited.contains(node_id.as_str()) {
            continue;
        }

        let mut component = Vec::new();
        let mut frontier = VecDeque::new();
        frontier.push_back(node_id.as_str());
        while let Some(current) = frontier.pop_front() {
            if !visited.insert(current) {
                continue;
            }
            component.push(current.to_string());
            if let Some(neighbors) = adjacency.get(current) {
                for neighbor in neighbors {
                    if !visited.contains(neighbor) {
                        frontier.push_back(neighbor);
                    }
                }
            }
        }
        component.sort();
        components.push(component);
    }

    components.sort_by(|left, right| left.first().cmp(&right.first()));
    components
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE_ID: &str = "source";
    const MIDDLE_ID: &str = "middle";
    const TARGET_ID: &str = "target";
    const LEFT_SOURCE_ID: &str = "left_source";
    const RIGHT_SOURCE_ID: &str = "right_source";
    const ALPHA_TARGET_ID: &str = "alpha_target";
    const ZETA_TARGET_ID: &str = "zeta_target";
    const DUPLICATE_ID: &str = "duplicate";
    const MISSING_ID: &str = "missing";
    const PINNED_X: f32 = 500.0;
    const PINNED_Y: f32 = 700.0;
    const INVALID_SPACING_PX: f32 = -1.0;
    const INVALID_GRID_SIZE_PX: f32 = -1.0;
    const NON_FINITE_X_PX: f32 = f32::INFINITY;
    const EXPECTED_SECOND_RANK_X: f32 = DEFAULT_NODE_WIDTH_PX + DEFAULT_HORIZONTAL_SPACING_PX;
    const EXPECTED_THIRD_RANK_X: f32 = EXPECTED_SECOND_RANK_X + EXPECTED_SECOND_RANK_X;
    const EXPECTED_FIRST_CROSS_Y: f32 = 0.0;
    const EXPECTED_SECOND_CROSS_Y: f32 = DEFAULT_NODE_HEIGHT_PX + DEFAULT_VERTICAL_SPACING_PX;
    const GRID_SIZE_PX: f32 = 50.0;
    const UNSNAPPED_NODE_WIDTH_PX: f32 = 90.0;
    const UNSNAPPED_H_SPACING_PX: f32 = 35.0;
    const SNAPPED_SECOND_RANK_X: f32 = 150.0;
    const SINGLE_NODE_LIMIT: usize = 1;
    const EXPECTED_TWO_NODE_COUNT: usize = 2;

    fn positioned_node(node_id: &str) -> EditorLayoutNodeFact {
        EditorLayoutNodeFact::new(
            node_id,
            Some(EditorLayoutPosition::new(
                EXPECTED_FIRST_CROSS_Y,
                EXPECTED_FIRST_CROSS_Y,
            )),
        )
    }

    fn linear_facts() -> EditorLayoutGraphFacts {
        EditorLayoutGraphFacts::new(
            vec![
                positioned_node(TARGET_ID),
                positioned_node(SOURCE_ID),
                positioned_node(MIDDLE_ID),
            ],
            vec![
                EditorLayoutEdgeFact::new(SOURCE_ID, MIDDLE_ID),
                EditorLayoutEdgeFact::new(MIDDLE_ID, TARGET_ID),
            ],
        )
    }

    fn placement_for<'a>(
        placements: &'a [EditorLayoutPlacement],
        node_id: &str,
    ) -> &'a EditorLayoutPlacement {
        placements
            .iter()
            .find(|placement| placement.node_id() == node_id)
            .expect("layout placement should exist for node")
    }

    #[test]
    fn compute_editor_layout_orders_linear_graph_left_to_right() {
        let placements = compute_editor_layout(&linear_facts(), &LayoutConfig::default())
            .expect("linear facts should layout successfully");

        assert_eq!(
            placement_for(&placements, SOURCE_ID).position(),
            EditorLayoutPosition::new(EXPECTED_FIRST_CROSS_Y, EXPECTED_FIRST_CROSS_Y)
        );
        assert_eq!(
            placement_for(&placements, MIDDLE_ID).position(),
            EditorLayoutPosition::new(EXPECTED_SECOND_RANK_X, EXPECTED_FIRST_CROSS_Y)
        );
        assert_eq!(
            placement_for(&placements, TARGET_ID).position(),
            EditorLayoutPosition::new(EXPECTED_THIRD_RANK_X, EXPECTED_FIRST_CROSS_Y)
        );
    }

    #[test]
    fn compute_editor_layout_preserves_partial_pinned_nodes() {
        let facts = EditorLayoutGraphFacts::new(
            vec![
                EditorLayoutNodeFact::new(
                    SOURCE_ID,
                    Some(EditorLayoutPosition::new(PINNED_X, PINNED_Y)),
                ),
                EditorLayoutNodeFact::new(MIDDLE_ID, Some(EditorLayoutPosition::unpositioned())),
                EditorLayoutNodeFact::new(TARGET_ID, Some(EditorLayoutPosition::unpositioned())),
            ],
            vec![
                EditorLayoutEdgeFact::new(SOURCE_ID, MIDDLE_ID),
                EditorLayoutEdgeFact::new(MIDDLE_ID, TARGET_ID),
            ],
        );
        let config = LayoutConfig {
            partial: true,
            ..LayoutConfig::default()
        };

        let placements = compute_editor_layout(&facts, &config)
            .expect("partial facts with positions should layout successfully");

        assert!(placements
            .iter()
            .all(|placement| placement.node_id() != SOURCE_ID));
        assert!(placements
            .iter()
            .any(|placement| placement.node_id() == MIDDLE_ID));
        assert!(placements
            .iter()
            .any(|placement| placement.node_id() == TARGET_ID));
    }

    #[test]
    fn compute_editor_layout_returns_empty_plan_for_empty_graph() {
        let placements =
            compute_editor_layout(&EditorLayoutGraphFacts::default(), &LayoutConfig::default())
                .expect("empty graph is an explicit no-op");

        assert!(placements.is_empty());
    }

    #[test]
    fn compute_editor_layout_is_stable_for_disconnected_graph() {
        let first = EditorLayoutGraphFacts::new(
            vec![
                positioned_node(TARGET_ID),
                positioned_node(SOURCE_ID),
                positioned_node(MIDDLE_ID),
            ],
            Vec::new(),
        );
        let second = EditorLayoutGraphFacts::new(
            vec![
                positioned_node(MIDDLE_ID),
                positioned_node(TARGET_ID),
                positioned_node(SOURCE_ID),
            ],
            Vec::new(),
        );

        let first_placements = compute_editor_layout(&first, &LayoutConfig::default())
            .expect("first disconnected facts should layout successfully");
        let second_placements = compute_editor_layout(&second, &LayoutConfig::default())
            .expect("second disconnected facts should layout successfully");

        assert_eq!(first_placements, second_placements);
    }

    #[test]
    fn compute_editor_layout_reorders_rank_by_predecessor_barycenter() {
        let facts = EditorLayoutGraphFacts::new(
            vec![
                positioned_node(RIGHT_SOURCE_ID),
                positioned_node(LEFT_SOURCE_ID),
                positioned_node(ALPHA_TARGET_ID),
                positioned_node(ZETA_TARGET_ID),
            ],
            vec![
                EditorLayoutEdgeFact::new(LEFT_SOURCE_ID, ZETA_TARGET_ID),
                EditorLayoutEdgeFact::new(RIGHT_SOURCE_ID, ALPHA_TARGET_ID),
                EditorLayoutEdgeFact::new(LEFT_SOURCE_ID, ALPHA_TARGET_ID),
            ],
        );

        let placements = compute_editor_layout(&facts, &LayoutConfig::default())
            .expect("crossing-reduction facts should layout successfully");

        assert_eq!(
            placement_for(&placements, ZETA_TARGET_ID)
                .position()
                .y_pixels,
            EXPECTED_FIRST_CROSS_Y
        );
        assert_eq!(
            placement_for(&placements, ALPHA_TARGET_ID)
                .position()
                .y_pixels,
            EXPECTED_SECOND_CROSS_Y
        );
    }

    #[test]
    fn compute_editor_layout_snaps_to_grid_when_configured() {
        let config = LayoutConfig {
            grid_size: GRID_SIZE_PX,
            node_width: UNSNAPPED_NODE_WIDTH_PX,
            h_spacing: UNSNAPPED_H_SPACING_PX,
            ..LayoutConfig::default()
        };

        let placements = compute_editor_layout(&linear_facts(), &config)
            .expect("snapping config should layout successfully");

        assert_eq!(
            placement_for(&placements, MIDDLE_ID).position().x_pixels,
            SNAPPED_SECOND_RANK_X
        );
    }

    #[test]
    fn compute_editor_layout_rejects_invalid_grid_size() {
        let config = LayoutConfig {
            grid_size: INVALID_GRID_SIZE_PX,
            ..LayoutConfig::default()
        };

        let error = compute_editor_layout(&linear_facts(), &config)
            .expect_err("invalid grid size should fail closed");

        assert_eq!(
            error,
            EditorLayoutError::InvalidGridSize {
                value: INVALID_GRID_SIZE_PX,
            }
        );
        assert!(error.to_string().contains("snapping adapter owner"));
    }

    #[test]
    fn compute_editor_layout_rejects_invalid_spacing() {
        let config = LayoutConfig {
            h_spacing: INVALID_SPACING_PX,
            ..LayoutConfig::default()
        };

        let error = compute_editor_layout(&linear_facts(), &config)
            .expect_err("invalid spacing should fail closed");

        assert_eq!(
            error,
            EditorLayoutError::InvalidPositiveSpacing {
                field: H_SPACING_FIELD,
                value: INVALID_SPACING_PX,
            }
        );
        assert!(error.to_string().contains("spacing config owner"));
    }

    #[test]
    fn compute_editor_layout_rejects_missing_partial_position() {
        let facts = EditorLayoutGraphFacts::new(
            vec![EditorLayoutNodeFact::new(SOURCE_ID, None)],
            Vec::new(),
        );
        let config = LayoutConfig {
            partial: true,
            ..LayoutConfig::default()
        };

        let error = compute_editor_layout(&facts, &config)
            .expect_err("partial layout requires position facts");

        assert_eq!(
            error,
            EditorLayoutError::MissingPosition {
                node_id: SOURCE_ID.to_string(),
            }
        );
        assert!(error.to_string().contains("placement owner"));
    }

    #[test]
    fn compute_editor_layout_rejects_non_finite_position() {
        let facts = EditorLayoutGraphFacts::new(
            vec![EditorLayoutNodeFact::new(
                SOURCE_ID,
                Some(EditorLayoutPosition::new(
                    NON_FINITE_X_PX,
                    EXPECTED_FIRST_CROSS_Y,
                )),
            )],
            Vec::new(),
        );

        let error = compute_editor_layout(&facts, &LayoutConfig::default())
            .expect_err("non-finite positions should fail closed");

        assert_eq!(
            error,
            EditorLayoutError::NonFinitePosition {
                node_id: SOURCE_ID.to_string(),
                x_pixels: NON_FINITE_X_PX,
                y_pixels: EXPECTED_FIRST_CROSS_Y,
            }
        );
    }

    #[test]
    fn compute_editor_layout_rejects_cycle() {
        let facts = EditorLayoutGraphFacts::new(
            vec![positioned_node(SOURCE_ID), positioned_node(TARGET_ID)],
            vec![
                EditorLayoutEdgeFact::new(SOURCE_ID, TARGET_ID),
                EditorLayoutEdgeFact::new(TARGET_ID, SOURCE_ID),
            ],
        );

        let error = compute_editor_layout(&facts, &LayoutConfig::default())
            .expect_err("cyclic graph facts should fail closed");

        assert_eq!(error, EditorLayoutError::CycleDetected);
        assert!(error.to_string().contains("layout algorithm owner"));
    }

    #[test]
    fn compute_editor_layout_rejects_unknown_edge_endpoint() {
        let facts = EditorLayoutGraphFacts::new(
            vec![positioned_node(SOURCE_ID)],
            vec![EditorLayoutEdgeFact::new(SOURCE_ID, MISSING_ID)],
        );

        let error = compute_editor_layout(&facts, &LayoutConfig::default())
            .expect_err("edge endpoints must be declared node facts");

        assert_eq!(
            error,
            EditorLayoutError::UnknownEdgeEndpoint {
                edge_index: DEFAULT_ORDER_INDEX,
                endpoint: TARGET_ENDPOINT,
                node_id: MISSING_ID.to_string(),
            }
        );
        assert!(error.to_string().contains("graph fact owner"));
    }

    #[test]
    fn compute_editor_layout_rejects_graph_size_above_configured_bound() {
        let facts = EditorLayoutGraphFacts::new(
            vec![positioned_node(SOURCE_ID), positioned_node(TARGET_ID)],
            Vec::new(),
        );
        let config = LayoutConfig {
            max_nodes: SINGLE_NODE_LIMIT,
            ..LayoutConfig::default()
        };

        let error =
            compute_editor_layout(&facts, &config).expect_err("oversized graph should fail closed");

        assert_eq!(
            error,
            EditorLayoutError::UnsupportedGraphSize {
                node_count: EXPECTED_TWO_NODE_COUNT,
                max_node_count: SINGLE_NODE_LIMIT,
            }
        );
    }

    #[test]
    fn compute_editor_layout_rejects_duplicate_node_facts() {
        let facts = EditorLayoutGraphFacts::new(
            vec![positioned_node(DUPLICATE_ID), positioned_node(DUPLICATE_ID)],
            Vec::new(),
        );

        let error = compute_editor_layout(&facts, &LayoutConfig::default())
            .expect_err("duplicate node facts should fail closed");

        assert_eq!(
            error,
            EditorLayoutError::DuplicateNodeId {
                node_id: DUPLICATE_ID.to_string(),
            }
        );
    }
}
