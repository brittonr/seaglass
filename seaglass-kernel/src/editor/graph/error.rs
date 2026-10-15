#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphError {
    SelfLoop,
    IncompatibleTypes {
        source_tag: alloc::string::String,
        target_tag: alloc::string::String,
    },
    WouldCycle,
    PortNotFound(crate::editor::ports::PortId),
    WrongDirection,
    NodeNotFound(alloc::string::String),
    EdgeNotFound {
        source: crate::editor::ports::PortId,
        target: crate::editor::ports::PortId,
    },
    CapacityExceeded(&'static str),
    UnsupportedPortTopology {
        node_id: alloc::string::String,
        reason: alloc::string::String,
    },
    RolePortNotFound {
        node_id: alloc::string::String,
        role: &'static str,
    },
}

impl core::fmt::Display for GraphError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::SelfLoop => f.write_str("self-loops are not allowed"),
            Self::IncompatibleTypes {
                source_tag,
                target_tag,
            } => write!(
                f,
                "incompatible port types: {source_tag:?} -> {target_tag:?}"
            ),
            Self::WouldCycle => f.write_str("edge would create a cycle"),
            Self::PortNotFound(port_id) => write!(f, "port {port_id} not found"),
            Self::WrongDirection => f.write_str("source must be Output, target must be Input"),
            Self::NodeNotFound(node_id) => write!(f, "node {node_id:?} not found"),
            Self::EdgeNotFound { source, target } => {
                write!(f, "edge {source} -> {target} not found")
            }
            Self::CapacityExceeded(what) => write!(f, "capacity exceeded: {what}"),
            Self::UnsupportedPortTopology { node_id, reason } => {
                write!(
                    f,
                    "node {node_id:?} has unsupported port topology: {reason}"
                )
            }
            Self::RolePortNotFound { node_id, role } => {
                write!(f, "node {node_id:?} does not expose required {role} port")
            }
        }
    }
}
