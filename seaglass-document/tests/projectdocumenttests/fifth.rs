#[test]
fn add_graph_node_rejects_empty_port_type_tag_without_mutating() {
    let mut doc = make_project();
    let malformed_spec = seaglass_types::pipeline::port::PortSpec {
        label: "data".to_string(),
        type_tag: String::new(),
    };

    let err = must_err(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Invalid",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[malformed_spec],
            },
        ),
        "empty graph port type tag should fail closed",
    );

    assert_error_mentions(
        &err,
        &["graph node 'n1' output port type tag must not be empty"],
    );
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected empty port type tag",
    );
    assert_eq!(snap.editor_graph.node_count(), 0);
    assert!(snap.pipeline.pipeline.is_empty());
}

#[test]
fn add_multiple_graph_nodes() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "a",
                label: "A",
                x: 0.0,
                y: 0.0,
                input_ports: &[data_port()],
                output_ports: &[data_port()],
            },
        ),
        "add node a",
    );
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "b",
                label: "B",
                x: 100.0,
                y: 0.0,
                input_ports: &[data_port()],
                output_ports: &[data_port()],
            },
        ),
        "add node b",
    );
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "c",
                label: "C",
                x: 200.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[data_port()],
            },
        ),
        "add node c",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after multiple graph adds",
    );
    assert_eq!(snap.editor_graph.node_count(), 3);
    assert_eq!(snap.pipeline.pipeline.len(), 3);
}

#[test]
fn remove_graph_node_removes_from_both() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Keep",
                x: 0.0,
                y: 0.0,
                input_ports: &[data_port()],
                output_ports: &[data_port()],
            },
        ),
        "add keep node",
    );
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n2",
                label: "Remove",
                x: 100.0,
                y: 0.0,
                input_ports: &[data_port()],
                output_ports: &[data_port()],
            },
        ),
        "add removable node",
    );

    must_ok(doc.remove_graph_node("n2"), "remove graph node n2");

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after graph remove",
    );
    assert_eq!(snap.editor_graph.node_count(), 1);
    assert!(snap.editor_graph.node("n1").is_some());
    assert!(snap.editor_graph.node("n2").is_none());

    assert_eq!(snap.pipeline.pipeline.len(), 1);
    assert_eq!(snap.pipeline.pipeline[0].id, "n1");
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn remove_graph_node_rejects_corrupt_pipeline_id_without_mutating_graph() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Protected",
                x: 0.0,
                y: 0.0,
                input_ports: &[data_port()],
                output_ports: &[data_port()],
            },
        ),
        "add protected node before corrupt pipeline remove",
    );

    let pipeline_node = first_pipeline_node_object(&doc);
    must_ok(
        seaglass_document::common::schema_helpers::put_f64(
            doc.raw_doc_for_corruption_fixture(),
            &pipeline_node,
            seaglass_document::pipeline::schema::ID,
            7.0,
        ),
        "corrupt pipeline node id",
    );

    let err = must_err(
        doc.remove_graph_node("n1"),
        "corrupt pipeline node id should fail graph removal before mutation",
    );
    assert_error_mentions(&err, &["expected string", "id"]);
    assert_raw_graph_node_exists(&doc, "n1");
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn remove_graph_node_rejects_corrupt_edge_endpoint_without_mutating_graph() {
    let mut doc = make_project();
    add_cascade_test_nodes(&mut doc);
    let (source_output, middle_input, _middle_output, _sink_input) = cascade_edge_ports(&mut doc);
    must_ok(
        doc.add_graph_edge(source_output, middle_input),
        "add edge before endpoint corruption",
    );

    let edge_obj = first_graph_edge_object(&doc);
    must_ok(
        doc.raw_doc_for_corruption_fixture()
            .delete(&edge_obj, seaglass_document::project::graph_schema::SOURCE),
        "delete raw edge source endpoint",
    );

    let err = must_err(
        doc.remove_graph_node("b"),
        "corrupt graph edge source should fail removal before mutation",
    );
    assert_error_mentions(&err, &["source", "endpoint", "edge"]);
    assert_raw_graph_node_exists(&doc, "b");
    assert_raw_pipeline_node_name(&doc, 1, "B");
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn move_graph_node_rejects_corrupt_pipeline_id_without_mutating_graph_position() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Protected",
                x: 10.0,
                y: 20.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add protected node before corrupt pipeline move",
    );

    let pipeline_node = first_pipeline_node_object(&doc);
    must_ok(
        seaglass_document::common::schema_helpers::put_f64(
            doc.raw_doc_for_corruption_fixture(),
            &pipeline_node,
            seaglass_document::pipeline::schema::ID,
            7.0,
        ),
        "corrupt pipeline node id",
    );

    let err = must_err(
        doc.move_graph_node("n1", 300.0, 400.0),
        "corrupt pipeline node id should fail graph move before mutation",
    );
    assert_error_mentions(&err, &["expected string", "id"]);

    assert_raw_graph_node_position(&doc, "n1", ExpectedGraphNodePosition { x: 10.0, y: 20.0 });
}
