#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn move_graph_node_updates_both() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Movable",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add movable node",
    );

    must_ok(
        doc.move_graph_node("n1", 300.0, 400.0),
        "move graph node n1",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after graph move",
    );
    let gnode = must_some(snap.editor_graph.node("n1"), "graph node n1 after move");
    assert!((gnode.x - 300.0).abs() < 0.01);
    assert!((gnode.y - 400.0).abs() < 0.01);

    let pnode = &snap.pipeline.pipeline[0];
    let pos = must_some(pnode.position, "pipeline node position after move");
    assert!((pos.x - 300.0).abs() < 0.01);
    assert!((pos.y - 400.0).abs() < 0.01);
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn move_graph_node_rejects_non_finite_position_without_mutating() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Movable",
                x: 10.0,
                y: 20.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add movable node before invalid move",
    );

    let err = must_err(
        doc.move_graph_node("n1", f32::INFINITY, 400.0),
        "non-finite graph node move should fail closed",
    );
    assert_error_mentions(&err, &["graph node 'n1' position must be finite"]);

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after rejected graph move",
    );
    let gnode = must_some(
        snap.editor_graph.node("n1"),
        "graph node after rejected move",
    );
    assert!((gnode.x - 10.0).abs() < 0.01);
    assert!((gnode.y - 20.0).abs() < 0.01);
    let pos = must_some(
        snap.pipeline.pipeline[0].position,
        "pipeline node position after rejected move",
    );
    assert!((pos.x - 10.0).abs() < 0.01);
    assert!((pos.y - 20.0).abs() < 0.01);
}

// -----------------------------------------------------------------------
// Graph edge mutations
// -----------------------------------------------------------------------

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn add_edge_connects_nodes() {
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
        "add source node",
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
        "add destination node",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh before adding edge",
    );
    let source_endpoint =
        must_some(snap.editor_graph.node("src"), "source node").output_ports[0].id;
    let destination_endpoint =
        must_some(snap.editor_graph.node("dst"), "destination node").input_ports[0].id;

    must_ok(
        doc.add_graph_edge(source_endpoint, destination_endpoint),
        "add graph edge",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after adding edge",
    );
    assert_eq!(snap.editor_graph.edge_count(), 1);

    // Pipeline side: dst's input_source should reference src
    let dst_node = must_some(
        snap.pipeline.pipeline.iter().find(|n| n.id == "dst"),
        "destination pipeline node",
    );
    assert_eq!(dst_node.input_source.as_str(), "src");
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn add_graph_edge_rejects_missing_stored_pipeline_input_source_without_mutating() {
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
        "add source node before missing input source edge",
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
        "add destination node before missing input source edge",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh before corrupting input source",
    );
    let source_endpoint =
        must_some(snap.editor_graph.node("src"), "source node").output_ports[0].id;
    let destination_endpoint =
        must_some(snap.editor_graph.node("dst"), "destination node").input_ports[0].id;

    let destination_pipeline = pipeline_node_object_at(&doc, 1);
    must_ok(
        doc.raw_doc_for_corruption_fixture().delete(
            &destination_pipeline,
            seaglass_document::pipeline::schema::INPUT_SOURCE,
        ),
        "delete stored destination pipeline input source",
    );

    let err = must_err(
        doc.add_graph_edge(source_endpoint, destination_endpoint),
        "missing stored input source should fail before adding graph edge",
    );
    assert_error_mentions(&err, &["pipeline node", "input_source", "must be a string"]);
    assert_eq!(raw_graph_edge_count(&doc), 0);
    assert_raw_pipeline_node_input_source_missing(&doc, 1);
}
