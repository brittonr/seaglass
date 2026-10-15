#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn apply_changes_rejects_missing_stored_pipeline_id_before_update_without_mutating() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "corrupt",
                label: "Corrupt",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add first node before corrupting pipeline id",
    );
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "target",
                label: "Target",
                x: 10.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add target node before rejected update",
    );
    let corrupt_node = first_pipeline_node_object(&doc);
    must_ok(
        doc.raw_doc_for_corruption_fixture()
            .delete(&corrupt_node, seaglass_document::pipeline::schema::ID),
        "delete stored pipeline id before update traversal",
    );

    let err = must_err(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::NodeNameChanged {
                node_id: "target".to_string(),
                name: "Changed".to_string(),
            },
        ]),
        "apply node update should reject corrupt stored pipeline id",
    );

    assert!(
        err.to_string()
            .contains("pipeline node id must be a string"),
        "unexpected error: {err}"
    );
    assert_raw_pipeline_node_name(&doc, 1, "Target");
}

#[test]
fn apply_changes_rejects_empty_renamed_node_name_without_mutating() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Original",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add node before rejected rename",
    );

    let err = must_err(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::NodeNameChanged {
                node_id: "n1".to_string(),
                name: String::new(),
            },
        ]),
        "empty renamed node name should fail closed",
    );

    assert!(
        err.to_string()
            .contains("pipeline node 'n1' name must not be empty"),
        "unexpected error: {err}"
    );
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after rejected empty rename",
    );
    assert_eq!(snap.pipeline.pipeline[0].name, "Original");
}

#[test]
fn apply_changes_rejects_non_finite_position_change_without_mutating() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Positioned",
                x: 10.0,
                y: 20.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add node before rejected position change",
    );

    let err = must_err(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::NodePositionChanged {
                node_id: "n1".to_string(),
                position: Some(seaglass_types::pipeline::position::Position {
                    x: f32::INFINITY,
                    y: 0.0,
                }),
            },
        ]),
        "non-finite position change should fail closed",
    );

    assert!(
        err.to_string()
            .contains("pipeline node 'n1' position must be finite"),
        "unexpected error: {err}"
    );
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after rejected position change",
    );
    let position = must_some(snap.pipeline.pipeline[0].position, "pipeline position");
    assert_eq!(position.x, 10.0);
    assert_eq!(position.y, 20.0);
}

#[test]
fn apply_changes_rejects_empty_input_source_node_id_without_mutating() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Source",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add node before rejected input source change",
    );

    let err = must_err(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::NodeInputSourceChanged {
                node_id: "n1".to_string(),
                source: seaglass_types::pipeline::input_source::InputSource::Node(String::new()),
            },
        ]),
        "empty input source node id should fail closed",
    );

    assert!(
        err.to_string()
            .contains("pipeline node 'n1' input source node id must not be empty"),
        "unexpected error: {err}"
    );
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after rejected input source change",
    );
    assert_eq!(
        snap.pipeline.pipeline[0].input_source,
        seaglass_types::pipeline::input_source::InputSource::Original
    );
}
