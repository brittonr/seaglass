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
    NodeNotFound(alloc::string::String),
    InvalidPosition { node_id: alloc::string::String },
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
            Self::NodeNotFound(node_id) => write!(f, "node {node_id} not found"),
            Self::InvalidPosition { node_id } => {
                write!(f, "node {node_id} position must be finite")
            }
        }
    }
}

pub fn reduce_add_node(
    pipeline: &mut crate::pipeline::PipelineSpec,
    node: crate::pipeline::NodeSpec,
) -> Result<(), ReducerError> {
    if pipeline.has_node(&node.id) {
        return Err(ReducerError::DuplicateNodeId(node.id));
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
    if !pipeline.has_node(request.source_node_id) {
        return Err(ReducerError::NodeNotFound(
            request.source_node_id.to_string(),
        ));
    }
    let target = pipeline
        .node_mut(request.target_node_id)
        .ok_or_else(|| ReducerError::NodeNotFound(request.target_node_id.to_string()))?;
    target.input_source = match request.connection_kind {
        ConnectionKind::Matched => {
            crate::pipeline::input::InputSource::Node(request.source_node_id.to_string())
        }
        ConnectionKind::Unmatched => {
            crate::pipeline::input::InputSource::NodeUnmatched(request.source_node_id.to_string())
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

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use alloc::vec;

    const CREATED_AT: &str = "";
    const SOURCE_NODE_ID: &str = "node_1";
    const TARGET_NODE_ID: &str = "node_2";
    const ADDED_NODE_ID: &str = "node_3";
    const MISSING_NODE_ID: &str = "missing";
    const SOURCE_LABEL: &str = "Source";
    const TARGET_LABEL: &str = "Target";
    const ADDED_LABEL: &str = "Third";
    const DUPLICATE_LABEL: &str = "Duplicate";
    const SOURCE_X: f32 = 10.0;
    const SOURCE_Y: f32 = 20.0;
    const MOVED_X: f32 = 120.0;
    const MOVED_Y: f32 = 240.0;
    const FINITE_Y: f32 = 1.0;

    fn sample_pipeline() -> crate::pipeline::PipelineSpec {
        let mut pipeline = crate::pipeline::PipelineSpec::new(CREATED_AT.to_string());
        let mut source = crate::pipeline::NodeSpec::new(SOURCE_NODE_ID, SOURCE_LABEL);
        source.position = Some(crate::editor::Position::new(SOURCE_X, SOURCE_Y));
        let target = crate::pipeline::NodeSpec::new(TARGET_NODE_ID, TARGET_LABEL);
        pipeline.pipeline = vec![source, target];
        pipeline
    }

    #[test]
    fn reduce_add_connect_move_is_deterministic() {
        let mut first = sample_pipeline();
        let mut second = sample_pipeline();
        let added = crate::pipeline::NodeSpec::new(ADDED_NODE_ID, ADDED_LABEL);
        let moved_position = crate::editor::Position::new(MOVED_X, MOVED_Y);

        reduce_add_node(&mut first, added.clone()).unwrap();
        reduce_connect_nodes(
            &mut first,
            ConnectNodesRequest {
                source_node_id: SOURCE_NODE_ID,
                target_node_id: ADDED_NODE_ID,
                connection_kind: ConnectionKind::Matched,
            },
        )
        .unwrap();
        reduce_move_node(&mut first, ADDED_NODE_ID, moved_position).unwrap();

        reduce_add_node(&mut second, added).unwrap();
        reduce_connect_nodes(
            &mut second,
            ConnectNodesRequest {
                source_node_id: SOURCE_NODE_ID,
                target_node_id: ADDED_NODE_ID,
                connection_kind: ConnectionKind::Matched,
            },
        )
        .unwrap();
        reduce_move_node(&mut second, ADDED_NODE_ID, moved_position).unwrap();

        assert_eq!(first, second);
        assert_eq!(
            first.node(ADDED_NODE_ID).unwrap().input_source,
            crate::pipeline::input::InputSource::Node(SOURCE_NODE_ID.to_string())
        );
        assert_eq!(
            first.node(ADDED_NODE_ID).unwrap().position,
            Some(moved_position)
        );
    }

    #[test]
    fn reduce_connect_nodes_can_preserve_unmatched_connections() {
        let mut pipeline = sample_pipeline();

        reduce_connect_nodes(
            &mut pipeline,
            ConnectNodesRequest {
                source_node_id: SOURCE_NODE_ID,
                target_node_id: TARGET_NODE_ID,
                connection_kind: ConnectionKind::Unmatched,
            },
        )
        .unwrap();

        assert_eq!(
            pipeline.node(TARGET_NODE_ID).unwrap().input_source,
            crate::pipeline::input::InputSource::NodeUnmatched(SOURCE_NODE_ID.to_string())
        );
    }

    #[test]
    fn reduce_add_node_rejects_duplicate_ids() {
        let mut pipeline = sample_pipeline();
        let duplicate = crate::pipeline::NodeSpec::new(SOURCE_NODE_ID, DUPLICATE_LABEL);
        let result = reduce_add_node(&mut pipeline, duplicate);
        assert_eq!(
            result,
            Err(ReducerError::DuplicateNodeId(SOURCE_NODE_ID.to_string()))
        );
    }

    #[test]
    fn reduce_connect_nodes_requires_existing_source_and_target() {
        let mut pipeline = sample_pipeline();
        let missing_source = reduce_connect_nodes(
            &mut pipeline,
            ConnectNodesRequest {
                source_node_id: MISSING_NODE_ID,
                target_node_id: TARGET_NODE_ID,
                connection_kind: ConnectionKind::Matched,
            },
        );
        let missing_target = reduce_connect_nodes(
            &mut pipeline,
            ConnectNodesRequest {
                source_node_id: SOURCE_NODE_ID,
                target_node_id: MISSING_NODE_ID,
                connection_kind: ConnectionKind::Matched,
            },
        );
        assert_eq!(
            missing_source,
            Err(ReducerError::NodeNotFound(MISSING_NODE_ID.to_string()))
        );
        assert_eq!(
            missing_target,
            Err(ReducerError::NodeNotFound(MISSING_NODE_ID.to_string()))
        );
    }

    #[test]
    fn reduce_move_node_rejects_non_finite_positions() {
        let mut pipeline = sample_pipeline();
        let result = reduce_move_node(
            &mut pipeline,
            TARGET_NODE_ID,
            crate::editor::Position::new(f32::NAN, FINITE_Y),
        );
        assert_eq!(
            result,
            Err(ReducerError::InvalidPosition {
                node_id: TARGET_NODE_ID.to_string(),
            })
        );
    }
}
