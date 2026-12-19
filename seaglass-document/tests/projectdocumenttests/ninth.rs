#[test]
fn apply_changes_rejects_non_finite_added_node_position_without_mutating() {
    let mut doc = make_project();
    let mut node = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from("n1").expect("valid fixture ID"), "Bad Position");
    node.position = Some(seaglass_types::pipeline::position::Position {
        x: f32::NAN,
        y: 0.0,
    });

    let err = must_err(
        doc.apply_changes(
            &[seaglass_document::common::diff::PipelineChange::NodeAdded(
                Box::new(node),
            )],
        ),
        "apply node add with non-finite position should fail",
    );

    assert!(
        err.to_string()
            .contains("pipeline node 'n1' position must be finite"),
        "unexpected error: {err}"
    );
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after rejected non-finite pipeline node position",
    );
    assert!(snap.pipeline.pipeline.is_empty());
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn apply_changes_removes_node() {
    const REMOVED_NODE_ID: &str = "n1";
    const REMOVED_NODE_LABEL: &str = "ToRemove";

    debug_assert!(!REMOVED_NODE_ID.is_empty());
    debug_assert!(!REMOVED_NODE_LABEL.is_empty());

    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: REMOVED_NODE_ID,
                label: REMOVED_NODE_LABEL,
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add node before apply remove",
    );

    must_ok(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::NodeRemoved(
                REMOVED_NODE_ID.to_string(),
            ),
        ]),
        "apply node remove change",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after apply remove",
    );
    // Pipeline node removed; graph node was not touched by apply_changes (pipeline-only sync)
    assert!(snap
        .pipeline
        .pipeline
        .iter()
        .all(|n| n.id != REMOVED_NODE_ID));
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn apply_changes_rejects_missing_stored_pipeline_id_before_remove_without_mutating() {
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
        "add target node before rejected remove",
    );
    let corrupt_node = first_pipeline_node_object(&doc);
    must_ok(
        doc.raw_doc_for_corruption_fixture()
            .delete(&corrupt_node, seaglass_document::pipeline::schema::ID),
        "delete stored pipeline id before remove traversal",
    );

    let err = must_err(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::NodeRemoved("target".to_string()),
        ]),
        "apply node remove should reject corrupt stored pipeline id",
    );

    assert!(
        err.to_string()
            .contains("pipeline node id must be a string"),
        "unexpected error: {err}"
    );
    assert_raw_pipeline_node_name(&doc, 1, "Target");
}

#[test]
fn apply_changes_updates_name() {
    const RENAMED_NODE_ID: &str = "n1";
    const OLD_NODE_LABEL: &str = "Old";
    const NEW_NODE_LABEL: &str = "New";

    debug_assert!(!RENAMED_NODE_ID.is_empty());
    debug_assert!(!OLD_NODE_LABEL.is_empty());
    debug_assert!(!NEW_NODE_LABEL.is_empty());
    debug_assert_ne!(OLD_NODE_LABEL, NEW_NODE_LABEL);

    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: RENAMED_NODE_ID,
                label: OLD_NODE_LABEL,
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add node before apply rename",
    );

    must_ok(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::NodeNameChanged {
                node_id: RENAMED_NODE_ID.to_string(),
                name: NEW_NODE_LABEL.to_string(),
            },
        ]),
        "apply node rename change",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after apply rename",
    );
    assert_eq!(snap.pipeline.pipeline[0].name, NEW_NODE_LABEL);
}

#[test]
fn apply_changes_rejects_missing_stored_pipeline_id_before_metadata_without_mutating() {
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
        "add node before corrupting pipeline id",
    );
    let before = raw_metadata_description(&doc);
    delete_first_pipeline_node_id(&mut doc);

    let err = must_err(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::MetadataChanged(
                seaglass_types::pipeline::config::Metadata {
                    name: String::new(),
                    version: String::new(),
                    created_at: String::new(),
                    description: "Changed".to_string(),
                    author: String::new(),
                    tags: Vec::new(),
                },
            ),
        ]),
        "apply metadata change should reject corrupt stored pipeline id",
    );

    assert!(
        err.to_string()
            .contains("pipeline node id must be a string"),
        "unexpected error: {err}"
    );
    assert_eq!(raw_metadata_description(&doc), before);
}
