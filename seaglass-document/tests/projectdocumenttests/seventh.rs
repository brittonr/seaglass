#[test]
fn add_graph_edge_rejects_missing_target_pipeline_node_without_mutating() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "src",
                label: "Source",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[data_port()],
            },
        ),
        "add source node before missing target pipeline node edge",
    );
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "dst",
                label: "Dest",
                x: 100.0,
                y: 0.0,
                input_ports: &[data_port()],
                output_ports: &[],
            },
        ),
        "add destination node before missing target pipeline node edge",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh before deleting destination pipeline node",
    );
    let source_endpoint =
        must_some(snap.editor_graph.node("src"), "source node").output_ports[0].id;
    let destination_endpoint =
        must_some(snap.editor_graph.node("dst"), "destination node").input_ports[0].id;
    delete_pipeline_node_at(&mut doc, 1);
    let raw_pipeline_count = raw_pipeline_node_count(&doc);

    let err = must_err(
        doc.add_graph_edge(source_endpoint, destination_endpoint),
        "missing target pipeline node should fail before adding graph edge",
    );
    assert_error_mentions(
        &err,
        &["pipeline node", "missing", "edge target graph node"],
    );
    assert_eq!(raw_graph_edge_count(&doc), 0);
    assert_eq!(raw_pipeline_node_count(&doc), raw_pipeline_count);
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn add_graph_edge_rejects_null_source_port_without_mutating() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "dst",
                label: "Dest",
                x: 100.0,
                y: 0.0,
                input_ports: &[data_port()],
                output_ports: &[],
            },
        ),
        "add destination node before invalid edge",
    );

    let destination_endpoint = {
        let snap = must_ok(
            doc.materialize_fresh(),
            "materialize fresh before invalid edge",
        );
        must_some(snap.editor_graph.node("dst"), "destination node").input_ports[0].id
    };

    let err = must_err(
        doc.add_graph_edge(
            seaglass_types::pipeline::port::PortId::NULL,
            destination_endpoint,
        ),
        "null source graph edge should fail closed",
    );
    assert_error_mentions(&err, &["graph edge source port id must not be null"]);

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after rejected invalid edge",
    );
    assert_eq!(snap.editor_graph.edge_count(), 0);
    let dst_node = must_some(
        snap.pipeline.pipeline.iter().find(|n| n.id == "dst"),
        "destination pipeline node after rejected invalid edge",
    );
    assert_eq!(dst_node.input_source.as_str(), "original");
}

#[test]
fn remove_edge_resets_input_source() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "src",
                label: "Source",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[data_port()],
            },
        ),
        "add source node for edge removal",
    );
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "dst",
                label: "Dest",
                x: 100.0,
                y: 0.0,
                input_ports: &[data_port()],
                output_ports: &[],
            },
        ),
        "add destination node for edge removal",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh before removing edge",
    );
    let source_endpoint = must_some(
        snap.editor_graph.node("src"),
        "source node before removing edge",
    )
    .output_ports[0]
        .id;
    let destination_endpoint = must_some(
        snap.editor_graph.node("dst"),
        "destination node before removing edge",
    )
    .input_ports[0]
        .id;

    must_ok(
        doc.add_graph_edge(source_endpoint, destination_endpoint),
        "add edge before removal",
    );
    must_ok(
        doc.remove_graph_edge(source_endpoint, destination_endpoint),
        "remove graph edge src->dst",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after removing edge",
    );
    assert_eq!(snap.editor_graph.edge_count(), 0);

    let dst_node = must_some(
        snap.pipeline.pipeline.iter().find(|n| n.id == "dst"),
        "destination pipeline node after edge removal",
    );
    assert_eq!(dst_node.input_source.as_str(), "original");
}

#[test]
fn remove_graph_edge_rejects_missing_target_pipeline_node_without_removing_edge() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "src",
                label: "Source",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[data_port()],
            },
        ),
        "add source node for missing target pipeline removal",
    );
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "dst",
                label: "Dest",
                x: 100.0,
                y: 0.0,
                input_ports: &[data_port()],
                output_ports: &[],
            },
        ),
        "add destination node for missing target pipeline removal",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh before adding removable edge",
    );
    let source_endpoint =
        must_some(snap.editor_graph.node("src"), "source node").output_ports[0].id;
    let destination_endpoint =
        must_some(snap.editor_graph.node("dst"), "destination node").input_ports[0].id;
    must_ok(
        doc.add_graph_edge(source_endpoint, destination_endpoint),
        "add edge before deleting destination pipeline node",
    );
    delete_pipeline_node_at(&mut doc, 1);
    let raw_pipeline_count = raw_pipeline_node_count(&doc);

    let err = must_err(
        doc.remove_graph_edge(source_endpoint, destination_endpoint),
        "missing target pipeline node should fail before removing graph edge",
    );
    assert_error_mentions(
        &err,
        &["pipeline node", "missing", "edge target graph node"],
    );
    assert_eq!(raw_graph_edge_count(&doc), 1);
    assert_eq!(raw_pipeline_node_count(&doc), raw_pipeline_count);
}
