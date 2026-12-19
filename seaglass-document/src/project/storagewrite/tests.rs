use super::*;

fn assert_graph_not_written(doc: &automerge::AutoCommit) {
    let graph_obj = get_map(
        doc,
        &automerge::ROOT,
        crate::project::graph_schema::EDITOR_GRAPH,
    )
    .expect("read editor_graph key");
    assert!(graph_obj.is_none());
}

#[test]
fn try_hydrate_graph_rejects_empty_label_without_mutating() {
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    graph
        .add_node("n1", "", &[], &[])
        .expect("build malformed graph");
    let mut doc = automerge::AutoCommit::new();

    try_hydrate_graph(&mut doc, &automerge::ROOT, &graph)
        .expect_err("empty label rejected");
    assert_graph_not_written(&doc);
}

#[test]
fn try_hydrate_graph_rejects_non_finite_position_without_mutating() {
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    graph
        .add_node("n1", "Bad Position", &[], &[])
        .expect("build malformed graph");
    graph.node_mut("n1").expect("node exists").x = f32::NAN;
    let mut doc = automerge::AutoCommit::new();

    try_hydrate_graph(&mut doc, &automerge::ROOT, &graph)
        .expect_err("non-finite position rejected");
    assert_graph_not_written(&doc);
}

#[test]
fn try_hydrate_graph_rejects_empty_port_label_without_mutating() {
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    graph
        .add_node(
            "n1",
            "Bad Port",
            &[seaglass_types::pipeline::port::PortSpec::new(
                "input", "data",
            )],
            &[],
        )
        .expect("build graph");
    graph.node_mut("n1").expect("node exists").input_ports[0]
        .label
        .clear();
    let mut doc = automerge::AutoCommit::new();

    try_hydrate_graph(&mut doc, &automerge::ROOT, &graph)
        .expect_err("empty port label rejected");
    assert_graph_not_written(&doc);
}
