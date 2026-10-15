#[test]
fn add_graph_node_rejects_empty_id_without_mutating() {
    let mut doc = make_project();

    let err = must_err(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "",
                label: "Invalid",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "empty graph node id should fail closed",
    );

    assert_error_mentions(&err, &["graph node id must not be empty"]);
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected empty node id",
    );
    assert_eq!(snap.editor_graph.node_count(), 0);
    assert!(snap.pipeline.pipeline.is_empty());
}

#[test]
fn add_graph_node_rejects_duplicate_id_without_appending_pipeline_node() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "First",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add initial graph node",
    );

    let err = must_err(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Duplicate",
                x: 1.0,
                y: 1.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "duplicate graph node id should fail closed",
    );

    assert_error_mentions(&err, &["graph node 'n1' already exists"]);
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected duplicate node id",
    );
    assert_eq!(snap.editor_graph.node_count(), 1);
    assert_eq!(snap.pipeline.pipeline.len(), 1);
    assert_eq!(snap.pipeline.pipeline[0].name, "First");
}

#[test]
fn add_graph_node_rejects_missing_existing_port_id_without_mutating() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "First",
                x: 0.0,
                y: 0.0,
                input_ports: &[data_port()],
                output_ports: &[],
            },
        ),
        "add initial graph node",
    );
    let initial_pipeline_count = raw_pipeline_node_count(&doc);
    let incoming_connectors = first_graph_node_input_ports(&doc, "n1");
    let first_connector = match must_ok(
        doc.doc().get(&incoming_connectors, 0),
        "read first input port",
    ) {
        Some((automerge::Value::Object(automerge::ObjType::Map), obj)) => obj,
        other => {
            assert!(false, "expected first input port map, got {other:?}");
            std::process::abort();
        }
    };
    must_ok(
        doc.raw_doc_for_corruption_fixture().delete(
            &first_connector,
            seaglass_document::project::graph_schema::PORT_ID,
        ),
        "delete stored graph port id",
    );

    let err = must_err(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n2",
                label: "Second",
                x: 1.0,
                y: 1.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "missing stored port id should fail add before mutation",
    );

    assert_error_mentions(&err, &["port id", "missing"]);
    assert_raw_graph_node_absent(&doc, "n2");
    assert_eq!(raw_pipeline_node_count(&doc), initial_pipeline_count);
}

#[test]
fn add_graph_node_rejects_non_finite_position_without_mutating() {
    let mut doc = make_project();

    let err = must_err(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Invalid",
                x: f32::NAN,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "non-finite graph node position should fail closed",
    );

    assert_error_mentions(&err, &["graph node 'n1' position must be finite"]);
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected non-finite position",
    );
    assert_eq!(snap.editor_graph.node_count(), 0);
    assert!(snap.pipeline.pipeline.is_empty());
}

#[test]
fn add_graph_node_rejects_empty_label_without_mutating() {
    let mut doc = make_project();

    let err = must_err(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "empty graph node label should fail closed",
    );

    assert_error_mentions(&err, &["graph node 'n1' label must not be empty"]);
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected empty label",
    );
    assert_eq!(snap.editor_graph.node_count(), 0);
    assert!(snap.pipeline.pipeline.is_empty());
}

#[test]
fn add_graph_node_rejects_empty_port_label_without_mutating() {
    let mut doc = make_project();
    let malformed_spec = seaglass_types::pipeline::port::PortSpec {
        label: String::new(),
        type_tag: "data".to_string(),
    };

    let err = must_err(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Invalid",
                x: 0.0,
                y: 0.0,
                input_ports: &[malformed_spec],
                output_ports: &[],
            },
        ),
        "empty graph port label should fail closed",
    );

    assert_error_mentions(
        &err,
        &["graph node 'n1' input port label must not be empty"],
    );
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected empty port label",
    );
    assert_eq!(snap.editor_graph.node_count(), 0);
    assert!(snap.pipeline.pipeline.is_empty());
}
