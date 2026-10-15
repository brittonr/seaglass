#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn remove_graph_edge_rejects_missing_stored_source_without_mutating() {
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
        "add source node before corrupt edge removal",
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
        "add destination node before corrupt edge removal",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh before corrupt edge removal",
    );
    let source_endpoint = must_some(
        snap.editor_graph.node("src"),
        "source node before corrupt edge removal",
    )
    .output_ports[0]
        .id;
    let destination_endpoint = must_some(
        snap.editor_graph.node("dst"),
        "destination node before corrupt edge removal",
    )
    .input_ports[0]
        .id;

    must_ok(
        doc.add_graph_edge(source_endpoint, destination_endpoint),
        "add edge before source endpoint corruption",
    );
    let edge_obj = first_graph_edge_object(&doc);
    must_ok(
        doc.raw_doc_for_corruption_fixture()
            .delete(&edge_obj, seaglass_document::project::graph_schema::SOURCE),
        "delete raw edge source endpoint before removal",
    );

    let err = must_err(
        doc.remove_graph_edge(source_endpoint, destination_endpoint),
        "missing edge source should fail removal before mutation",
    );
    assert_error_mentions(&err, &["source", "endpoint", "edge"]);
    assert_eq!(raw_graph_edge_count(&doc), 1);
    assert_raw_pipeline_node_input_source(&doc, 1, "src");
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn remove_node_cascades_edge_deletion() {
    let mut doc = make_project();
    add_cascade_test_nodes(&mut doc);

    let (a_out, b_in, b_out, c_in) = cascade_edge_ports(&mut doc);
    must_ok(doc.add_graph_edge(a_out, b_in), "add edge a->b");
    must_ok(doc.add_graph_edge(b_out, c_in), "add edge b->c");

    must_ok(doc.remove_graph_node("b"), "remove middle node b");

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after cascade removal",
    );
    assert_eq!(snap.editor_graph.node_count(), 2);
    assert_eq!(snap.editor_graph.edge_count(), 0);

    let c_node = must_some(
        snap.pipeline.pipeline.iter().find(|n| n.id == "c"),
        "pipeline node c after cascade removal",
    );
    assert_eq!(c_node.input_source.as_str(), "original");
}

// -----------------------------------------------------------------------
// Undo via fork_at
// -----------------------------------------------------------------------

#[test]
fn fork_at_undoes_graph_mutation() {
    let mut doc = make_project();
    let heads_before = doc.get_heads();

    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Added",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add graph node before fork restore",
    );

    let mut restored = must_ok(doc.fork_at(&heads_before), "fork project at saved heads");
    let snap = materialize_cached(&mut restored);
    assert_eq!(snap.editor_graph.node_count(), 0);
    assert_eq!(snap.pipeline.pipeline.len(), 0);
}

// -----------------------------------------------------------------------
// Pipeline sync (apply_changes)
// -----------------------------------------------------------------------

#[test]
fn apply_changes_adds_node() {
    let mut doc = make_project();
    let mut node = seaglass_types::pipeline::node::Node::new("synced", "Synced Node");
    node.input_source = seaglass_types::pipeline::input_source::InputSource::Original;

    must_ok(
        doc.apply_changes(
            &[seaglass_document::common::diff::PipelineChange::NodeAdded(
                node,
            )],
        ),
        "apply node add change",
    );

    let snap = must_ok(doc.materialize_fresh(), "materialize fresh after apply add");
    assert_eq!(snap.pipeline.pipeline.len(), 1);
    assert_eq!(snap.pipeline.pipeline[0].id, "synced");
}

#[test]
fn apply_changes_rejects_empty_added_node_id_without_mutating() {
    let mut doc = make_project();
    let mut node = seaglass_types::pipeline::node::Node::new("temporary-id", "Missing Id");
    node.id.clear();

    let err = must_err(
        doc.apply_changes(
            &[seaglass_document::common::diff::PipelineChange::NodeAdded(
                node,
            )],
        ),
        "apply node add with empty id should fail",
    );

    assert!(
        err.to_string()
            .contains("pipeline node id must not be empty"),
        "unexpected error: {err}"
    );
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after rejected empty pipeline node id",
    );
    assert!(snap.pipeline.pipeline.is_empty());
}

#[test]
fn apply_changes_rejects_empty_added_node_name_without_mutating() {
    let mut doc = make_project();
    let mut node = seaglass_types::pipeline::node::Node::new("missing-name", "Temporary Name");
    node.name.clear();

    let err = must_err(
        doc.apply_changes(
            &[seaglass_document::common::diff::PipelineChange::NodeAdded(
                node,
            )],
        ),
        "apply node add with empty name should fail",
    );

    assert!(
        err.to_string()
            .contains("pipeline node 'missing-name' name must not be empty"),
        "unexpected error: {err}"
    );
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after rejected empty pipeline node name",
    );
    assert!(snap.pipeline.pipeline.is_empty());
}

#[test]
fn apply_changes_rejects_duplicate_added_node_without_mutating() {
    let mut doc = make_project();
    must_ok(
        doc.apply_changes(
            &[seaglass_document::common::diff::PipelineChange::NodeAdded(
                seaglass_types::pipeline::node::Node::new("n1", "First"),
            )],
        ),
        "apply first node add",
    );

    let err = must_err(
        doc.apply_changes(
            &[seaglass_document::common::diff::PipelineChange::NodeAdded(
                seaglass_types::pipeline::node::Node::new("n1", "Duplicate"),
            )],
        ),
        "apply duplicate node add should fail",
    );

    assert!(
        err.to_string()
            .contains("pipeline node 'n1' already exists"),
        "unexpected error: {err}"
    );
    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after rejected duplicate pipeline node",
    );
    assert_eq!(snap.pipeline.pipeline.len(), 1);
    assert_eq!(snap.pipeline.pipeline[0].id, "n1");
    assert_eq!(snap.pipeline.pipeline[0].name, "First");
}
