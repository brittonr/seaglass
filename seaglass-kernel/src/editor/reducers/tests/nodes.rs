use super::*;

#[test]
fn reduce_add_connect_move_is_deterministic() {
    let mut first = sample_pipeline();
    let mut second = sample_pipeline();
    let mut added = crate::pipeline::NodeSpec::new(
        crate::pipeline::NodeId::try_from(ADDED_NODE_ID).expect("valid fixture ID"),
        ADDED_LABEL,
    );
    added.role = Some(crate::pipeline::NodeRoleKind::Transform);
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
        crate::pipeline::input::InputSource::Node(
            crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID")
        )
    );
    assert_eq!(
        first.node(ADDED_NODE_ID).unwrap().position,
        Some(moved_position)
    );
}
#[test]
fn reduce_add_node_rejects_duplicate_ids() {
    let mut pipeline = sample_pipeline();
    let duplicate = crate::pipeline::NodeSpec::new(
        crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID"),
        DUPLICATE_LABEL,
    );
    let result = reduce_add_node(&mut pipeline, duplicate);
    assert_eq!(
        result,
        Err(ReducerError::DuplicateNodeId(SOURCE_NODE_ID.to_string()))
    );
}

#[test]
fn reduce_add_node_rejects_invalid_positions_without_mutation() {
    let mut pipeline = sample_pipeline();
    let original = pipeline.clone();
    let mut invalid = crate::pipeline::NodeSpec::new(
        crate::pipeline::NodeId::try_from(ADDED_NODE_ID).expect("valid fixture ID"),
        ADDED_LABEL,
    );
    invalid.position = Some(crate::editor::Position::new(f32::NAN, FINITE_Y));
    assert_eq!(
        reduce_add_node(&mut pipeline, invalid),
        Err(ReducerError::InvalidPosition {
            node_id: ADDED_NODE_ID.to_string(),
        }),
    );
    assert_eq!(pipeline, original);
}

#[test]
fn reduce_add_node_rejects_empty_name_without_mutation() {
    let mut pipeline = sample_pipeline();
    let original = pipeline.clone();
    let mut unnamed = crate::pipeline::NodeSpec::new(
        crate::pipeline::NodeId::try_from(ADDED_NODE_ID).expect("valid fixture ID"),
        ADDED_LABEL,
    );
    unnamed.name.clear();

    assert_eq!(
        reduce_add_node(&mut pipeline, unnamed),
        Err(ReducerError::EmptyNodeName {
            node_id: ADDED_NODE_ID.to_string(),
        }),
    );
    assert_eq!(pipeline, original);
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
