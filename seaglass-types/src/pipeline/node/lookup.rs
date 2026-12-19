//! Pure node lookup and input-source selection contracts.
//!
//! The pipeline model owns deterministic node lookup facts. Shell crates keep
//! logging, DataFrame access, and compatibility wrappers outside this module.

use crate::common_errors::PipelineError;
use crate::pipeline::{dag, InputSource, Node};
use seaglass_kernel::pipeline::NodeId;
use thiserror::Error;

const BUILT_IN_SOURCE_COUNT: usize = 2;
const SOURCE_OPTIONS_PER_NODE: usize = 2;
const ORIGINAL_SOURCE_NAME: &str = "Original";
const FILE_SOURCE_NAME: &str = "File";
const BUILTIN_SOURCE_VALUE_PREFIX: &str = "builtin:";
const NODE_SOURCE_VALUE_PREFIX: &str = "node:";
const SOURCE_VALUE_ORIGINAL: &str = "builtin:original";
const SOURCE_VALUE_FILE: &str = "builtin:file";
const SOURCE_VALUE_KIND_MATCHED: &str = "matched";
const SOURCE_VALUE_KIND_UNMATCHED: &str = "unmatched";
const REJECTION_TEXT_SELF_CONNECTION: &str = "A node cannot use itself as an input";
const REJECTION_TEXT_MISSING_TARGET: &str = "The target node is no longer available";
const REJECTION_TEXT_MISSING_SOURCE: &str = "The source node is no longer available";
const REJECTION_TEXT_WOULD_CREATE_CYCLE: &str = "This connection would create a cycle";
const REJECTION_TEXT_MISSING_SPLIT: &str = "The source node has no ConditionalSplit unmatched output";

/// Errors from pure node lookup operations.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum NodeLookupError {
    #[error("Node with ID '{node_id}' not found in pipeline")]
    NodeNotFound { node_id: String },

    #[error("Display name '{display_name}' does not match any node")]
    DisplayNameNotFound { display_name: String },

    #[error("Display name '{display_name}' is ambiguous across multiple nodes")]
    AmbiguousDisplayName { display_name: String },

    #[error("Source value '{value}' is malformed")]
    MalformedSourceValue { value: String },

    #[error("Source value '{value}' is missing a node id")]
    MissingSourceNodeId { value: String },

    #[error("Source value '{value}' uses unsupported port kind '{kind}'")]
    UnsupportedSourcePortKind { value: String, kind: String },

    #[error("Node '{node_id}' has no ConditionalSplit unmatched output")]
    UnmatchedWithoutSplit { node_id: String },
}

/// Stable source selector option: user-facing label plus durable value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeSourceOption {
    /// Human-readable option label.
    pub label: String,
    /// Stable value submitted by UI events.
    pub value: String,
}

impl NodeSourceOption {
    /// Build a source option from label and value facts.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// Stable reason code for an unavailable connection candidate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeConnectionRejectionReason {
    SelfConnection,
    MissingTarget,
    MissingSource,
    WouldCreateCycle,
    MissingSplit,
}

impl NodeConnectionRejectionReason {
    /// Stable reason code for selectors and tests.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "rejection codes are exhaustive so new reasons require an explicit stable code"
        )
    )]
    pub const fn code(self) -> &'static str {
        match self {
            Self::SelfConnection => "self_connection",
            Self::MissingTarget => "missing_target",
            Self::MissingSource => "missing_source",
            Self::WouldCreateCycle => "would_create_cycle",
            Self::MissingSplit => "missing_split",
        }
    }

    /// Human-facing deterministic reason text.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "rejection text is exhaustive so new reasons require explicit operator guidance"
        )
    )]
    pub const fn text(self) -> &'static str {
        match self {
            Self::SelfConnection => REJECTION_TEXT_SELF_CONNECTION,
            Self::MissingTarget => REJECTION_TEXT_MISSING_TARGET,
            Self::MissingSource => REJECTION_TEXT_MISSING_SOURCE,
            Self::WouldCreateCycle => REJECTION_TEXT_WOULD_CREATE_CYCLE,
            Self::MissingSplit => REJECTION_TEXT_MISSING_SPLIT,
        }
    }
}

/// Candidate availability fact consumed by source selectors and canvas feedback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeConnectionCandidate {
    pub option: NodeSourceOption,
    pub input_source: InputSource,
    pub available: bool,
    pub rejection_reason: Option<NodeConnectionRejectionReason>,
    pub rejection_text: Option<&'static str>,
}

impl NodeConnectionCandidate {
    fn available(option: NodeSourceOption, input_source: InputSource) -> Self {
        Self {
            option,
            input_source,
            available: true,
            rejection_reason: None,
            rejection_text: None,
        }
    }

    fn unavailable(
        option: NodeSourceOption,
        input_source: InputSource,
        reason: NodeConnectionRejectionReason,
    ) -> Self {
        Self {
            option,
            input_source,
            available: false,
            rejection_reason: Some(reason),
            rejection_text: Some(reason.text()),
        }
    }
}

/// Resolve an input-source fact to a display label from explicit nodes.
pub fn resolve_input_source_name_from_nodes(
    input_source: &InputSource,
    nodes: &[Node],
) -> Result<String, NodeLookupError> {
    resolve_input_source_option_from_nodes(input_source, nodes).map(|option| option.label)
}

/// Resolve an input-source fact to a stable selector option from explicit nodes.
pub fn resolve_input_source_option_from_nodes(
    input_source: &InputSource,
    nodes: &[Node],
) -> Result<NodeSourceOption, NodeLookupError> {
    match input_source {
        InputSource::Original => Ok(NodeSourceOption::new(
            ORIGINAL_SOURCE_NAME,
            SOURCE_VALUE_ORIGINAL,
        )),
        InputSource::File => Ok(NodeSourceOption::new(FILE_SOURCE_NAME, SOURCE_VALUE_FILE)),
        InputSource::Node(node_id) | InputSource::NodeUnmatched(node_id) => nodes
            .iter()
            .find(|node| &node.id == node_id)
            .map(|node| {
                NodeSourceOption::new(
                    node_source_display_name(input_source, node),
                    stable_source_value_from_input_source(input_source),
                )
            })
            .ok_or_else(|| NodeLookupError::NodeNotFound {
                node_id: node_id.to_string(),
            }),
    }
}

fn enabled_split(node: &Node) -> Option<&crate::pipeline::Transformation> {
    let last_enabled = node
        .transformations
        .iter()
        .filter(|transformation| transformation.enabled)
        .max_by_key(|transformation| transformation.index)?;
    (last_enabled.type_name == crate::parsed::TransformationType::ConditionalSplit)
        .then_some(last_enabled)
}

fn split_branch_label<'a>(node: &'a Node, parameter: &str) -> Option<&'a str> {
    enabled_split(node)
        .and_then(|transformation| transformation.params.as_ref())
        .and_then(|params| params.get(parameter))
        .map(|label| label.trim())
        .filter(|label| !label.is_empty())
}

fn node_has_enabled_split(node_id: &str, nodes: &[Node]) -> bool {
    nodes
        .iter()
        .find(|node| node.id == node_id)
        .and_then(enabled_split)
        .is_some()
}

fn node_source_display_name(input_source: &InputSource, node: &Node) -> String {
    if input_source.is_unmatched() {
        let label = split_branch_label(node, "label_unmatched").unwrap_or("unmatched");
        format!("{} ({label})", node.name)
    } else if let Some(label) = split_branch_label(node, "label_matched") {
        format!("{} ({label})", node.name)
    } else {
        node.name.clone()
    }
}

/// Return the stable selector value for an input-source fact.
pub fn stable_source_value_from_input_source(input_source: &InputSource) -> String {
    match input_source {
        InputSource::Original => SOURCE_VALUE_ORIGINAL.to_string(),
        InputSource::File => SOURCE_VALUE_FILE.to_string(),
        InputSource::Node(node_id) => stable_node_source_value(node_id, SOURCE_VALUE_KIND_MATCHED),
        InputSource::NodeUnmatched(node_id) => {
            stable_node_source_value(node_id, SOURCE_VALUE_KIND_UNMATCHED)
        }
    }
}

fn stable_node_source_value(node_id: &str, kind: &str) -> String {
    format!("node:{node_id}:{kind}")
}

/// Convert a display label to an input-source fact from explicit nodes.
pub fn display_name_to_source_id_from_nodes(
    display_name: &str,
    nodes: &[Node],
) -> Result<InputSource, NodeLookupError> {
    match display_name {
        ORIGINAL_SOURCE_NAME => Ok(InputSource::Original),
        FILE_SOURCE_NAME => Ok(InputSource::File),
        _ => legacy_display_name_to_node_source(display_name, nodes),
    }
}

/// Convert a stable source value, or explicit legacy label fallback, to an input source.
pub fn source_selection_to_input_source_from_nodes(
    selection: &str,
    nodes: &[Node],
) -> Result<InputSource, NodeLookupError> {
    if is_stable_source_value(selection) {
        return stable_source_value_to_input_source_from_nodes(selection, nodes);
    }

    display_name_to_source_id_from_nodes(selection, nodes)
}

/// Convert a stable source selector value to an input-source fact from explicit nodes.
pub fn stable_source_value_to_input_source_from_nodes(
    value: &str,
    nodes: &[Node],
) -> Result<InputSource, NodeLookupError> {
    let source = parse_stable_source_value(value)?;
    if let Some(node_id) = source.get_node_id() {
        if !nodes.iter().any(|node| node.id == node_id) {
            return Err(NodeLookupError::NodeNotFound {
                node_id: node_id.to_string(),
            });
        }
        if source.is_unmatched() && !node_has_enabled_split(node_id, nodes) {
            return Err(NodeLookupError::UnmatchedWithoutSplit {
                node_id: node_id.to_string(),
            });
        }
    }
    Ok(source)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "legacy name lookup uses iterator state and owned error allocation that are not const"
    )
)]
fn legacy_display_name_to_node_source(
    display_name: &str,
    nodes: &[Node],
) -> Result<InputSource, NodeLookupError> {
    let mut matches = nodes.iter().filter_map(|node| {
        let matched = node_source_display_name(&InputSource::Node(node.id.clone()), node);
        let unmatched = node_has_enabled_split(&node.id, nodes)
            .then(|| node_source_display_name(&InputSource::NodeUnmatched(node.id.clone()), node));
        if matched == display_name {
            Some(InputSource::Node(node.id.clone()))
        } else if unmatched.as_deref() == Some(display_name) {
            Some(InputSource::NodeUnmatched(node.id.clone()))
        } else {
            None
        }
    });
    let Some(first) = matches.next() else {
        return Err(NodeLookupError::DisplayNameNotFound {
            display_name: display_name.to_string(),
        });
    };

    if matches.next().is_some() {
        return Err(NodeLookupError::AmbiguousDisplayName {
            display_name: display_name.to_string(),
        });
    }

    Ok(first)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable str prefix matching is not const on the pinned compiler"
    )
)]
fn is_stable_source_value(selection: &str) -> bool {
    selection.starts_with(BUILTIN_SOURCE_VALUE_PREFIX)
        || selection.starts_with(NODE_SOURCE_VALUE_PREFIX)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "source parsing uses stable prefix matching and owned diagnostic allocation that are not const"
    )
)]
fn parse_stable_source_value(value: &str) -> Result<InputSource, NodeLookupError> {
    match value {
        SOURCE_VALUE_ORIGINAL => Ok(InputSource::Original),
        SOURCE_VALUE_FILE => Ok(InputSource::File),
        _ if value.starts_with(BUILTIN_SOURCE_VALUE_PREFIX) => {
            Err(NodeLookupError::MalformedSourceValue {
                value: value.to_string(),
            })
        }
        _ if value.starts_with(NODE_SOURCE_VALUE_PREFIX) => parse_node_source_value(value),
        _ => Err(NodeLookupError::MalformedSourceValue {
            value: value.to_string(),
        }),
    }
}

fn parse_node_source_value(value: &str) -> Result<InputSource, NodeLookupError> {
    let remainder = value
        .strip_prefix(NODE_SOURCE_VALUE_PREFIX)
        .ok_or_else(|| NodeLookupError::MalformedSourceValue {
            value: value.to_string(),
        })?;
    let Some((node_id, kind)) = remainder.rsplit_once(':') else {
        return Err(NodeLookupError::MalformedSourceValue {
            value: value.to_string(),
        });
    };
    let node_id = NodeId::try_from(node_id).map_err(|_| NodeLookupError::MissingSourceNodeId {
        value: value.to_string(),
    })?;
    match kind {
        SOURCE_VALUE_KIND_MATCHED => Ok(InputSource::Node(node_id)),
        SOURCE_VALUE_KIND_UNMATCHED => Ok(InputSource::NodeUnmatched(node_id)),
        _ => Err(NodeLookupError::UnsupportedSourcePortKind {
            value: value.to_string(),
            kind: kind.to_string(),
        }),
    }
}

/// Return connection candidate facts for a node index from explicit nodes.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "node selection uses direct pipeline Vec indices"
    )
)]
pub fn input_source_candidates_from_nodes(
    node_index: usize,
    nodes: &[Node],
) -> Vec<NodeConnectionCandidate> {
    let Some(target) = nodes.get(node_index) else {
        return builtin_connection_candidates("", nodes);
    };

    let node_option_count = nodes.len().saturating_mul(SOURCE_OPTIONS_PER_NODE);
    let source_item_count = BUILT_IN_SOURCE_COUNT.saturating_add(node_option_count);
    let mut candidates = Vec::with_capacity(source_item_count);
    candidates.extend(builtin_connection_candidates(&target.id, nodes));

    for node in nodes {
        candidates.push(connection_candidate_from_input_source(
            &target.id,
            InputSource::Node(node.id.clone()),
            nodes,
        ));
        candidates.push(connection_candidate_from_input_source(
            &target.id,
            InputSource::NodeUnmatched(node.id.clone()),
            nodes,
        ));
    }

    candidates
}

/// Return a candidate fact for one explicit input source.
pub fn connection_candidate_from_input_source(
    target_node_id: &str,
    input_source: InputSource,
    nodes: &[Node],
) -> NodeConnectionCandidate {
    let option = candidate_option(&input_source, nodes);
    match connection_rejection_reason(target_node_id, &input_source, nodes) {
        Some(reason) => NodeConnectionCandidate::unavailable(option, input_source, reason),
        None => NodeConnectionCandidate::available(option, input_source),
    }
}

fn builtin_connection_candidates(
    target_node_id: &str,
    nodes: &[Node],
) -> Vec<NodeConnectionCandidate> {
    vec![
        connection_candidate_from_input_source(target_node_id, InputSource::File, nodes),
        connection_candidate_from_input_source(target_node_id, InputSource::Original, nodes),
    ]
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "candidate fallback builds owned selector strings through non-const stable APIs"
    )
)]
fn candidate_option(input_source: &InputSource, nodes: &[Node]) -> NodeSourceOption {
    match resolve_input_source_option_from_nodes(input_source, nodes) {
        Ok(option) => option,
        Err(_) => NodeSourceOption::new(
            stable_source_value_from_input_source(input_source),
            stable_source_value_from_input_source(input_source),
        ),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "graph candidate lookup uses slice iterators that are not const on the pinned compiler"
    )
)]
fn connection_rejection_reason(
    target_node_id: &str,
    input_source: &InputSource,
    nodes: &[Node],
) -> Option<NodeConnectionRejectionReason> {
    let Some(source_node_id) = input_source.get_node_id() else {
        return (!nodes.iter().any(|node| node.id == target_node_id))
            .then_some(NodeConnectionRejectionReason::MissingTarget);
    };
    let reason = connection_rejection_reason_for_node_id(target_node_id, source_node_id, nodes);
    if reason.is_some() {
        return reason;
    }
    if input_source.is_unmatched() && !node_has_enabled_split(source_node_id, nodes) {
        return Some(NodeConnectionRejectionReason::MissingSplit);
    }
    None
}

fn connection_rejection_reason_for_node_id(
    target_node_id: &str,
    source_node_id: &str,
    nodes: &[Node],
) -> Option<NodeConnectionRejectionReason> {
    if !nodes.iter().any(|node| node.id == target_node_id) {
        return Some(NodeConnectionRejectionReason::MissingTarget);
    }
    if !nodes.iter().any(|node| node.id == source_node_id) {
        return Some(NodeConnectionRejectionReason::MissingSource);
    }
    if source_node_id == target_node_id {
        return Some(NodeConnectionRejectionReason::SelfConnection);
    }
    if dag::has_cycle(nodes, source_node_id, target_node_id) {
        return Some(NodeConnectionRejectionReason::WouldCreateCycle);
    }
    None
}

/// Return legacy matched-output input source labels for a node index from explicit nodes.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "node selection uses direct pipeline Vec indices"
    )
)]
pub fn available_input_sources_from_nodes(node_index: usize, nodes: &[Node]) -> Vec<String> {
    let candidates = input_source_candidates_from_nodes(node_index, nodes);
    let source_item_count = candidates.len();
    let mut sources = Vec::with_capacity(source_item_count);

    for candidate in candidates {
        if candidate.available && !candidate.input_source.is_unmatched() {
            sources.push(candidate.option.label);
        }
    }

    sources
}

/// Return stable input source options for a node index from explicit nodes.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "node selection uses direct pipeline Vec indices"
    )
)]
pub fn available_input_source_options_from_nodes(
    node_index: usize,
    nodes: &[Node],
) -> Vec<NodeSourceOption> {
    input_source_candidates_from_nodes(node_index, nodes)
        .into_iter()
        .filter(|candidate| candidate.available)
        .map(|candidate| candidate.option)
        .collect()
}

/// Return whether `potential_source_id` can feed `node_id` without a cycle.
pub fn can_use_as_input_source_from_nodes(
    node_id: &str,
    potential_source_id: &str,
    nodes: &[Node],
) -> bool {
    if matches!(potential_source_id, "original" | "file" | "Original" | "File")
        && !nodes.iter().any(|node| node.id == potential_source_id)
    {
        return nodes.iter().any(|node| node.id == node_id);
    }
    connection_rejection_reason_for_node_id(node_id, potential_source_id, nodes).is_none()
}

/// Return execution order as node indices for explicit nodes.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "execution order returns direct pipeline Vec indices for executor reuse"
    )
)]
pub fn execution_order_indices_from_nodes(nodes: &[Node]) -> Result<Vec<usize>, PipelineError> {
    let ordered_ids =
        dag::topological_order(nodes).map_err(|_| PipelineError::CircularDependency)?;
    let order = ordered_ids
        .iter()
        .filter_map(|id| nodes.iter().position(|node| &node.id == id))
        .collect();

    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILTER_NODE_ID: &str = "node_1";
    const FILTER_NODE_NAME: &str = "Filter";
    const TRANSFORM_NODE_ID: &str = "node_2";
    const TRANSFORM_NODE_NAME: &str = "Transform";
    const MISSING_NODE_ID: &str = "node_999";
    const DUPLICATE_NODE_A_ID: &str = "node_10";
    const DUPLICATE_NODE_B_ID: &str = "node_11";
    const CONSUMER_NODE_ID: &str = "node_12";
    const DUPLICATE_NODE_NAME: &str = "Duplicate";
    const RENAMED_NODE_NAME: &str = "Renamed";
    const LEGACY_AVAILABLE_SOURCE_COUNT: usize = 2;
    const DUPLICATE_SOURCE_OPTION_COUNT: usize = 4;
    const BUILTIN_CANDIDATE_COUNT: usize = 2;
    const DEPENDENT_CANDIDATE_COUNT: usize = 6;

    fn node(id: &str, name: &str, input_source: InputSource) -> Node {
        let mut node = Node::new(NodeId::try_from(id).expect("valid fixture ID"), name);
        node.input_source = input_source;
        node
    }

    fn dependent_nodes() -> Vec<Node> {
        vec![
            node(FILTER_NODE_ID, FILTER_NODE_NAME, InputSource::Original),
            node(
                TRANSFORM_NODE_ID,
                TRANSFORM_NODE_NAME,
                InputSource::Node(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID")),
            ),
        ]
    }

    fn duplicate_name_nodes() -> Vec<Node> {
        vec![
            node(
                DUPLICATE_NODE_A_ID,
                DUPLICATE_NODE_NAME,
                InputSource::Original,
            ),
            node(
                DUPLICATE_NODE_B_ID,
                DUPLICATE_NODE_NAME,
                InputSource::Original,
            ),
            node(CONSUMER_NODE_ID, "Consumer", InputSource::Original),
        ]
    }

    #[test]
    fn resolves_builtin_and_node_sources() {
        let nodes = dependent_nodes();

        let original = resolve_input_source_name_from_nodes(&InputSource::Original, &nodes);
        let file = resolve_input_source_name_from_nodes(&InputSource::File, &nodes);
        let node = resolve_input_source_name_from_nodes(
            &InputSource::Node(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID")),
            &nodes,
        );

        assert_eq!(original, Ok(ORIGINAL_SOURCE_NAME.to_string()));
        assert_eq!(file, Ok(FILE_SOURCE_NAME.to_string()));
        assert_eq!(node, Ok(FILTER_NODE_NAME.to_string()));
    }

    #[test]
    fn resolves_stable_options_for_builtins_matched_and_unmatched_sources() {
        let nodes = dependent_nodes();
        let original = resolve_input_source_option_from_nodes(&InputSource::Original, &nodes)
            .expect("original option should resolve");
        let matched = resolve_input_source_option_from_nodes(
            &InputSource::Node(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID")),
            &nodes,
        )
        .expect("matched node option should resolve");
        let unmatched = resolve_input_source_option_from_nodes(
            &InputSource::NodeUnmatched(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID")),
            &nodes,
        )
        .expect("unmatched node option should resolve");

        assert_eq!(original.value, SOURCE_VALUE_ORIGINAL);
        assert_eq!(matched.label, FILTER_NODE_NAME);
        assert_eq!(matched.value, "node:node_1:matched");
        assert_eq!(unmatched.label, "Filter (unmatched)");
        assert_eq!(unmatched.value, "node:node_1:unmatched");
    }

    #[test]
    fn unmatched_source_option_uses_the_split_branch_label() {
        let mut nodes = dependent_nodes();
        let mut split = crate::pipeline::Transformation::new("ConditionalSplit", "", "");
        split.params = Some(std::collections::HashMap::from([(
            "label_unmatched".to_string(),
            "minors".to_string(),
        )]));
        nodes[0].transformations.push(split);

        let unmatched = resolve_input_source_option_from_nodes(
            &InputSource::NodeUnmatched(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID")),
            &nodes,
        )
        .expect("unmatched node option should resolve");

        assert_eq!(unmatched.label, "Filter (minors)");
    }

    #[test]
    fn stable_unmatched_source_requires_a_split() {
        let nodes = dependent_nodes();
        let error = stable_source_value_to_input_source_from_nodes(
            &stable_source_value_from_input_source(&InputSource::NodeUnmatched(
                NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID"),
            )),
            &nodes,
        )
        .expect_err("a node without a split has no unmatched source");
        assert!(matches!(
            error,
            NodeLookupError::UnmatchedWithoutSplit { .. }
        ));
    }

    #[test]
    fn legacy_unmatched_display_name_requires_a_split() {
        let nodes = dependent_nodes();
        let error = display_name_to_source_id_from_nodes("Filter (unmatched)", &nodes)
            .expect_err("a node without a split has no unmatched source");
        assert!(matches!(error, NodeLookupError::DisplayNameNotFound { .. }));
    }

    #[test]
    fn legacy_display_names_resolve_split_branch_labels() {
        let mut nodes = dependent_nodes();
        let mut split = crate::pipeline::Transformation::new("ConditionalSplit", "", "");
        split.params = Some(std::collections::HashMap::from([
            ("label_matched".to_string(), "adults".to_string()),
            ("label_unmatched".to_string(), "minors".to_string()),
        ]));
        nodes[0].transformations.push(split);

        assert_eq!(
            display_name_to_source_id_from_nodes("Filter (adults)", &nodes),
            Ok(InputSource::Node(
                NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID")
            ))
        );
        assert_eq!(
            display_name_to_source_id_from_nodes("Filter (minors)", &nodes),
            Ok(InputSource::NodeUnmatched(
                NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID")
            ))
        );
    }

    #[test]
    fn matched_source_option_uses_the_split_branch_label() {
        let mut nodes = dependent_nodes();
        let mut split = crate::pipeline::Transformation::new("ConditionalSplit", "", "");
        split.params = Some(std::collections::HashMap::from([(
            "label_matched".to_string(),
            "adults".to_string(),
        )]));
        nodes[0].transformations.push(split);

        let matched = resolve_input_source_option_from_nodes(
            &InputSource::Node(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID")),
            &nodes,
        )
        .expect("matched node option should resolve");

        assert_eq!(matched.label, "Filter (adults)");
    }

    #[test]
    fn rejects_missing_node_source() {
        let error = resolve_input_source_name_from_nodes(
            &InputSource::Node(NodeId::try_from(MISSING_NODE_ID).expect("valid fixture ID")),
            &dependent_nodes(),
        )
        .expect_err("missing node should fail closed");

        assert_eq!(
            error,
            NodeLookupError::NodeNotFound {
                node_id: MISSING_NODE_ID.to_string(),
            }
        );
    }

    #[test]
    fn converts_display_names_to_input_sources() {
        let nodes = dependent_nodes();

        let original = display_name_to_source_id_from_nodes(ORIGINAL_SOURCE_NAME, &nodes);
        let file = display_name_to_source_id_from_nodes(FILE_SOURCE_NAME, &nodes);
        let node = display_name_to_source_id_from_nodes(FILTER_NODE_NAME, &nodes);

        assert_eq!(original, Ok(InputSource::Original));
        assert_eq!(file, Ok(InputSource::File));
        assert_eq!(node, Ok(InputSource::Node(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID"))));
    }

    #[test]
    fn stable_source_values_parse_builtins_matched_and_unmatched() {
        let mut nodes = dependent_nodes();
        nodes[0]
            .transformations
            .push(crate::pipeline::Transformation::new(
                "ConditionalSplit",
                "",
                "",
            ));
        let original = source_selection_to_input_source_from_nodes(SOURCE_VALUE_ORIGINAL, &nodes);
        let file = source_selection_to_input_source_from_nodes(SOURCE_VALUE_FILE, &nodes);
        let matched = source_selection_to_input_source_from_nodes("node:node_1:matched", &nodes);
        let unmatched =
            source_selection_to_input_source_from_nodes("node:node_1:unmatched", &nodes);

        assert_eq!(original, Ok(InputSource::Original));
        assert_eq!(file, Ok(InputSource::File));
        assert_eq!(matched, Ok(InputSource::Node(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID"))));
        assert_eq!(
            unmatched,
            Ok(InputSource::NodeUnmatched(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID")))
        );
    }
    #[test]
    fn stable_source_selector_round_trips_colon_bearing_node_id() {
        let source_id = "node_1:unmatched";
        let mut splitter = node(source_id, "Splitter", InputSource::Original);
        splitter
            .transformations
            .push(crate::pipeline::Transformation::new(
                "ConditionalSplit",
                "",
                "",
            ));
        let nodes = vec![
            splitter,
            node(CONSUMER_NODE_ID, "Consumer", InputSource::Original),
        ];
        let selected = InputSource::NodeUnmatched(NodeId::try_from(source_id).expect("valid fixture ID"));
        let value = stable_source_value_from_input_source(&selected);

        assert_eq!(value, "node:node_1:unmatched:unmatched");
        assert_eq!(
            stable_source_value_to_input_source_from_nodes(&value, &nodes),
            Ok(selected)
        );
        assert_eq!(
            stable_source_value_to_input_source_from_nodes("node:node_1:unmatched:matched", &nodes),
            Ok(InputSource::Node(NodeId::try_from(source_id).expect("valid fixture ID")))
        );
    }

    #[test]
    fn stable_source_selector_rejects_missing_id_and_invalid_roles() {
        let nodes = dependent_nodes();
        assert_eq!(
            stable_source_value_to_input_source_from_nodes("node::matched", &nodes),
            Err(NodeLookupError::MissingSourceNodeId {
                value: "node::matched".to_string(),
            })
        );
        assert_eq!(
            stable_source_value_to_input_source_from_nodes("node:node_1", &nodes),
            Err(NodeLookupError::MalformedSourceValue {
                value: "node:node_1".to_string(),
            })
        );
        assert_eq!(
            stable_source_value_to_input_source_from_nodes("node:node_1:unknown", &nodes),
            Err(NodeLookupError::UnsupportedSourcePortKind {
                value: "node:node_1:unknown".to_string(),
                kind: "unknown".to_string(),
            })
        );
    }


    #[test]
    fn stable_source_values_survive_node_rename() {
        let mut nodes = dependent_nodes();
        let stable_value =
            stable_source_value_from_input_source(&InputSource::Node(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID")));
        nodes
            .iter_mut()
            .find(|node| node.id == FILTER_NODE_ID)
            .expect("filter node should exist")
            .name = RENAMED_NODE_NAME.to_string();

        let source = source_selection_to_input_source_from_nodes(&stable_value, &nodes);

        assert_eq!(source, Ok(InputSource::Node(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID"))));
    }

    #[test]
    fn rejects_missing_display_name() {
        let error = display_name_to_source_id_from_nodes("Missing", &dependent_nodes())
            .expect_err("unknown display name should fail closed");

        assert!(matches!(
            error,
            NodeLookupError::DisplayNameNotFound { display_name } if display_name == "Missing"
        ));
    }

    #[test]
    fn available_sources_include_builtins_and_exclude_self() {
        let sources = available_input_sources_from_nodes(0, &dependent_nodes());

        assert!(sources.contains(&FILE_SOURCE_NAME.to_string()));
        assert!(sources.contains(&ORIGINAL_SOURCE_NAME.to_string()));
        assert!(!sources.contains(&TRANSFORM_NODE_NAME.to_string()));
        assert!(!sources.contains(&format!("{TRANSFORM_NODE_NAME} (unmatched)")));
        assert!(!sources.contains(&FILTER_NODE_NAME.to_string()));
        assert_eq!(sources.len(), LEGACY_AVAILABLE_SOURCE_COUNT);
    }

    #[test]
    fn unmatched_candidates_require_the_split_to_be_final() {
        let mut nodes = dependent_nodes();
        let mut split = crate::pipeline::Transformation::new("ConditionalSplit", "", "");
        split.index = 0;
        let mut later = crate::pipeline::Transformation::new("UpperCase", "name", "");
        later.index = 1;
        nodes[0].transformations.extend([split, later]);

        let unmatched = input_source_candidates_from_nodes(1, &nodes)
            .into_iter()
            .find(|candidate| {
                candidate.input_source
                    == InputSource::NodeUnmatched(
                        NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID"),
                    )
            })
            .expect("unmatched candidate should be present");
        assert!(!unmatched.available);
        assert_eq!(
            unmatched.rejection_reason,
            Some(NodeConnectionRejectionReason::MissingSplit)
        );
    }

    #[test]
    fn unmatched_candidates_require_a_split_source() {
        let nodes = dependent_nodes();
        let unmatched = input_source_candidates_from_nodes(1, &nodes)
            .into_iter()
            .find(|candidate| {
                candidate.input_source
                    == InputSource::NodeUnmatched(
                        NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID"),
                    )
            })
            .expect("unmatched candidate should be present");
        assert!(!unmatched.available);
        assert_eq!(
            unmatched.rejection_reason,
            Some(NodeConnectionRejectionReason::MissingSplit)
        );

        let mut split_nodes = dependent_nodes();
        split_nodes[0]
            .transformations
            .push(crate::pipeline::Transformation::new(
                "ConditionalSplit",
                "",
                "",
            ));
        let unmatched = input_source_candidates_from_nodes(1, &split_nodes)
            .into_iter()
            .find(|candidate| {
                candidate.input_source
                    == InputSource::NodeUnmatched(
                        NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID"),
                    )
            })
            .expect("unmatched candidate should be present");
        assert!(unmatched.available);
    }

    #[test]
    fn connection_candidates_include_available_builtins_and_valid_upstream() {
        let candidates = input_source_candidates_from_nodes(1, &dependent_nodes());
        let builtins = candidates
            .iter()
            .filter(|candidate| {
                matches!(
                    candidate.input_source,
                    InputSource::File | InputSource::Original
                )
            })
            .count();
        let upstream = candidates
            .iter()
            .find(|candidate| {
                candidate.input_source == InputSource::Node(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID"))
            })
            .expect("upstream candidate should be present");

        assert_eq!(candidates.len(), DEPENDENT_CANDIDATE_COUNT);
        assert_eq!(builtins, BUILTIN_CANDIDATE_COUNT);
        assert!(upstream.available);
        assert_eq!(upstream.rejection_reason, None);
    }

    #[test]
    fn connection_candidates_disable_self_and_cycle_sources_with_reasons() {
        let candidates = input_source_candidates_from_nodes(0, &dependent_nodes());
        let self_candidate = candidates
            .iter()
            .find(|candidate| {
                candidate.input_source == InputSource::Node(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID"))
            })
            .expect("self candidate should be present");
        let cycle_candidate = candidates
            .iter()
            .find(|candidate| {
                candidate.input_source == InputSource::Node(NodeId::try_from(TRANSFORM_NODE_ID).expect("valid fixture ID"))
            })
            .expect("cycle candidate should be present");

        assert!(!self_candidate.available);
        assert_eq!(
            self_candidate.rejection_reason,
            Some(NodeConnectionRejectionReason::SelfConnection)
        );
        assert_eq!(
            self_candidate.rejection_text,
            Some(REJECTION_TEXT_SELF_CONNECTION)
        );
        assert!(!cycle_candidate.available);
        assert_eq!(
            cycle_candidate.rejection_reason,
            Some(NodeConnectionRejectionReason::WouldCreateCycle)
        );
        assert_eq!(
            cycle_candidate.rejection_text,
            Some(REJECTION_TEXT_WOULD_CREATE_CYCLE)
        );
    }

    #[test]
    fn connection_candidate_rejects_missing_source_and_missing_target() {
        let nodes = dependent_nodes();
        let missing_source = connection_candidate_from_input_source(
            TRANSFORM_NODE_ID,
            InputSource::Node(NodeId::try_from(MISSING_NODE_ID).expect("valid fixture ID")),
            &nodes,
        );
        let missing_target = connection_candidate_from_input_source(
            MISSING_NODE_ID,
            InputSource::Node(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID")),
            &nodes,
        );

        assert_eq!(
            missing_source.rejection_reason,
            Some(NodeConnectionRejectionReason::MissingSource)
        );
        assert_eq!(
            missing_source.rejection_text,
            Some(REJECTION_TEXT_MISSING_SOURCE)
        );
        assert_eq!(
            missing_target.rejection_reason,
            Some(NodeConnectionRejectionReason::MissingTarget)
        );
        assert_eq!(
            missing_target.rejection_text,
            Some(REJECTION_TEXT_MISSING_TARGET)
        );
    }

    #[test]
    fn connection_candidate_rejects_transitive_cycle() {
        let nodes = vec![
            node(FILTER_NODE_ID, FILTER_NODE_NAME, InputSource::Original),
            node(
                TRANSFORM_NODE_ID,
                TRANSFORM_NODE_NAME,
                InputSource::Node(NodeId::try_from(FILTER_NODE_ID).expect("valid fixture ID")),
            ),
            node(
                CONSUMER_NODE_ID,
                "Consumer",
                InputSource::Node(NodeId::try_from(TRANSFORM_NODE_ID).expect("valid fixture ID")),
            ),
        ];

        let candidate = connection_candidate_from_input_source(
            FILTER_NODE_ID,
            InputSource::Node(NodeId::try_from(CONSUMER_NODE_ID).expect("valid fixture ID")),
            &nodes,
        );

        assert!(!candidate.available);
        assert_eq!(
            candidate.rejection_reason,
            Some(NodeConnectionRejectionReason::WouldCreateCycle)
        );
    }

    #[test]
    fn source_options_use_stable_values_for_duplicate_node_names() {
        let options = available_input_source_options_from_nodes(2, &duplicate_name_nodes());
        let duplicate_labels: Vec<_> = options
            .iter()
            .filter(|option| option.label == DUPLICATE_NODE_NAME)
            .map(|option| option.value.as_str())
            .collect();

        assert_eq!(options.len(), DUPLICATE_SOURCE_OPTION_COUNT);
        assert_eq!(
            duplicate_labels,
            vec!["node:node_10:matched", "node:node_11:matched"]
        );
    }

    #[test]
    fn legacy_duplicate_display_name_fails_closed_as_ambiguous() {
        let error =
            display_name_to_source_id_from_nodes(DUPLICATE_NODE_NAME, &duplicate_name_nodes())
                .expect_err("duplicate legacy labels should fail closed");

        assert_eq!(
            error,
            NodeLookupError::AmbiguousDisplayName {
                display_name: DUPLICATE_NODE_NAME.to_string(),
            }
        );
    }

    #[test]
    fn stable_source_value_parser_rejects_malformed_values() {
        let nodes = dependent_nodes();
        let malformed = source_selection_to_input_source_from_nodes("node:node_1", &nodes);
        let missing_node_id = source_selection_to_input_source_from_nodes("node::matched", &nodes);
        let unsupported = source_selection_to_input_source_from_nodes("node:node_1:debug", &nodes);
        let missing_node =
            source_selection_to_input_source_from_nodes("node:node_999:matched", &nodes);

        assert!(matches!(
            malformed,
            Err(NodeLookupError::MalformedSourceValue { .. })
        ));
        assert!(matches!(
            missing_node_id,
            Err(NodeLookupError::MissingSourceNodeId { .. })
        ));
        assert!(matches!(
            unsupported,
            Err(NodeLookupError::UnsupportedSourcePortKind { .. })
        ));
        assert_eq!(
            missing_node,
            Err(NodeLookupError::NodeNotFound {
                node_id: MISSING_NODE_ID.to_string(),
            })
        );
    }

    #[test]
    fn input_source_cycle_policy_rejects_self_missing_and_cycle() {
        let nodes = dependent_nodes();

        assert!(!can_use_as_input_source_from_nodes(
            FILTER_NODE_ID,
            FILTER_NODE_ID,
            &nodes,
        ));
        assert!(!can_use_as_input_source_from_nodes(
            FILTER_NODE_ID,
            MISSING_NODE_ID,
            &nodes,
        ));
        assert!(!can_use_as_input_source_from_nodes(
            FILTER_NODE_ID,
            TRANSFORM_NODE_ID,
            &nodes,
        ));
    }

    #[test]
    fn arbitrary_nonempty_node_ids_require_real_graph_nodes() {
        let nodes = vec![
            node("legacy-process", "Legacy", InputSource::Original),
            node("consumer", "Consumer", InputSource::Original),
        ];
        assert!(can_use_as_input_source_from_nodes("consumer", "legacy-process", &nodes));
        assert!(!can_use_as_input_source_from_nodes("consumer", "unknown-process", &nodes));
        assert_eq!(
            stable_source_value_to_input_source_from_nodes("node: :matched", &nodes),
            Err(NodeLookupError::MissingSourceNodeId { value: "node: :matched".to_string() })
        );
        assert_eq!(
            stable_source_value_to_input_source_from_nodes("node:unknown-process:matched", &nodes),
            Err(NodeLookupError::NodeNotFound { node_id: "unknown-process".to_string() })
        );
    }

    #[test]
    fn input_source_cycle_policy_accepts_builtin_and_valid_node() {
        let nodes = dependent_nodes();

        assert!(can_use_as_input_source_from_nodes(
            FILTER_NODE_ID,
            ORIGINAL_SOURCE_NAME,
            &nodes,
        ));
        assert!(can_use_as_input_source_from_nodes(
            TRANSFORM_NODE_ID,
            FILTER_NODE_ID,
            &nodes,
        ));
    }

    #[test]
    fn execution_order_indices_respect_dependencies() {
        let order = execution_order_indices_from_nodes(&dependent_nodes())
            .expect("acyclic dependent nodes should sort");
        let first_position = order
            .iter()
            .position(|index| *index == 0)
            .expect("first node index should be present");
        let second_position = order
            .iter()
            .position(|index| *index == 1)
            .expect("second node index should be present");

        assert!(first_position < second_position);
    }
}
