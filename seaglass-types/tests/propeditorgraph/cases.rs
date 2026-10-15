use super::*;

#[hegel::test]
fn self_loop_rejected(tc: hegel::TestCase) {
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    let id = tc.draw(node_id_gen());
    let inputs = [seaglass_types::pipeline::port::PortSpec::new(
        "in",
        "dataframe",
    )];
    let outputs = [seaglass_types::pipeline::port::PortSpec::new(
        "out",
        "dataframe",
    )];

    let add_result = graph.add_node(&id, "label", &inputs, &outputs);
    assert!(add_result.is_ok(), "self-loop fixture node should be added");

    let Some(source_connector) = require_output_port_id(&graph, &id) else {
        return;
    };
    let Some(target_connector) = require_input_port_id(&graph, &id) else {
        return;
    };

    let result = graph.add_edge(source_connector, target_connector);
    assert!(
        matches!(
            result,
            Err(seaglass_types::pipeline::editor_graph::GraphError::SelfLoop)
        ),
        "connecting a node to itself should fail with SelfLoop"
    );
}

#[hegel::test]
fn remove_node_removes_edges(tc: hegel::TestCase) {
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    let node_count = tc.draw(
        integers::<u32>()
            .min_value(MIN_CHAIN_LENGTH)
            .max_value(MAX_CHAIN_LENGTH),
    );
    let inputs = [seaglass_types::pipeline::port::PortSpec::new(
        "in",
        "dataframe",
    )];
    let outputs = [seaglass_types::pipeline::port::PortSpec::new(
        "out",
        "dataframe",
    )];

    for node_index in 0..node_count {
        let add_result = graph.add_node(
            format!("n{node_index}"),
            format!("N{node_index}"),
            &inputs,
            &outputs,
        );
        assert!(add_result.is_ok(), "chain fixture node should be added");
    }
    let edge_count = node_count.saturating_sub(1);
    for source_node_index in 0..edge_count {
        let target_node_index = source_node_index.saturating_add(1);
        let source_node_id = format!("n{source_node_index}");
        let target_node_id = format!("n{target_node_index}");
        let Some(source_connector) = require_output_port_id(&graph, &source_node_id) else {
            return;
        };
        let Some(target_connector) = require_input_port_id(&graph, &target_node_id) else {
            return;
        };
        let add_edge_result = graph.add_edge(source_connector, target_connector);
        assert!(add_edge_result.is_ok(), "chain edge should be added");
    }

    let edges_before = graph.edge_count();
    let middle_node_index = node_count / MIDDLE_NODE_DIVISOR;
    let middle_node_id = format!("n{middle_node_index}");
    let remove_result = graph.remove_node(&middle_node_id);
    assert!(remove_result.is_ok(), "middle chain node should be removed");

    assert!(
        graph.edge_count() < edges_before,
        "removing a connected node should reduce edge count"
    );
    assert!(
        graph.node(&middle_node_id).is_none(),
        "removed node should not be findable"
    );
}

#[hegel::test]
fn cycle_rejected_in_chain(tc: hegel::TestCase) {
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    let node_count = tc.draw(
        integers::<u32>()
            .min_value(MIN_CYCLE_CHAIN_LENGTH)
            .max_value(MAX_CYCLE_CHAIN_LENGTH),
    );
    let inputs = [seaglass_types::pipeline::port::PortSpec::new(
        "in",
        "dataframe",
    )];
    let outputs = [seaglass_types::pipeline::port::PortSpec::new(
        "out",
        "dataframe",
    )];

    for node_index in 0..node_count {
        let add_result = graph.add_node(
            format!("n{node_index}"),
            format!("N{node_index}"),
            &inputs,
            &outputs,
        );
        assert!(
            add_result.is_ok(),
            "cycle-rejection fixture node should be added"
        );
    }
    let edge_count = node_count.saturating_sub(1);
    for source_node_index in 0..edge_count {
        let target_node_index = source_node_index.saturating_add(1);
        let source_node_id = format!("n{source_node_index}");
        let target_node_id = format!("n{target_node_index}");
        let Some(source_connector) = require_output_port_id(&graph, &source_node_id) else {
            return;
        };
        let Some(target_connector) = require_input_port_id(&graph, &target_node_id) else {
            return;
        };
        let add_edge_result = graph.add_edge(source_connector, target_connector);
        assert!(
            add_edge_result.is_ok(),
            "cycle fixture chain edge should be added"
        );
    }

    let last_node_index = node_count.saturating_sub(1);
    let last_node_id = format!("n{last_node_index}");
    let Some(source_connector) = require_output_port_id(&graph, &last_node_id) else {
        return;
    };
    let Some(target_connector) = require_input_port_id(&graph, "n0") else {
        return;
    };
    let result = graph.add_edge(source_connector, target_connector);

    assert!(
        matches!(
            result,
            Err(seaglass_types::pipeline::editor_graph::GraphError::WouldCycle)
        ),
        "closing a chain into a cycle should fail"
    );
}

#[hegel::test]
fn empty_graph_properties(_tc: hegel::TestCase) {
    let graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    assert_eq!(graph.node_count(), 0);
    assert_eq!(graph.edge_count(), 0);
    assert!(graph.edges().is_empty());
    assert!(graph.node_ids().is_empty());
}

#[hegel::test]
fn add_then_remove_restores_count(tc: hegel::TestCase) {
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    let node_count = tc.draw(
        integers::<u32>()
            .min_value(MIN_ADD_REMOVE_COUNT)
            .max_value(MAX_ADD_REMOVE_COUNT),
    );
    let inputs = [seaglass_types::pipeline::port::PortSpec::new(
        "in",
        "dataframe",
    )];
    let outputs = [seaglass_types::pipeline::port::PortSpec::new(
        "out",
        "dataframe",
    )];

    for node_index in 0..node_count {
        let add_result = graph.add_node(format!("n{node_index}"), "label", &inputs, &outputs);
        assert!(add_result.is_ok(), "count-restoration node should be added");
    }
    let expected_node_count = u64::from(node_count);
    assert_eq!(graph.node_count(), expected_node_count);

    for node_index in 0..node_count {
        let remove_result = graph.remove_node(&format!("n{node_index}"));
        assert!(
            remove_result.is_ok(),
            "count-restoration node should be removable"
        );
    }
    assert_eq!(graph.node_count(), 0);
    assert_eq!(graph.edge_count(), 0);
}

#[hegel::test]
fn incompatible_types_rejected(_tc: hegel::TestCase) {
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    let add_source_result = graph.add_node(
        "a",
        "A",
        &[],
        &[seaglass_types::pipeline::port::PortSpec::new(
            "out", "type_x",
        )],
    );
    assert!(
        add_source_result.is_ok(),
        "incompatible-type source node should be added"
    );
    let add_target_result = graph.add_node(
        "b",
        "B",
        &[seaglass_types::pipeline::port::PortSpec::new(
            "in", "type_y",
        )],
        &[],
    );
    assert!(
        add_target_result.is_ok(),
        "incompatible-type target node should be added"
    );

    let Some(source_connector) = require_output_port_id(&graph, "a") else {
        return;
    };
    let Some(target_connector) = require_input_port_id(&graph, "b") else {
        return;
    };

    let result = graph.add_edge(source_connector, target_connector);
    assert!(
        matches!(
            result,
            Err(seaglass_types::pipeline::editor_graph::GraphError::IncompatibleTypes { .. })
        ),
        "mismatched port types should be rejected"
    );
}
