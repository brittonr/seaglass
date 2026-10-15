//! Type definitions and conversions for the flow view module.
//!
//! Functional core: pure data types and conversion functions.

/// A convenient 2D point in UI/world coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiPoint {
    pub x: f32,
    pub y: f32,
}

impl UiPoint {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// A type alias to clarify that we use `SerPoint` whenever
/// we need a serializable representation of a 2D point.
pub type Point = SerPoint;

/// Compatibility alias for legacy callers that still carry petgraph node indices.
///
/// New reusable flow APIs should prefer [`NodeOrdinal`] so public UI-model facts
/// stay independent of graph implementation crates.
pub type GraphNodeIndex = petgraph::stable_graph::NodeIndex;

/// Seaglass-owned zero-based ordinal for a visible node in a rendered flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct NodeOrdinal {
    raw: u32,
}

impl NodeOrdinal {
    pub const fn new(raw: u32) -> Self {
        Self { raw }
    }

    pub const fn as_u32(self) -> u32 {
        self.raw
    }

    pub(crate) fn as_usize(self) -> Option<usize> {
        usize::try_from(self.raw).ok()
    }
}

/// The side of a flow node port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PortKind {
    Input,
    Output,
}

impl PortKind {
    pub const fn from_is_output(is_output: bool) -> Self {
        if is_output {
            Self::Output
        } else {
            Self::Input
        }
    }

    pub fn is_output(self) -> bool {
        matches!(self, Self::Output)
    }
}

/// Stable reference to a visible node port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct PortRef {
    node: NodeOrdinal,
    kind: PortKind,
}

impl PortRef {
    pub const fn new(node: NodeOrdinal, kind: PortKind) -> Self {
        Self { node, kind }
    }

    pub const fn from_output_flag(node: NodeOrdinal, is_output: bool) -> Self {
        Self::new(node, PortKind::from_is_output(is_output))
    }

    pub const fn node(self) -> NodeOrdinal {
        self.node
    }

    pub const fn kind(self) -> PortKind {
        self.kind
    }

    pub fn is_output(self) -> bool {
        self.kind.is_output()
    }
}

/// Active stable port connection state.
pub type PendingPort = Option<PortRef>;

/// Semantic role of a flow node port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FlowPortRole {
    /// Primary data input for a node.
    PrimaryInput,
    /// Join/secondary data input for a node.
    JoinInput,
    /// Matched/primary data output from a node.
    MatchedOutput,
    /// Unmatched ConditionalSplit output from a node.
    UnmatchedOutput,
}

impl FlowPortRole {
    /// Whether this role is an output endpoint in the rendered graph.
    pub const fn is_output(self) -> bool {
        matches!(self, Self::MatchedOutput | Self::UnmatchedOutput)
    }

    /// Whether this role is an input endpoint in the rendered graph.
    pub const fn is_input(self) -> bool {
        !self.is_output()
    }

    /// Compatibility direction for older ordinal port hit-testing.
    pub const fn port_kind(self) -> PortKind {
        if self.is_output() {
            PortKind::Output
        } else {
            PortKind::Input
        }
    }
}

/// Typed endpoint fact carried from rendered ports into command-relevant flow logic.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct FlowEndpoint {
    node_id: String,
    role: FlowPortRole,
}

impl FlowEndpoint {
    /// Create a typed endpoint fact.
    pub fn new(node_id: impl Into<String>, role: FlowPortRole) -> Self {
        Self {
            node_id: node_id.into(),
            role,
        }
    }

    /// Node ID for the endpoint.
    pub fn node_id(&self) -> &str {
        &self.node_id
    }

    /// Semantic port role.
    pub const fn role(&self) -> FlowPortRole {
        self.role
    }
}

/// Supported command payload represented by a typed connection intent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlowConnectionIntent {
    /// Source output should become the target primary input.
    PrimaryInput {
        source_node_id: String,
        source_role: FlowPortRole,
        target_node_id: String,
    },
    /// Source output should become the target join input.
    JoinInput {
        source_node_id: String,
        source_role: FlowPortRole,
        target_node_id: String,
    },
}

/// Current command payload shape derived from typed connection intents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlowConnectionCommandPayload {
    /// Current primary-input command path for matched outputs.
    StandardPrimary { from_id: String, to_id: String },
    /// Current primary-input command path for unmatched ConditionalSplit outputs.
    UnmatchedPrimary { from_id: String, to_id: String },
    /// Join-input command path for matched outputs.
    StandardJoin { from_id: String, to_id: String },
    /// Join-input command path for unmatched ConditionalSplit outputs.
    UnmatchedJoin { from_id: String, to_id: String },
}

/// Fail-closed conversion errors for typed endpoints.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FlowConnectionIntentError {
    /// A clicked or pending endpoint carried no node ID.
    #[error("flow endpoint node ID is empty")]
    EmptyNodeId,
    /// Both endpoints point in the same direction, so no command can be derived.
    #[error(
        "flow endpoint roles are not connectable: source={source_role:?}, target={target_role:?}"
    )]
    UnsupportedEndpointRoles {
        source_role: FlowPortRole,
        target_role: FlowPortRole,
    },
    /// A compatibility value used an old or malformed string convention.
    #[error("malformed compatibility endpoint value: {value}")]
    MalformedCompatibilityValue { value: String },
    /// A compatibility port-kind value is not a known semantic role.
    #[error("invalid compatibility port kind: {value}")]
    InvalidPortKind { value: String },
}

fn validate_endpoint(endpoint: &FlowEndpoint) -> Result<(), FlowConnectionIntentError> {
    if endpoint.node_id().is_empty() {
        return Err(FlowConnectionIntentError::EmptyNodeId);
    }

    Ok(())
}

/// Determine the typed command intent for two clicked endpoints.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new port roles must fail compilation until connection intent semantics are defined"
    )
)]
pub fn flow_connection_intent(
    source: &FlowEndpoint,
    target: &FlowEndpoint,
) -> Result<FlowConnectionIntent, FlowConnectionIntentError> {
    validate_endpoint(source)?;
    validate_endpoint(target)?;

    if !source.role().is_output() || !target.role().is_input() {
        return Err(FlowConnectionIntentError::UnsupportedEndpointRoles {
            source_role: source.role(),
            target_role: target.role(),
        });
    }

    match target.role() {
        FlowPortRole::PrimaryInput => Ok(FlowConnectionIntent::PrimaryInput {
            source_node_id: source.node_id().to_string(),
            source_role: source.role(),
            target_node_id: target.node_id().to_string(),
        }),
        FlowPortRole::JoinInput => Ok(FlowConnectionIntent::JoinInput {
            source_node_id: source.node_id().to_string(),
            source_role: source.role(),
            target_node_id: target.node_id().to_string(),
        }),
        FlowPortRole::MatchedOutput | FlowPortRole::UnmatchedOutput => {
            Err(FlowConnectionIntentError::UnsupportedEndpointRoles {
                source_role: source.role(),
                target_role: target.role(),
            })
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "invalid compatibility roles preserve owned input text in diagnostics"
    )
)]
fn compatibility_role(value: &str) -> Result<FlowPortRole, FlowConnectionIntentError> {
    match value {
        "primary-input" => Ok(FlowPortRole::PrimaryInput),
        "join-input" => Ok(FlowPortRole::JoinInput),
        "matched-output" => Ok(FlowPortRole::MatchedOutput),
        "unmatched-output" => Ok(FlowPortRole::UnmatchedOutput),
        _ => Err(FlowConnectionIntentError::InvalidPortKind {
            value: value.to_string(),
        }),
    }
}

/// Convert compatibility string facts into a typed endpoint.
///
/// This rejects old `unmatched:<node-id>` node ID conventions so port meaning
/// stays in the typed role field.
pub fn endpoint_from_compatibility_value(
    node_id: &str,
    port_kind: &str,
) -> Result<FlowEndpoint, FlowConnectionIntentError> {
    if node_id.starts_with("unmatched:") {
        return Err(FlowConnectionIntentError::MalformedCompatibilityValue {
            value: node_id.to_string(),
        });
    }

    let endpoint = FlowEndpoint::new(node_id, compatibility_role(port_kind)?);
    validate_endpoint(&endpoint)?;
    Ok(endpoint)
}

/// Convert a typed intent into the current command payload family.
pub fn command_payload_for_intent(intent: &FlowConnectionIntent) -> FlowConnectionCommandPayload {
    match intent {
        FlowConnectionIntent::PrimaryInput {
            source_node_id,
            source_role,
            target_node_id,
        } => {
            if *source_role == FlowPortRole::UnmatchedOutput {
                return FlowConnectionCommandPayload::UnmatchedPrimary {
                    from_id: source_node_id.clone(),
                    to_id: target_node_id.clone(),
                };
            }

            FlowConnectionCommandPayload::StandardPrimary {
                from_id: source_node_id.clone(),
                to_id: target_node_id.clone(),
            }
        }
        FlowConnectionIntent::JoinInput {
            source_node_id,
            source_role,
            target_node_id,
        } => {
            if *source_role == FlowPortRole::UnmatchedOutput {
                return FlowConnectionCommandPayload::UnmatchedJoin {
                    from_id: source_node_id.clone(),
                    to_id: target_node_id.clone(),
                };
            }

            FlowConnectionCommandPayload::StandardJoin {
                from_id: source_node_id.clone(),
                to_id: target_node_id.clone(),
            }
        }
    }
}

#[cfg(test)]
mod typed_endpoint_tests {
    use super::*;

    const SOURCE_ID: &str = "source";
    const TARGET_ID: &str = "target";
    const EMPTY_ID: &str = "";
    const LEGACY_UNMATCHED_ID: &str = "unmatched:source";
    const PRIMARY_INPUT_KIND: &str = "primary-input";
    const MATCHED_OUTPUT_KIND: &str = "matched-output";
    const INVALID_KIND: &str = "side-output";

    fn endpoint(node_id: &str, role: FlowPortRole) -> FlowEndpoint {
        FlowEndpoint::new(node_id, role)
    }

    #[test]
    fn matched_output_to_primary_input_creates_primary_intent() {
        let source = endpoint(SOURCE_ID, FlowPortRole::MatchedOutput);
        let target = endpoint(TARGET_ID, FlowPortRole::PrimaryInput);

        let intent = flow_connection_intent(&source, &target);

        assert_eq!(
            intent,
            Ok(FlowConnectionIntent::PrimaryInput {
                source_node_id: SOURCE_ID.to_string(),
                source_role: FlowPortRole::MatchedOutput,
                target_node_id: TARGET_ID.to_string(),
            })
        );
    }

    #[test]
    fn unmatched_output_to_primary_input_creates_unmatched_primary_payload() {
        let source = endpoint(SOURCE_ID, FlowPortRole::UnmatchedOutput);
        let target = endpoint(TARGET_ID, FlowPortRole::PrimaryInput);

        let intent = flow_connection_intent(&source, &target);

        assert_eq!(
            intent.as_ref().map(command_payload_for_intent),
            Ok(FlowConnectionCommandPayload::UnmatchedPrimary {
                from_id: SOURCE_ID.to_string(),
                to_id: TARGET_ID.to_string(),
            })
        );
    }

    #[test]
    fn matched_output_to_join_input_creates_standard_join_payload() {
        let source = endpoint(SOURCE_ID, FlowPortRole::MatchedOutput);
        let target = endpoint(TARGET_ID, FlowPortRole::JoinInput);

        let intent = flow_connection_intent(&source, &target);

        assert_eq!(
            intent.as_ref().map(command_payload_for_intent),
            Ok(FlowConnectionCommandPayload::StandardJoin {
                from_id: SOURCE_ID.to_string(),
                to_id: TARGET_ID.to_string(),
            })
        );
    }

    #[test]
    fn unmatched_output_to_join_input_creates_unmatched_join_payload() {
        let source = endpoint(SOURCE_ID, FlowPortRole::UnmatchedOutput);
        let target = endpoint(TARGET_ID, FlowPortRole::JoinInput);

        let intent = flow_connection_intent(&source, &target);

        assert_eq!(
            intent.as_ref().map(command_payload_for_intent),
            Ok(FlowConnectionCommandPayload::UnmatchedJoin {
                from_id: SOURCE_ID.to_string(),
                to_id: TARGET_ID.to_string(),
            })
        );
    }

    #[test]
    fn output_to_output_rejects_same_direction_intent() {
        let source = endpoint(SOURCE_ID, FlowPortRole::MatchedOutput);
        let target = endpoint(TARGET_ID, FlowPortRole::UnmatchedOutput);

        let intent = flow_connection_intent(&source, &target);

        assert_eq!(
            intent,
            Err(FlowConnectionIntentError::UnsupportedEndpointRoles {
                source_role: FlowPortRole::MatchedOutput,
                target_role: FlowPortRole::UnmatchedOutput,
            })
        );
    }

    #[test]
    fn empty_endpoint_id_rejects_intent() {
        let source = endpoint(EMPTY_ID, FlowPortRole::MatchedOutput);
        let target = endpoint(TARGET_ID, FlowPortRole::PrimaryInput);

        let intent = flow_connection_intent(&source, &target);

        assert_eq!(intent, Err(FlowConnectionIntentError::EmptyNodeId));
    }

    #[test]
    fn compatibility_value_creates_typed_endpoint() {
        let endpoint = endpoint_from_compatibility_value(SOURCE_ID, MATCHED_OUTPUT_KIND);

        assert_eq!(
            endpoint,
            Ok(FlowEndpoint::new(SOURCE_ID, FlowPortRole::MatchedOutput))
        );
    }

    #[test]
    fn malformed_legacy_unmatched_value_is_rejected() {
        let endpoint = endpoint_from_compatibility_value(LEGACY_UNMATCHED_ID, PRIMARY_INPUT_KIND);

        assert_eq!(
            endpoint,
            Err(FlowConnectionIntentError::MalformedCompatibilityValue {
                value: LEGACY_UNMATCHED_ID.to_string(),
            })
        );
    }

    #[test]
    fn invalid_compatibility_port_kind_is_rejected() {
        let endpoint = endpoint_from_compatibility_value(SOURCE_ID, INVALID_KIND);

        assert_eq!(
            endpoint,
            Err(FlowConnectionIntentError::InvalidPortKind {
                value: INVALID_KIND.to_string(),
            })
        );
    }
}

/// A serializable 2D point (`x`, `y`) that can be easily stored
/// or transmitted. Useful for saving node positions in a UI.
#[derive(Default, Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct SerPoint {
    pub x: f32,
    pub y: f32,
}

impl SerPoint {
    /// Creates a new `SerPoint` with the given `x` and `y` coordinates.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Convert from Position to SerPoint.
    pub fn from_position(p: seaglass_kernel::editor::Position) -> Self {
        SerPoint::new(p.x, p.y)
    }

    /// Convert from UiPoint to SerPoint.
    pub fn from_ui_point(p: UiPoint) -> Self {
        SerPoint::new(p.x, p.y)
    }

    /// Convert to Position.
    pub fn to_position(self) -> seaglass_kernel::editor::Position {
        seaglass_kernel::editor::Position {
            x: self.x,
            y: self.y,
        }
    }

    /// Convert to UiPoint.
    pub fn to_ui_point(self) -> UiPoint {
        UiPoint::new(self.x, self.y)
    }
}

/// Allows conversion from a UI point to the serializable point shape.
impl From<UiPoint> for SerPoint {
    fn from(p: UiPoint) -> Self {
        SerPoint::new(p.x, p.y)
    }
}

/// Allows conversion from the serializable point shape to a UI point.
impl From<SerPoint> for UiPoint {
    fn from(p: SerPoint) -> Self {
        UiPoint::new(p.x, p.y)
    }
}

/// Constants for the flow view.
pub mod constants {
    /// The maximum distance at which we consider a mouse position "close enough"
    /// to a port for snapping (magnetic effect).
    pub const MAGNETIC_SNAP_DISTANCE: f32 = 20.0;

    /// The spacing for the grid background pattern.
    pub const GRID_SIZE: f32 = 20.0;

    /// The radius of a node port.
    pub const PORT_RADIUS: f32 = 5.0;

    // Re-export canonical node dimensions from geometry.
    pub use crate::flow::geometry::{NODE_HEIGHT, NODE_WIDTH};
}

/// Utility function for converting from Position to UiPoint.
pub fn position_to_ui_point(p: seaglass_kernel::editor::Position) -> UiPoint {
    UiPoint::new(p.x, p.y)
}

/// Utility function for converting from UiPoint to Position.
pub fn ui_point_to_position(p: UiPoint) -> seaglass_kernel::editor::Position {
    seaglass_kernel::editor::Position { x: p.x, y: p.y }
}
