#[test]
fn raw_deserialization_rejects_invalid_port_ids_owners_and_counters() {
    let (graph, _, source, _, _) = graph_with_two_nodes(DATAFRAME_TAG);
    let valid = serde_json::to_value(&graph).unwrap();
    let mut cases = vec![];

    let mut zero_counter = valid.clone();
    zero_counter["next_port_id"] = 0.into();
    cases.push(zero_counter);

    let mut stale_counter = valid.clone();
    stale_counter["next_port_id"] = source.0.into();
    cases.push(stale_counter);

    let mut wrong_owner = valid.clone();
    wrong_owner["port_owner"][source.0.to_string()] = "node_2".into();
    cases.push(wrong_owner);

    let mut duplicate_port = valid.clone();
    duplicate_port["nodes"][TARGET_NODE_ID]["input_ports"][0]["id"] = source.0.into();
    cases.push(duplicate_port);

    let mut zero_port = valid.clone();
    zero_port["nodes"][SOURCE_NODE_ID]["output_ports"][0]["id"] = 0.into();
    cases.push(zero_port);

    let mut overflow = valid.clone();
    overflow["nodes"][SOURCE_NODE_ID]["output_ports"][0]["id"] = u64::MAX.into();
    overflow["port_owner"]
        .as_object_mut()
        .unwrap()
        .remove(&source.0.to_string());
    overflow["port_owner"][u64::MAX.to_string()] = SOURCE_NODE_ID.into();
    cases.push(overflow);

    let mut wrong_node_id = valid.clone();
    wrong_node_id["nodes"][SOURCE_NODE_ID]["node_id"] = TARGET_NODE_ID.into();
    cases.push(wrong_node_id);

    let mut wrong_direction = valid.clone();
    wrong_direction["nodes"][SOURCE_NODE_ID]["output_ports"][0]["direction"] = "Input".into();
    cases.push(wrong_direction);

    for (index, candidate) in cases.into_iter().enumerate() {
        assert!(
            serde_json::from_value::<EditorGraph>(candidate).is_err(),
            "malformed graph case {index} must fail"
        );
    }
}

#[test]
fn raw_deserialization_rejects_bad_edges_and_cycle() {
    let (mut graph, source_input, source_output, target_input, target_output) =
        graph_with_two_nodes(DATAFRAME_TAG);
    graph.add_edge(source_output, target_input).unwrap();
    let valid = serde_json::to_value(&graph).unwrap();
    let mut cases = vec![];
    let mut duplicate = valid.clone();
    duplicate["edges"]
        .as_array_mut()
        .unwrap()
        .push(valid["edges"][0].clone());
    cases.push(duplicate);

    let mut missing = valid.clone();
    missing["edges"][0]["source"] = 42_000.into();
    cases.push(missing);

    let mut direction = valid.clone();
    direction["edges"][0]["source"] = source_input.0.into();
    cases.push(direction);

    let mut incompatible = valid.clone();
    incompatible["nodes"][TARGET_NODE_ID]["input_ports"][0]["type_tag"] = TEXT_TAG.into();
    cases.push(incompatible);

    let mut cycle = valid.clone();
    cycle["edges"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "source": target_output, "target": source_input
        }));
    cases.push(cycle);
    for (index, candidate) in cases.into_iter().enumerate() {
        assert!(
            serde_json::from_value::<EditorGraph>(candidate).is_err(),
            "invalid edge case {index} must fail"
        );
    }
}

#[test]
fn raw_deserialization_respects_capacity_and_preserves_monotonic_ids() {
    let (mut graph, _, source, target, _) = graph_with_two_nodes(DATAFRAME_TAG);
    graph.add_edge(source, target).unwrap();
    let valid = serde_json::to_value(&graph).unwrap();
    let imported: EditorGraph = serde_json::from_value(valid.clone()).unwrap();
    assert_eq!(serde_json::to_value(&imported).unwrap(), valid);
    let mut over_nodes = valid.clone();
    let template = valid["nodes"][SOURCE_NODE_ID].clone();
    for index in 0..=super::mutation::MAX_NODES {
        let node_id = alloc::format!("extra_{index}");
        let mut node = template.clone();
        node["node_id"] = node_id.clone().into();
        node["input_ports"] = serde_json::json!([]);
        node["output_ports"] = serde_json::json!([]);
        over_nodes["nodes"]
            .as_object_mut()
            .unwrap()
            .insert(node_id, node);
    }
    assert!(serde_json::from_value::<EditorGraph>(over_nodes).is_err());

    let mut over_edges = valid.clone();
    let edge = valid["edges"][0].clone();
    over_edges["edges"] = serde_json::Value::Array(
        (0..=super::mutation::MAX_EDGES)
            .map(|_| edge.clone())
            .collect(),
    );
    assert!(serde_json::from_value::<EditorGraph>(over_edges).is_err());

    let mut elevated_counter = valid;
    elevated_counter["next_port_id"] = 1000.into();
    let mut imported: EditorGraph = serde_json::from_value(elevated_counter).unwrap();
    imported
        .add_node(
            "later",
            "Later",
            &[],
            &[crate::editor::PortSpec::new("out", DATAFRAME_TAG)],
        )
        .unwrap();
    assert_eq!(imported.node("later").unwrap().output_ports[0].id.0, 1000);
}

#[test]
fn raw_deserialization_rejects_duplicate_node_map_keys() {
    let mut graph = EditorGraph::new();
    graph.add_node("same", "Same", &[], &[]).unwrap();
    let node = serde_json::to_string(graph.node("same").unwrap()).unwrap();
    let raw = alloc::format!(
        r#"{{"nodes":{{"same":{node},"same":{node}}},"edges":[],"next_port_id":1,"port_owner":{{}}}}"#
    );
    assert!(serde_json::from_str::<EditorGraph>(&raw).is_err());
}

#[test]
fn exhausted_port_counter_rejects_new_ports_without_mutation() {
    let mut json = serde_json::to_value(EditorGraph::new()).unwrap();
    json["next_port_id"] = u64::MAX.into();
    let mut graph: EditorGraph = serde_json::from_value(json).unwrap();
    let error = graph.add_node(
        "too_late",
        "Too late",
        &[],
        &[crate::editor::PortSpec::new("out", DATAFRAME_TAG)],
    );
    assert_eq!(
        error,
        Err(GraphError::CapacityExceeded("port IDs exhausted"))
    );
    assert_eq!(graph.node_count(), 0);
}

#[test]
fn mutable_nonfinite_graph_position_fails_integrity_and_serialization() {
    let mut graph = EditorGraph::new();
    graph
        .add_node(SOURCE_NODE_ID, SOURCE_LABEL, &[], &[])
        .unwrap();
    graph.node_mut(SOURCE_NODE_ID).unwrap().x = f32::NAN;
    assert_eq!(
        graph.validate_integrity(),
        Err(GraphError::InvalidGraph("node position must be finite"))
    );
    assert!(
        serde_json::to_string(&graph)
            .unwrap_err()
            .to_string()
            .contains("node position must be finite")
    );
    graph.node_mut(SOURCE_NODE_ID).unwrap().x = SOURCE_X;
    graph.node_mut(SOURCE_NODE_ID).unwrap().y = f32::INFINITY;
    assert_eq!(
        graph.validate_integrity(),
        Err(GraphError::InvalidGraph("node position must be finite"))
    );
    assert!(serde_json::to_value(&graph).is_err());
    graph.node_mut(SOURCE_NODE_ID).unwrap().y = SOURCE_Y;
    assert!(graph.validate_integrity().is_ok());
    assert_eq!(
        serde_json::to_value(&graph).unwrap()["nodes"][SOURCE_NODE_ID]["x"],
        SOURCE_X
    );
}

#[test]
fn mutable_node_invariants_are_checked_before_serializing_graphs() {
    let (mut graph, _, source, target, _) = graph_with_two_nodes(DATAFRAME_TAG);
    graph.add_edge(source, target).unwrap();
    let json = serde_json::to_string(&graph).unwrap();
    let restored: EditorGraph = serde_json::from_str(&json).unwrap();
    assert_eq!(restored.edges(), graph.edges());
    assert_eq!(restored.port_owner(target), Some(TARGET_NODE_ID));

    graph.node_mut(TARGET_NODE_ID).unwrap().input_ports[0].id = crate::editor::PortId(999);
    assert!(serde_json::to_string(&graph).is_err());
    graph.node_mut(TARGET_NODE_ID).unwrap().input_ports[0].id = target;

    graph.node_mut(TARGET_NODE_ID).unwrap().input_ports[0].type_tag = TEXT_TAG.to_string();
    assert!(serde_json::to_string(&graph).is_err());
    graph.node_mut(TARGET_NODE_ID).unwrap().input_ports[0].type_tag = DATAFRAME_TAG.to_string();

    graph.node_mut(TARGET_NODE_ID).unwrap().node_id = "renamed".to_string();
    assert!(serde_json::to_string(&graph).is_err());
}
