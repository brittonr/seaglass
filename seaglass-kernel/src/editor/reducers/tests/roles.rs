use super::*;

#[test]
fn reduce_connect_nodes_rejects_unavailable_input_roles_atomically() {
    let mut pipeline = sample_pipeline();
    pipeline.pipeline.push(crate::pipeline::NodeSpec::new(
        crate::pipeline::NodeId::try_from(ADDED_NODE_ID).expect("valid fixture ID"),
        ADDED_LABEL,
    ));
    pipeline.node_mut(TARGET_NODE_ID).unwrap().input_source = crate::pipeline::InputSource::Node(
        crate::pipeline::NodeId::try_from(ADDED_NODE_ID).expect("valid fixture ID"),
    );

    for inferred in [false, true] {
        let target = pipeline.node_mut(TARGET_NODE_ID).unwrap();
        target.role = (!inferred).then_some(crate::pipeline::NodeRoleKind::Source);
        target.input_source = if inferred {
            crate::pipeline::InputSource::File
        } else {
            crate::pipeline::InputSource::Node(
                crate::pipeline::NodeId::try_from(ADDED_NODE_ID).expect("valid fixture ID"),
            )
        };
        let before = pipeline.clone();
        assert_eq!(
            reduce_connect_nodes(
                &mut pipeline,
                ConnectNodesRequest {
                    source_node_id: SOURCE_NODE_ID,
                    target_node_id: TARGET_NODE_ID,
                    connection_kind: ConnectionKind::Matched,
                }
            ),
            Err(ReducerError::RolePortNotFound {
                node_id: TARGET_NODE_ID.to_string(),
                role: crate::editor::PRIMARY_INPUT_PORT_LABEL,
            }),
        );
        assert_eq!(pipeline, before);
    }
}

#[test]
fn reduce_connect_nodes_rejects_unavailable_output_roles_atomically() {
    let mut pipeline = sample_pipeline();
    pipeline.pipeline.push(crate::pipeline::NodeSpec::new(
        crate::pipeline::NodeId::try_from(ADDED_NODE_ID).expect("valid fixture ID"),
        ADDED_LABEL,
    ));
    pipeline.node_mut(TARGET_NODE_ID).unwrap().input_source = crate::pipeline::InputSource::Node(
        crate::pipeline::NodeId::try_from(ADDED_NODE_ID).expect("valid fixture ID"),
    );
    for declared in [false, true] {
        let source = pipeline.node_mut(SOURCE_NODE_ID).unwrap();
        source.role = declared.then_some(crate::pipeline::NodeRoleKind::Sink);
        source.transformations.clear();
        if !declared {
            source
                .transformations
                .push(crate::pipeline::TransformationSpec {
                    type_name: "Export".to_string(),
                    enabled: true,
                    ..Default::default()
                });
        }
        let before = pipeline.clone();
        assert_eq!(
            reduce_connect_nodes(
                &mut pipeline,
                ConnectNodesRequest {
                    source_node_id: SOURCE_NODE_ID,
                    target_node_id: TARGET_NODE_ID,
                    connection_kind: ConnectionKind::Matched,
                }
            ),
            Err(ReducerError::RolePortNotFound {
                node_id: SOURCE_NODE_ID.to_string(),
                role: crate::editor::MATCHED_OUTPUT_PORT_LABEL,
            }),
        );
        assert_eq!(pipeline, before);
    }

    pipeline.node_mut(SOURCE_NODE_ID).unwrap().role = None;
    pipeline
        .node_mut(SOURCE_NODE_ID)
        .unwrap()
        .transformations
        .clear();
    let before = pipeline.clone();
    assert_eq!(
        reduce_connect_nodes(
            &mut pipeline,
            ConnectNodesRequest {
                source_node_id: SOURCE_NODE_ID,
                target_node_id: TARGET_NODE_ID,
                connection_kind: ConnectionKind::Unmatched,
            }
        ),
        Err(ReducerError::RolePortNotFound {
            node_id: SOURCE_NODE_ID.to_string(),
            role: crate::editor::UNMATCHED_OUTPUT_PORT_LABEL,
        }),
    );
    assert_eq!(pipeline, before);
}
