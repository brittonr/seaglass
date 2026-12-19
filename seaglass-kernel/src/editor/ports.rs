mod roles;
#[cfg(test)]
mod tests;

use crate::pipeline::InputSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompatibilityCheck<'a> {
    pub source_tag: &'a str,
    pub target_tag: &'a str,
}

pub type CompatibilityFn =
    alloc::boxed::Box<dyn for<'a> Fn(CompatibilityCheck<'a>) -> bool + Send + Sync>;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct PortId(pub u64);

impl PortId {
    pub const NULL: Self = Self(0);

    pub fn is_null(self) -> bool {
        self.0 == 0
    }
}

impl core::fmt::Display for PortId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "port:{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Port {
    pub id: PortId,
    pub label: alloc::string::String,
    pub type_tag: alloc::string::String,
    pub direction: PortDirection,
}

pub const PRIMARY_INPUT_PORT_LABEL: &str = "data";
pub const JOIN_INPUT_PORT_LABEL: &str = "join";
pub const MATCHED_OUTPUT_PORT_LABEL: &str = "matched";
pub const UNMATCHED_OUTPUT_PORT_LABEL: &str = "unmatched";

/// Semantic role of a built-in editor port. Custom port labels remain strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PortRole {
    /// Primary data input for a node.
    PrimaryInput,
    /// Join/secondary data input for a node.
    JoinInput,
    /// Matched/primary data output from a node.
    MatchedOutput,
    /// Unmatched ConditionalSplit output from a node.
    UnmatchedOutput,
}


pub const DATAFRAME_PORT_TYPE_TAG: &str = "dataframe";
const JOIN_TRANSFORMATION_TYPE: &str = "Join";
const CONDITIONAL_SPLIT_TRANSFORMATION_TYPE: &str = "ConditionalSplit";
const EXPORT_TRANSFORMATION_TYPE: &str = "Export";
const MAX_ROLE_PORTS_PER_DIRECTION: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortSpec {
    pub label: alloc::string::String,
    pub type_tag: alloc::string::String,
}

impl PortSpec {
    pub fn new(
        label: impl Into<alloc::string::String>,
        type_tag: impl Into<alloc::string::String>,
    ) -> Self {
        let label = label.into();
        let type_tag = type_tag.into();
        debug_assert!(!label.is_empty(), "port label cannot be empty");
        debug_assert!(!type_tag.is_empty(), "port type tag cannot be empty");
        Self { label, type_tag }
    }
}

/// Executable port availability derived from declared or inferred node roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodePortRoleFacts {
    pub primary_input: bool,
    pub join_input: bool,
    pub matched_output: bool,
    pub unmatched_output: bool,
}


/// Ordered port topology derived from node execution semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodePortTopology {
    pub inputs: alloc::vec::Vec<PortSpec>,
    pub outputs: alloc::vec::Vec<PortSpec>,
}

/// Fail-closed node topology errors returned before graph mutation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortTopologyError {
    JoinSourceWithoutJoinTransformation,
    JoinCannotExport,
    JoinRequiresSoleTransformation,
    JoinSourceMustReferenceNode,
    SourceCannotJoin,
    SourceCannotTransform,
    SinkCannotSplit,
}

impl core::fmt::Display for PortTopologyError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the standard Display trait method cannot be declared const"
        )
    )]
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::JoinSourceWithoutJoinTransformation => {
                formatter.write_str("join source requires an enabled Join transformation")
            }
            Self::JoinSourceMustReferenceNode => {
                formatter.write_str("join source must reference a node output")
            }
            Self::JoinCannotExport => formatter.write_str("enabled Join and Export cannot share a node; move Export to a separate downstream node"),
            Self::JoinRequiresSoleTransformation => formatter.write_str("Join must be the only enabled transformation on a node"),
            Self::SourceCannotJoin => formatter.write_str("source-only node cannot have an enabled Join transformation"),
            Self::SourceCannotTransform => formatter.write_str("source-only node cannot transform or validate rows"),
            Self::SinkCannotSplit => formatter.write_str("sink-only node cannot have an enabled ConditionalSplit transformation"),
        }
    }
}

/// Functional core: derive explicit node port roles from durable node semantics.
pub fn node_port_role_facts(
    node: &crate::pipeline::NodeSpec,
) -> Result<NodePortRoleFacts, PortTopologyError> {
    let has_join = has_enabled_transformation(node, JOIN_TRANSFORMATION_TYPE);
    let has_conditional_split =
        has_enabled_transformation(node, CONDITIONAL_SPLIT_TRANSFORMATION_TYPE);
    let has_export = has_enabled_transformation(node, EXPORT_TRANSFORMATION_TYPE);

    if has_join && has_export {
        return Err(PortTopologyError::JoinCannotExport);
    }
    if has_join && node.transformations.iter().filter(|step| step.enabled).nth(1).is_some() {
        return Err(PortTopologyError::JoinRequiresSoleTransformation);
    }

    if node.join_source.is_some() && !has_join {
        return Err(PortTopologyError::JoinSourceWithoutJoinTransformation);
    }
    if node
        .join_source
        .as_ref()
        .is_some_and(|source| !source.is_node())
    {
        return Err(PortTopologyError::JoinSourceMustReferenceNode);
    }
    if node.role == Some(crate::pipeline::NodeRoleKind::Source) && has_join {
        return Err(PortTopologyError::SourceCannotJoin);
    }
    if node.role == Some(crate::pipeline::NodeRoleKind::Source)
        && (node.transformations.iter().any(|step| step.enabled)
            || node.validations.iter().any(|rule| rule.enabled))
    {
        return Err(PortTopologyError::SourceCannotTransform);
    }
    if node.role == Some(crate::pipeline::NodeRoleKind::Sink)
        && has_conditional_split
        && !has_export
    {
        return Err(PortTopologyError::SinkCannotSplit);
    }

    let is_inferred_source = node.role.is_none()
        && matches!(node.input_source, InputSource::File | InputSource::Original)
        && node.transformations.is_empty()
        && node.validations.is_empty();
    let has_matched_output = node.role != Some(crate::pipeline::NodeRoleKind::Sink) && !has_export;
    Ok(NodePortRoleFacts {
        primary_input: node.role != Some(crate::pipeline::NodeRoleKind::Source) && !is_inferred_source,
        join_input: has_join,
        matched_output: has_matched_output,
        unmatched_output: has_conditional_split && has_matched_output,
    })
}

/// Functional core: build ordered typed ports for executable roles.
pub fn node_port_topology(
    node: &crate::pipeline::NodeSpec,
) -> Result<NodePortTopology, PortTopologyError> {
    let roles = node_port_role_facts(node)?;
    let mut inputs = alloc::vec::Vec::with_capacity(MAX_ROLE_PORTS_PER_DIRECTION);
    let mut outputs = alloc::vec::Vec::with_capacity(MAX_ROLE_PORTS_PER_DIRECTION);

    if roles.primary_input {
        inputs.push(PortSpec::new(PortRole::PrimaryInput.label(), DATAFRAME_PORT_TYPE_TAG));
    }
    if roles.join_input {
        inputs.push(PortSpec::new(PortRole::JoinInput.label(), DATAFRAME_PORT_TYPE_TAG));
    }
    if roles.matched_output {
        outputs.push(PortSpec::new(PortRole::MatchedOutput.label(), DATAFRAME_PORT_TYPE_TAG));
    }
    if roles.unmatched_output {
        outputs.push(PortSpec::new(PortRole::UnmatchedOutput.label(), DATAFRAME_PORT_TYPE_TAG));
    }

    Ok(NodePortTopology { inputs, outputs })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "transformation lookup uses stable iterator and string APIs that are not const"
    )
)]
fn has_enabled_transformation(node: &crate::pipeline::NodeSpec, type_name: &str) -> bool {
    node.transformations
        .iter()
        .any(|transformation| transformation.enabled && transformation.type_name == type_name)
}

pub fn default_compatibility(check: CompatibilityCheck<'_>) -> bool {
    check.source_tag == check.target_tag
}

pub fn seaglass_compatibility(check: CompatibilityCheck<'_>) -> bool {
    check.source_tag == check.target_tag || check.source_tag == "any" || check.target_tag == "any"
}

