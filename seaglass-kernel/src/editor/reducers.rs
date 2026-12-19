use alloc::string::ToString;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionKind {
    Matched,
    Unmatched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnectNodesRequest<'a> {
    pub source_node_id: &'a str,
    pub target_node_id: &'a str,
    pub connection_kind: ConnectionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReducerError {
    DuplicateNodeId(alloc::string::String),
    EmptyNodeName { node_id: alloc::string::String },
    NodeNotFound(alloc::string::String),
    InvalidPosition { node_id: alloc::string::String },
    UnsupportedPortTopology {
        node_id: alloc::string::String,
        reason: crate::editor::ports::PortTopologyError,
    },
    RolePortNotFound {
        node_id: alloc::string::String,
        role: &'static str,
    },
    WouldCreateCycle,
}

impl core::fmt::Display for ReducerError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the standard Display trait method cannot be declared const"
        )
    )]
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::DuplicateNodeId(node_id) => write!(f, "node with id {node_id} already exists"),
            Self::EmptyNodeName { node_id } => {
                write!(f, "node {node_id} name must not be empty")
            }
            Self::NodeNotFound(node_id) => write!(f, "node {node_id} not found"),
            Self::InvalidPosition { node_id } => {
                write!(f, "node {node_id} position must be finite")
            }
            Self::UnsupportedPortTopology { node_id, reason } => {
                write!(f, "node {node_id} has unsupported port topology: {reason}")
            }
            Self::RolePortNotFound { node_id, role } => {
                write!(f, "node {node_id} does not expose required {role} port")
            }
            Self::WouldCreateCycle => f.write_str("this connection would create a cycle"),
        }
    }
}

pub fn reduce_add_node(
    pipeline: &mut crate::pipeline::PipelineSpec,
    node: crate::pipeline::NodeSpec,
) -> Result<(), ReducerError> {
    if pipeline.has_node(&node.id) {
        return Err(ReducerError::DuplicateNodeId(node.id.into_string()));
    }
    if node.name.is_empty() {
        return Err(ReducerError::EmptyNodeName { node_id: node.id.into_string() });
    }
    if node.position.is_some_and(|position| !position.x.is_finite() || !position.y.is_finite()) {
        return Err(ReducerError::InvalidPosition { node_id: node.id.into_string() });
    }
    pipeline.pipeline.push(node);
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new connection kinds must fail compilation until durable input semantics are defined"
    )
)]
pub fn reduce_connect_nodes(
    pipeline: &mut crate::pipeline::PipelineSpec,
    request: ConnectNodesRequest<'_>,
) -> Result<(), ReducerError> {
    let source = pipeline
        .node(request.source_node_id)
        .ok_or_else(|| ReducerError::NodeNotFound(request.source_node_id.to_string()))?;
    let target = pipeline
        .node(request.target_node_id)
        .ok_or_else(|| ReducerError::NodeNotFound(request.target_node_id.to_string()))?;
    let source_roles = crate::editor::ports::node_port_role_facts(source).map_err(|reason| {
        ReducerError::UnsupportedPortTopology {
            node_id: request.source_node_id.to_string(),
            reason,
        }
    })?;
    let target_roles = crate::editor::ports::node_port_role_facts(target).map_err(|reason| {
        ReducerError::UnsupportedPortTopology {
            node_id: request.target_node_id.to_string(),
            reason,
        }
    })?;
    if !target_roles.primary_input {
        return Err(ReducerError::RolePortNotFound {
            node_id: request.target_node_id.to_string(),
            role: crate::editor::ports::PRIMARY_INPUT_PORT_LABEL,
        });
    }
    let (has_output, output_role) = match request.connection_kind {
        ConnectionKind::Matched => (source_roles.matched_output, crate::editor::ports::MATCHED_OUTPUT_PORT_LABEL),
        ConnectionKind::Unmatched => (source_roles.unmatched_output, crate::editor::ports::UNMATCHED_OUTPUT_PORT_LABEL),
    };
    if !has_output {
        return Err(ReducerError::RolePortNotFound {
            node_id: request.source_node_id.to_string(),
            role: output_role,
        });
    }
    validate_connection_cycle(pipeline, request)?;
    let source_node_id = source.id.clone();
    let target = pipeline
        .node_mut(request.target_node_id)
        .ok_or_else(|| ReducerError::NodeNotFound(request.target_node_id.to_string()))?;
    target.input_source = match request.connection_kind {
        ConnectionKind::Matched => {
            crate::pipeline::input::InputSource::Node(source_node_id)
        }
        ConnectionKind::Unmatched => {
            crate::pipeline::input::InputSource::NodeUnmatched(source_node_id)
        }
    };
    Ok(())
}

pub fn reduce_move_node(
    pipeline: &mut crate::pipeline::PipelineSpec,
    node_id: &str,
    new_position: crate::editor::Position,
) -> Result<(), ReducerError> {
    if !new_position.x.is_finite() || !new_position.y.is_finite() {
        return Err(ReducerError::InvalidPosition {
            node_id: node_id.to_string(),
        });
    }
    let node = pipeline
        .node_mut(node_id)
        .ok_or_else(|| ReducerError::NodeNotFound(node_id.to_string()))?;
    node.position = Some(new_position);
    Ok(())
}

fn validate_connection_cycle(
    pipeline: &crate::pipeline::PipelineSpec,
    request: ConnectNodesRequest<'_>,
) -> Result<(), ReducerError> {
    // Include Join dependencies and expand each node once, even in imported cycles.
    let mut pending = alloc::vec![request.source_node_id];
    let mut visited = alloc::vec::Vec::with_capacity(pipeline.pipeline.len());
    while let Some(node_id) = pending.pop() {
        if node_id == request.target_node_id {
            return Err(ReducerError::WouldCreateCycle);
        }
        if visited.contains(&node_id) {
            continue;
        }
        visited.push(node_id);
        if let Some(node) = pipeline.node(node_id) {
            if let Some(source) = node.input_source.get_node_id() {
                pending.push(source);
            }
            if let Some(source) = node.join_source.as_ref().and_then(|source| source.get_node_id()) {
                pending.push(source);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
