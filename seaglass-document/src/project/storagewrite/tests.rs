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

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
fn connected_graph() -> seaglass_types::pipeline::editor_graph::EditorGraph {
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    graph
        .add_node(
            "source",
            "Source",
            &[],
            &[seaglass_types::pipeline::port::PortSpec::new("out", "data")],
        )
        .expect("add source node");
    graph
        .add_node(
            "target",
            "Target",
            &[seaglass_types::pipeline::port::PortSpec::new("in", "data")],
            &[],
        )
        .expect("add target node");
    let source = graph.node("source").expect("source node").output_ports[0].id;
    let target = graph.node("target").expect("target node").input_ports[0].id;
    graph.add_edge(source, target).expect("add edge");
    graph
}

#[test]
fn try_hydrate_graph_rejects_empty_node_id_without_mutating() {
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    graph
        .add_node("", "Missing Id", &[], &[])
        .expect("build malformed graph");
    let mut doc = automerge::AutoCommit::new();

    let err =
        try_hydrate_graph(&mut doc, &automerge::ROOT, &graph).expect_err("empty node id rejected");

    assert!(
        err.to_string()
            .contains("editor graph node id must not be empty"),
        "unexpected error: {err}"
    );
    assert_graph_not_written(&doc);
}

#[test]
fn try_hydrate_graph_rejects_empty_label_without_mutating() {
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    graph
        .add_node("n1", "", &[], &[])
        .expect("build malformed graph");
    let mut doc = automerge::AutoCommit::new();

    let err =
        try_hydrate_graph(&mut doc, &automerge::ROOT, &graph).expect_err("empty label rejected");

    assert!(
        err.to_string()
            .contains("editor graph node 'n1' label must not be empty"),
        "unexpected error: {err}"
    );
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

    let err = try_hydrate_graph(&mut doc, &automerge::ROOT, &graph)
        .expect_err("non-finite position rejected");

    assert!(
        err.to_string()
            .contains("editor graph node 'n1' position must be finite"),
        "unexpected error: {err}"
    );
    assert_graph_not_written(&doc);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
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

    let err = try_hydrate_graph(&mut doc, &automerge::ROOT, &graph)
        .expect_err("empty port label rejected");

    assert!(
        err.to_string()
            .contains("editor graph node 'n1' port label must not be empty"),
        "unexpected error: {err}"
    );
    assert_graph_not_written(&doc);
}

#[test]
fn try_hydrate_graph_rejects_duplicate_edge_without_mutating() {
    let mut graph = connected_graph();
    let edge = graph.edges()[0].clone();
    graph
        .add_edge(edge.source, edge.target)
        .expect("build duplicate edge graph");
    let mut doc = automerge::AutoCommit::new();

    let err =
        try_hydrate_graph(&mut doc, &automerge::ROOT, &graph).expect_err("duplicate edge rejected");

    assert!(
        err.to_string().contains("duplicate editor graph edge"),
        "unexpected error: {err}"
    );
    assert_graph_not_written(&doc);
}
