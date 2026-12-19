use super::*;

#[test]
fn reduce_connect_nodes_can_preserve_unmatched_connections() {
    let mut pipeline = sample_pipeline();
    pipeline
        .node_mut(SOURCE_NODE_ID)
        .unwrap()
        .transformations
        .push(crate::pipeline::TransformationSpec {
            type_name: "ConditionalSplit".to_string(),
            enabled: true,
            ..Default::default()
        });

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
        crate::pipeline::input::InputSource::NodeUnmatched(
            crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID")
        )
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
fn reduce_connect_nodes_rejects_reverse_and_self_cycles_without_mutation() {
    let mut pipeline = sample_pipeline();
    pipeline.node_mut(SOURCE_NODE_ID).unwrap().role =
        Some(crate::pipeline::NodeRoleKind::Transform);
    pipeline
        .node_mut(TARGET_NODE_ID)
        .unwrap()
        .transformations
        .push(crate::pipeline::TransformationSpec {
            type_name: "ConditionalSplit".to_string(),
            enabled: true,
            ..Default::default()
        });
    reduce_connect_nodes(
        &mut pipeline,
        ConnectNodesRequest {
            source_node_id: SOURCE_NODE_ID,
            target_node_id: TARGET_NODE_ID,
            connection_kind: ConnectionKind::Matched,
        },
    )
    .unwrap();
    let before = pipeline.clone();
    assert_eq!(
        reduce_connect_nodes(
            &mut pipeline,
            ConnectNodesRequest {
                source_node_id: TARGET_NODE_ID,
                target_node_id: SOURCE_NODE_ID,
                connection_kind: ConnectionKind::Unmatched,
            },
        ),
        Err(ReducerError::WouldCreateCycle)
    );
    assert_eq!(pipeline, before);
    assert_eq!(
        reduce_connect_nodes(
            &mut pipeline,
            ConnectNodesRequest {
                source_node_id: SOURCE_NODE_ID,
                target_node_id: SOURCE_NODE_ID,
                connection_kind: ConnectionKind::Matched,
            },
        ),
        Err(ReducerError::WouldCreateCycle)
    );
    assert_eq!(pipeline, before);
}

#[test]
fn reduce_connect_nodes_rejects_cycles_through_join_inputs() {
    let mut pipeline = sample_pipeline();
    pipeline.node_mut(SOURCE_NODE_ID).unwrap().role =
        Some(crate::pipeline::NodeRoleKind::Transform);
    pipeline.pipeline.push(crate::pipeline::NodeSpec::new(
        crate::pipeline::NodeId::try_from(ADDED_NODE_ID).expect("valid fixture ID"),
        ADDED_LABEL,
    ));
    pipeline
        .node_mut(ADDED_NODE_ID)
        .unwrap()
        .transformations
        .push(crate::pipeline::TransformationSpec {
            type_name: "Join".to_string(),
            enabled: true,
            ..Default::default()
        });
    pipeline.node_mut(ADDED_NODE_ID).unwrap().join_source =
        Some(crate::pipeline::InputSource::Node(
            crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID"),
        ));
    pipeline.node_mut(TARGET_NODE_ID).unwrap().input_source = crate::pipeline::InputSource::Node(
        crate::pipeline::NodeId::try_from(ADDED_NODE_ID).expect("valid fixture ID"),
    );
    let before = pipeline.clone();

    assert_eq!(
        reduce_connect_nodes(
            &mut pipeline,
            ConnectNodesRequest {
                source_node_id: TARGET_NODE_ID,
                target_node_id: SOURCE_NODE_ID,
                connection_kind: ConnectionKind::Matched,
            },
        ),
        Err(ReducerError::WouldCreateCycle)
    );
    assert_eq!(pipeline, before);
}
