//! Pure pipeline document codec and mutation-planning helpers.
//!
//! Automerge traversal and writes stay in the pipeline document shell. This
//! module only validates plain facts and returns deterministic mutation plans.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodePositionFacts {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeAddPlan {
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeUpdatePlan {
    pub node_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeAddFacts<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub position: Option<NodePositionFacts>,
    pub existing_node_ids: &'a [String],
    pub current_node_count: usize,
    pub max_node_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NodeIdentityFacts<'a> {
    id: &'a str,
    name: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeNameUpdateFacts<'a> {
    pub node_id: &'a str,
    pub name: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodePositionUpdateFacts<'a> {
    pub node_id: &'a str,
    pub position: NodePositionFacts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputSourceUpdateFacts<'a> {
    pub node_id: &'a str,
    pub source_node_id: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
pub enum PipelineCodecError {
    #[error("pipeline node id must not be empty")]
    EmptyNodeId,

    #[error("pipeline node '{node_id}' name must not be empty")]
    EmptyNodeName { node_id: String },

    #[error("pipeline node '{node_id}' position must be finite")]
    NonFinitePosition { node_id: String },

    #[error("pipeline node '{node_id}' already exists")]
    DuplicateNodeId { node_id: String },

    #[error("maximum pipeline nodes reached")]
    NodeCapacityExceeded,

    #[error("pipeline node '{node_id}' input source node id must not be empty")]
    EmptyInputSourceNodeId { node_id: String },
}

pub fn plan_add_node(facts: NodeAddFacts<'_>) -> Result<NodeAddPlan, PipelineCodecError> {
    validate_node_identity(NodeIdentityFacts {
        id: facts.id,
        name: facts.name,
    })?;
    validate_optional_position(facts.id, facts.position)?;
    if facts
        .existing_node_ids
        .iter()
        .any(|existing_id| existing_id == facts.id)
    {
        return Err(PipelineCodecError::DuplicateNodeId {
            node_id: facts.id.to_string(),
        });
    }
    if facts.current_node_count >= facts.max_node_count {
        return Err(PipelineCodecError::NodeCapacityExceeded);
    }

    debug_assert!(!facts.id.is_empty());
    debug_assert!(!facts.name.is_empty());
    Ok(NodeAddPlan {
        id: facts.id.to_string(),
    })
}

pub fn plan_node_name_update(
    facts: NodeNameUpdateFacts<'_>,
) -> Result<NodeUpdatePlan, PipelineCodecError> {
    if facts.name.is_empty() {
        return Err(PipelineCodecError::EmptyNodeName {
            node_id: facts.node_id.to_string(),
        });
    }
    Ok(NodeUpdatePlan {
        node_id: facts.node_id.to_string(),
    })
}

pub fn plan_node_position_update(
    facts: NodePositionUpdateFacts<'_>,
) -> Result<NodeUpdatePlan, PipelineCodecError> {
    validate_position(facts.node_id, facts.position)?;
    Ok(NodeUpdatePlan {
        node_id: facts.node_id.to_string(),
    })
}

pub fn plan_input_source_update(
    facts: InputSourceUpdateFacts<'_>,
) -> Result<NodeUpdatePlan, PipelineCodecError> {
    if facts.source_node_id == Some("") {
        return Err(PipelineCodecError::EmptyInputSourceNodeId {
            node_id: facts.node_id.to_string(),
        });
    }
    Ok(NodeUpdatePlan {
        node_id: facts.node_id.to_string(),
    })
}

fn validate_node_identity(facts: NodeIdentityFacts<'_>) -> Result<(), PipelineCodecError> {
    if facts.id.is_empty() {
        return Err(PipelineCodecError::EmptyNodeId);
    }
    if facts.name.is_empty() {
        return Err(PipelineCodecError::EmptyNodeName {
            node_id: facts.id.to_string(),
        });
    }
    Ok(())
}

fn validate_optional_position(
    node_id: &str,
    position: Option<NodePositionFacts>,
) -> Result<(), PipelineCodecError> {
    if let Some(position) = position {
        validate_position(node_id, position)?;
    }
    Ok(())
}

fn validate_position(node_id: &str, position: NodePositionFacts) -> Result<(), PipelineCodecError> {
    if !position.x.is_finite() || !position.y.is_finite() {
        return Err(PipelineCodecError::NonFinitePosition {
            node_id: node_id.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
#[path = "planning/tests.rs"]
mod tests;
