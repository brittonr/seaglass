#[test]
fn graph_add_edge_accepts_compatible_ports() {
    let (mut graph, _source_input, source_output, target_input, _target_output) =
        graph_with_two_nodes(DATAFRAME_TAG);

    graph.add_edge(source_output, target_input).unwrap();

    assert_eq!(graph.edge_count(), EXPECTED_ONE_EDGE);
    assert_eq!(
        graph.edges()[FIRST_PORT_INDEX],
        Edge {
            source: source_output,
            target: target_input,
        }
    );
}

#[test]
fn graph_rejects_self_loops() {
    let mut graph = EditorGraph::new();
    let inputs = [crate::editor::PortSpec::new(INPUT_LABEL, DATAFRAME_TAG)];
    let outputs = [crate::editor::PortSpec::new(OUTPUT_LABEL, DATAFRAME_TAG)];
    graph
        .add_node(SOURCE_NODE_ID, SOURCE_LABEL, &inputs, &outputs)
        .unwrap();
    let source = graph.node(SOURCE_NODE_ID).unwrap().output_ports[FIRST_PORT_INDEX].id;
    let target = graph.node(SOURCE_NODE_ID).unwrap().input_ports[FIRST_PORT_INDEX].id;
    let result = graph.add_edge(source, target);
    assert_eq!(result, Err(GraphError::SelfLoop));
}

#[test]
fn graph_rejects_missing_ports() {
    let mut graph = EditorGraph::new();
    let result = graph.add_edge(MISSING_SOURCE_PORT, MISSING_TARGET_PORT);
    assert_eq!(result, Err(GraphError::PortNotFound(MISSING_SOURCE_PORT)));
}

#[test]
fn graph_rejects_wrong_port_direction() {
    let (mut graph, source_input, _source_output, _target_input, target_output) =
        graph_with_two_nodes(DATAFRAME_TAG);
    let result = graph.add_edge(source_input, target_output);
    assert_eq!(result, Err(GraphError::WrongDirection));
}

#[test]
fn graph_rejects_incompatible_connections() {
    let (mut graph, _source_input, source_output, target_input, _target_output) =
        graph_with_two_nodes(TEXT_TAG);
    let result = graph.add_edge(source_output, target_input);
    assert_eq!(
        result,
        Err(GraphError::IncompatibleTypes {
            source_tag: DATAFRAME_TAG.to_string(),
            target_tag: TEXT_TAG.to_string(),
        })
    );
}

#[test]
fn graph_rejects_cycles() {
    let (mut graph, _source_input, source_output, target_input, target_output) =
        graph_with_two_nodes(DATAFRAME_TAG);
    let cycle_inputs = [crate::editor::PortSpec::new(INPUT_LABEL, DATAFRAME_TAG)];
    let cycle_outputs = [crate::editor::PortSpec::new(OUTPUT_LABEL, DATAFRAME_TAG)];
    graph
        .add_node(CYCLE_NODE_ID, CYCLE_LABEL, &cycle_inputs, &cycle_outputs)
        .unwrap();
    let (source_input, cycle_input, cycle_output) = graph_cycle_ports(&graph);
    graph.add_edge(source_output, target_input).unwrap();
    graph.add_edge(target_output, cycle_input).unwrap();
    let result = graph.add_edge(cycle_output, source_input);
    assert_eq!(result, Err(GraphError::WouldCycle));
}

#[test]
fn graph_rejects_exact_duplicate_edge_without_mutating() {
    let (mut graph, _, source, target, _) = graph_with_two_nodes(DATAFRAME_TAG);
    graph.add_edge(source, target).unwrap();
    assert_eq!(
        graph.add_edge(source, target),
        Err(GraphError::DuplicateEdge { source, target })
    );
    assert_eq!(graph.edge_count(), EXPECTED_ONE_EDGE);
}

#[test]
fn graph_rejects_another_source_to_occupied_target_in_mutation_and_raw_graphs() {
    let (mut graph, _, first_source, target, _) = graph_with_two_nodes(DATAFRAME_TAG);
    graph
        .add_node(
            CYCLE_NODE_ID,
            CYCLE_LABEL,
            &[],
            &[crate::editor::PortSpec::new(OUTPUT_LABEL, DATAFRAME_TAG)],
        )
        .unwrap();
    let other_source = graph.node(CYCLE_NODE_ID).unwrap().output_ports[0].id;
    graph.add_edge(first_source, target).unwrap();
    assert_eq!(
        graph.add_edge(other_source, target),
        Err(GraphError::OccupiedTarget {
            target,
            existing_source: first_source,
        }),
    );
    assert_eq!(
        graph.edges(),
        &[Edge {
            source: first_source,
            target
        }]
    );
    assert!(graph.validate_integrity().is_ok());

    let mut raw = serde_json::to_value(&graph).unwrap();
    raw["edges"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "source": other_source, "target": target,
        }));
    assert!(serde_json::from_value::<EditorGraph>(raw).is_err());

    graph.edges.push(Edge {
        source: other_source,
        target,
    });
    assert_eq!(
        graph.validate_integrity(),
        Err(GraphError::OccupiedTarget {
            target,
            existing_source: first_source,
        }),
    );
}

#[test]
fn replace_edge_preserves_old_connection_on_failed_replacement() {
    let (mut graph, _, old_source, target, _) = graph_with_two_nodes(DATAFRAME_TAG);
    graph
        .add_node(
            CYCLE_NODE_ID,
            CYCLE_LABEL,
            &[],
            &[crate::editor::PortSpec::new(OUTPUT_LABEL, TEXT_TAG)],
        )
        .unwrap();
    let new_source = graph.node(CYCLE_NODE_ID).unwrap().output_ports[0].id;
    graph.add_edge(old_source, target).unwrap();
    assert_eq!(
        graph.replace_edge(new_source, target),
        Err(GraphError::IncompatibleTypes {
            source_tag: TEXT_TAG.to_string(),
            target_tag: DATAFRAME_TAG.to_string(),
        }),
    );
    assert_eq!(
        graph.edges(),
        &[Edge {
            source: old_source,
            target
        }]
    );
    assert!(graph.validate_integrity().is_ok());
    assert_eq!(
        graph.replace_edge(old_source, target),
        Err(GraphError::DuplicateEdge {
            source: old_source,
            target
        }),
    );

    graph
        .set_compatibility(alloc::boxed::Box::new(
            crate::editor::seaglass_compatibility,
        ))
        .unwrap();
    graph.node_mut(CYCLE_NODE_ID).unwrap().output_ports[0].type_tag = "any".to_string();
    graph.replace_edge(new_source, target).unwrap();
    assert_eq!(
        graph.edges(),
        &[Edge {
            source: new_source,
            target
        }]
    );
    assert!(graph.validate_integrity().is_ok());
}

#[test]
fn blank_graph_node_id_is_rejected_without_changing_graph() {
    let (mut graph, _, source, target, _) = graph_with_two_nodes(DATAFRAME_TAG);
    graph.add_edge(source, target).unwrap();
    let original = serde_json::to_value(&graph).unwrap();
    for invalid in ["", " \t"] {
        assert_eq!(
            graph.add_node(invalid, "Invalid", &[], &[]),
            Err(GraphError::InvalidGraph("node ID must not be empty")),
        );
        assert_eq!(serde_json::to_value(&graph).unwrap(), original);
    }
}

#[test]
fn replacement_at_capacity_preserves_count_and_failed_preflight_keeps_original() {
    let mut graph = EditorGraph::new();
    for index in 0..super::mutation::MAX_NODES {
        graph
            .add_node(alloc::format!("node_{index}"), "Original", &[], &[])
            .unwrap();
    }
    assert_eq!(
        graph.add_node("overflow", "Overflow", &[], &[]),
        Err(GraphError::CapacityExceeded("maximum nodes reached")),
    );
    graph
        .add_node(
            "node_0",
            "Replacement",
            &[],
            &[crate::editor::PortSpec::new("out", DATAFRAME_TAG)],
        )
        .unwrap();
    assert_eq!(graph.node_count(), super::mutation::MAX_NODES as u64);
    assert_eq!(graph.node("node_0").unwrap().label, "Replacement");
    assert_eq!(graph.node("node_0").unwrap().output_ports.len(), 1);
    assert!(graph.node("overflow").is_none());
    assert!(graph.validate_integrity().is_ok());

    let mut json = serde_json::to_value(EditorGraph::new()).unwrap();
    json["next_port_id"] = u64::MAX.into();
    let mut exhausted: EditorGraph = serde_json::from_value(json).unwrap();
    exhausted
        .add_node("original", "Original", &[], &[])
        .unwrap();
    assert_eq!(
        exhausted.add_node(
            "original",
            "Replacement",
            &[crate::editor::PortSpec::new("in", DATAFRAME_TAG)],
            &[]
        ),
        Err(GraphError::CapacityExceeded("port IDs exhausted")),
    );
    assert_eq!(exhausted.node("original").unwrap().label, "Original");
    assert!(exhausted.validate_integrity().is_ok());
}
