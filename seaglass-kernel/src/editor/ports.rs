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
pub const DATAFRAME_PORT_TYPE_TAG: &str = "dataframe";
const JOIN_TRANSFORMATION_TYPE: &str = "Join";
const CONDITIONAL_SPLIT_TRANSFORMATION_TYPE: &str = "ConditionalSplit";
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

/// Explicit execution roles that one pipeline node exposes to the editor graph.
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
    JoinSourceMustReferenceNode,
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

    Ok(NodePortRoleFacts {
        primary_input: true,
        join_input: has_join,
        matched_output: true,
        unmatched_output: has_conditional_split,
    })
}

/// Functional core: build ordered typed ports for the declared execution roles.
pub fn node_port_topology(
    node: &crate::pipeline::NodeSpec,
) -> Result<NodePortTopology, PortTopologyError> {
    let roles = node_port_role_facts(node)?;
    let mut inputs = alloc::vec::Vec::with_capacity(MAX_ROLE_PORTS_PER_DIRECTION);
    let mut outputs = alloc::vec::Vec::with_capacity(MAX_ROLE_PORTS_PER_DIRECTION);

    if roles.primary_input {
        inputs.push(PortSpec::new(
            PRIMARY_INPUT_PORT_LABEL,
            DATAFRAME_PORT_TYPE_TAG,
        ));
    }
    if roles.join_input {
        inputs.push(PortSpec::new(
            JOIN_INPUT_PORT_LABEL,
            DATAFRAME_PORT_TYPE_TAG,
        ));
    }
    if roles.matched_output {
        outputs.push(PortSpec::new(
            MATCHED_OUTPUT_PORT_LABEL,
            DATAFRAME_PORT_TYPE_TAG,
        ));
    }
    if roles.unmatched_output {
        outputs.push(PortSpec::new(
            UNMATCHED_OUTPUT_PORT_LABEL,
            DATAFRAME_PORT_TYPE_TAG,
        ));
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
