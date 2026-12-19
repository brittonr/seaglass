#[test]
fn graph_from_pipeline_spec_builds_expected_edge() {
    let mut pipeline = sample_pipeline();
    reduce_connect_nodes(
        &mut pipeline,
        ConnectNodesRequest {
            source_node_id: SOURCE_NODE_ID,
            target_node_id: TARGET_NODE_ID,
            connection_kind: ConnectionKind::Matched,
        },
    )
    .unwrap();
    let graph = EditorGraph::try_from_pipeline_spec(&pipeline).expect("connected graph projects");
    assert_eq!(graph.node_count(), EXPECTED_TWO_NODES);
    assert_eq!(graph.edge_count(), EXPECTED_ONE_EDGE);
    assert!(graph.node(SOURCE_NODE_ID).is_some());
    assert!(graph.node(TARGET_NODE_ID).is_some());
}

#[test]
fn pipeline_projection_preserves_join_and_split_roles() {
    let mut pipeline = sample_pipeline();
    let source = pipeline
        .node_mut(SOURCE_NODE_ID)
        .expect("source node should exist");
    source
        .transformations
        .push(transformation(CONDITIONAL_SPLIT_TRANSFORMATION));
    let target = pipeline
        .node_mut(TARGET_NODE_ID)
        .expect("target node should exist");
    target.input_source = crate::pipeline::InputSource::Node(
        crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID"),
    );
    target.join_source = Some(crate::pipeline::InputSource::NodeUnmatched(
        crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID"),
    ));
    target
        .transformations
        .push(transformation(JOIN_TRANSFORMATION));

    let graph = EditorGraph::try_from_pipeline_spec(&pipeline)
        .expect("supported role topology should project");
    let source = graph.node(SOURCE_NODE_ID).expect("source graph node");
    let target = graph.node(TARGET_NODE_ID).expect("target graph node");

    assert_eq!(source.output_ports.len(), EXPECTED_TWO_PORTS);
    assert_eq!(target.input_ports.len(), EXPECTED_TWO_PORTS);
    assert_eq!(
        source.output_ports[FIRST_PORT_INDEX].label,
        crate::editor::MATCHED_OUTPUT_PORT_LABEL
    );
    assert_eq!(
        source.output_ports[SECOND_PORT_INDEX].label,
        crate::editor::UNMATCHED_OUTPUT_PORT_LABEL
    );
    assert_eq!(
        target.input_ports[FIRST_PORT_INDEX].label,
        crate::editor::PRIMARY_INPUT_PORT_LABEL
    );
    assert_eq!(
        target.input_ports[SECOND_PORT_INDEX].label,
        crate::editor::JOIN_INPUT_PORT_LABEL
    );
    assert_eq!(graph.edge_count(), EXPECTED_TWO_EDGES);
}

#[test]
fn pipeline_projection_rejects_join_source_without_join_role() {
    let mut pipeline = sample_pipeline();
    let target = pipeline
        .node_mut(TARGET_NODE_ID)
        .expect("target node should exist");
    target.join_source = Some(crate::pipeline::InputSource::Node(
        crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID"),
    ));

    let error = EditorGraph::try_from_pipeline_spec(&pipeline)
        .expect_err("contradictory join facts should fail before graph mutation");

    assert!(matches!(
        error,
        GraphError::UnsupportedPortTopology { node_id, .. } if node_id == TARGET_NODE_ID
    ));
}

#[test]
fn pipeline_projection_rejects_forged_unmatched_source_role() {
    let mut pipeline = sample_pipeline();
    let target = pipeline
        .node_mut(TARGET_NODE_ID)
        .expect("target node should exist");
    target.input_source = crate::pipeline::InputSource::NodeUnmatched(
        crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID"),
    );

    let error = EditorGraph::try_from_pipeline_spec(&pipeline)
        .expect_err("missing unmatched source port should fail closed");

    assert_eq!(
        error,
        GraphError::RolePortNotFound {
            node_id: SOURCE_NODE_ID.to_string(),
            role: crate::editor::UNMATCHED_OUTPUT_PORT_LABEL,
        }
    );
}

#[test]
fn pipeline_projection_rejects_duplicate_ids_instead_of_replacing_nodes() {
    let mut pipeline = sample_pipeline();
    pipeline.pipeline.push(crate::pipeline::NodeSpec::new(
        crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID"),
        "Duplicate Source",
    ));

    let error = EditorGraph::try_from_pipeline_spec(&pipeline)
        .expect_err("duplicate IDs must not replace earlier projected nodes");
    assert_eq!(
        error,
        GraphError::DuplicateNodeId(SOURCE_NODE_ID.to_string())
    );
}

#[test]
fn inferred_source_and_export_sink_project_only_executable_ports() {
    let mut pipeline = sample_pipeline();
    pipeline.node_mut(SOURCE_NODE_ID).unwrap().input_source = crate::pipeline::InputSource::File;
    let sink = pipeline.node_mut(TARGET_NODE_ID).unwrap();
    sink.input_source = crate::pipeline::InputSource::Node(
        crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID"),
    );
    sink.transformations.push(transformation("Export"));
    sink.transformations
        .push(transformation(CONDITIONAL_SPLIT_TRANSFORMATION));

    let graph =
        EditorGraph::try_from_pipeline_spec(&pipeline).expect("inferred source-to-sink graph");
    let source = graph.node(SOURCE_NODE_ID).unwrap();
    let sink = graph.node(TARGET_NODE_ID).unwrap();
    assert!(source.input_ports.is_empty());
    assert_eq!(source.output_ports.len(), 1);
    assert_eq!(sink.input_ports.len(), 1);
    assert!(sink.output_ports.is_empty());
    assert_eq!(graph.edge_count(), EXPECTED_ONE_EDGE);

    pipeline.node_mut(TARGET_NODE_ID).unwrap().role = Some(crate::pipeline::NodeRoleKind::Sink);
    let declared_graph =
        EditorGraph::try_from_pipeline_spec(&pipeline).expect("declared export sink projects");
    let declared_sink = declared_graph.node(TARGET_NODE_ID).unwrap();
    assert_eq!(declared_sink.input_ports.len(), 1);
    assert!(declared_sink.output_ports.is_empty());
    assert_eq!(declared_graph.edge_count(), EXPECTED_ONE_EDGE);

    pipeline.node_mut(TARGET_NODE_ID).unwrap().role = None;

    pipeline.node_mut(TARGET_NODE_ID).unwrap().transformations[0].enabled = false;
    let graph = EditorGraph::try_from_pipeline_spec(&pipeline).expect("disabled Export emits rows");
    assert_eq!(
        graph.node(TARGET_NODE_ID).unwrap().output_ports.len(),
        EXPECTED_TWO_PORTS
    );
}

#[test]
fn declared_terminal_roles_project_only_execution_ports() {
    let mut pipeline = sample_pipeline();
    pipeline.node_mut(SOURCE_NODE_ID).unwrap().role = Some(crate::pipeline::NodeRoleKind::Source);
    pipeline.node_mut(TARGET_NODE_ID).unwrap().role = Some(crate::pipeline::NodeRoleKind::Sink);
    pipeline.node_mut(TARGET_NODE_ID).unwrap().input_source = crate::pipeline::InputSource::Node(
        crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID"),
    );
    let graph = EditorGraph::try_from_pipeline_spec(&pipeline).expect("valid source-to-sink graph");
    assert!(graph.node(SOURCE_NODE_ID).unwrap().input_ports.is_empty());
    assert_eq!(graph.node(SOURCE_NODE_ID).unwrap().output_ports.len(), 1);
    assert_eq!(graph.node(TARGET_NODE_ID).unwrap().input_ports.len(), 1);
    assert!(graph.node(TARGET_NODE_ID).unwrap().output_ports.is_empty());
    assert_eq!(graph.edge_count(), EXPECTED_ONE_EDGE);
}

#[test]
fn declared_source_does_not_advertise_split_ports_it_cannot_execute() {
    let mut pipeline = sample_pipeline();
    let source = pipeline.node_mut(SOURCE_NODE_ID).unwrap();
    source.role = Some(crate::pipeline::NodeRoleKind::Source);
    source
        .transformations
        .push(transformation("ConditionalSplit"));
    assert!(matches!(
        EditorGraph::try_from_pipeline_spec(&pipeline),
        Err(GraphError::UnsupportedPortTopology { .. }),
    ));
}

#[test]
fn declared_sink_cannot_act_as_join_output() {
    let mut pipeline = sample_pipeline();
    pipeline.node_mut(SOURCE_NODE_ID).unwrap().role = Some(crate::pipeline::NodeRoleKind::Sink);
    let target = pipeline.node_mut(TARGET_NODE_ID).unwrap();
    target.join_source = Some(crate::pipeline::InputSource::Node(
        crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID"),
    ));
    target
        .transformations
        .push(transformation(JOIN_TRANSFORMATION));
    assert_eq!(
        EditorGraph::try_from_pipeline_spec(&pipeline).unwrap_err(),
        GraphError::RolePortNotFound {
            node_id: SOURCE_NODE_ID.to_string(),
            role: crate::editor::MATCHED_OUTPUT_PORT_LABEL,
        }
    );
}

#[test]
fn pipeline_projection_rejects_nonfinite_coordinates_and_preserves_finite_positions() {
    let mut pipeline = sample_pipeline();
    let projected = EditorGraph::try_from_pipeline_spec(&pipeline).unwrap();
    assert_eq!(projected.node(SOURCE_NODE_ID).unwrap().x, SOURCE_X);
    assert_eq!(projected.node(SOURCE_NODE_ID).unwrap().y, SOURCE_Y);
    for (x, y) in [
        (f32::NAN, SOURCE_Y),
        (SOURCE_X, f32::INFINITY),
        (f32::NEG_INFINITY, SOURCE_Y),
    ] {
        pipeline.node_mut(SOURCE_NODE_ID).unwrap().position = Some(Position::new(x, y));
        assert_eq!(
            EditorGraph::try_from_pipeline_spec(&pipeline).unwrap_err(),
            GraphError::InvalidGraph("node position must be finite"),
        );
    }
}
