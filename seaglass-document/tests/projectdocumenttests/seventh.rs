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

fn edge_role_project() -> seaglass_document::project::ProjectDocument {
    let mut doc = make_project();
    for (node_id, outputs) in [
        ("src_a", vec![
            seaglass_types::pipeline::port::PortSpec::new("matched", "data"),
            seaglass_types::pipeline::port::PortSpec::new("unmatched", "data"),
        ]),
        ("src_b", vec![seaglass_types::pipeline::port::PortSpec::new("matched", "data")]),
    ] {
        must_ok(
            add_graph_node(
                &mut doc,
                GraphNodeSpec {
                    node_id,
                    label: node_id,
                    x: 0.0,
                    y: 0.0,
                    input_ports: &[],
                    output_ports: &outputs,
                },
            ),
            "add source for graph edge roles",
        );
    }
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "dst",
                label: "Destination",
                x: 100.0,
                y: 0.0,
                input_ports: &[
                    seaglass_types::pipeline::port::PortSpec::new("data", "data"),
                    seaglass_types::pipeline::port::PortSpec::new("join", "data"),
                ],
                output_ports: &[],
            },
        ),
        "add destination for graph edge roles",
    );
    doc
}

#[test]
fn graph_edge_rejects_duplicate_and_occupied_primary_without_mutating() {
    use seaglass_types::pipeline::input_source::InputSource;

    let mut doc = edge_role_project();
    let snap = must_ok(doc.materialize_fresh(), "read initial graph edge ports");
    let first = must_some(snap.editor_graph.node("src_a"), "first source").output_ports[0].id;
    let second = must_some(snap.editor_graph.node("src_b"), "second source").output_ports[0].id;
    let primary = must_some(snap.editor_graph.node("dst"), "destination").input_ports[0].id;
    must_ok(doc.add_graph_edge(first, primary), "add first primary edge");
    let before = must_ok(doc.materialize_fresh(), "read accepted first edge");
    assert_eq!(before.editor_graph.edge_count(), 1);
    assert_eq!(
        must_some(before.pipeline.pipeline.iter().find(|node| node.id == "dst"), "destination pipeline").input_source,
        InputSource::Node(seaglass_types::pipeline::NodeId::try_from("src_a").expect("valid fixture ID"))
    );

    must_err(doc.add_graph_edge(first, primary), "duplicate graph edge must fail");
    must_err(doc.add_graph_edge(second, primary), "occupied primary graph port must fail");
    let after = must_ok(doc.materialize_fresh(), "read rejected edge state");
    assert_eq!(after.editor_graph.edge_count(), 1);
    assert_eq!(after.editor_graph.edges()[0].source, first);
    assert_eq!(
        must_some(after.pipeline.pipeline.iter().find(|node| node.id == "dst"), "destination pipeline").input_source,
        InputSource::Node(seaglass_types::pipeline::NodeId::try_from("src_a").expect("valid fixture ID"))
    );
    let bytes = doc.save();
    let restored = must_ok(
        seaglass_document::project::ProjectDocument::from_bytes(&bytes),
        "reload after rejected graph edges",
    );
    let roundtrip = must_ok(restored.materialize_fresh(), "materialize reloaded graph and pipeline");
    assert_eq!(roundtrip.editor_graph.edge_count(), 1);
    assert_eq!(
        must_some(roundtrip.pipeline.pipeline.iter().find(|node| node.id == "dst"), "reloaded destination").input_source,
        InputSource::Node(seaglass_types::pipeline::NodeId::try_from("src_a").expect("valid fixture ID"))
    );
}

#[test]
fn join_graph_edge_updates_only_join_source_and_removes_only_join_source() {
    use seaglass_types::pipeline::input_source::InputSource;

    let mut doc = edge_role_project();
    let snap = must_ok(doc.materialize_fresh(), "read join test ports");
    let first = must_some(snap.editor_graph.node("src_a"), "primary source").output_ports[0].id;
    let second = must_some(snap.editor_graph.node("src_b"), "join source").output_ports[0].id;
    let target = must_some(snap.editor_graph.node("dst"), "destination");
    let primary = target.input_ports[0].id;
    let join = target.input_ports[1].id;
    must_ok(doc.add_graph_edge(first, primary), "add primary edge");
    must_ok(doc.add_graph_edge(second, join), "add join edge");
    let bytes = doc.save();
    let mut restored = must_ok(
        seaglass_document::project::ProjectDocument::from_bytes(&bytes),
        "reload joined graph",
    );
    let connected = must_ok(restored.materialize_fresh(), "read joined graph after reload");
    assert_eq!(connected.editor_graph.edge_count(), 2);
    let destination = must_some(connected.pipeline.pipeline.iter().find(|node| node.id == "dst"), "joined destination");
    assert_eq!(destination.input_source, InputSource::Node(seaglass_types::pipeline::NodeId::try_from("src_a").expect("valid fixture ID")));
    assert_eq!(destination.join_source, Some(InputSource::Node(seaglass_types::pipeline::NodeId::try_from("src_b").expect("valid fixture ID"))));

    let reloaded_join = must_some(connected.editor_graph.node("dst"), "reloaded destination").input_ports[1].id;
    let reloaded_source = must_some(connected.editor_graph.node("src_b"), "reloaded join source").output_ports[0].id;
    must_ok(restored.remove_graph_edge(reloaded_source, reloaded_join), "remove join edge");
    let disconnected = must_ok(restored.materialize_fresh(), "read destination after join removal");
    assert_eq!(disconnected.editor_graph.edge_count(), 1);
    let destination = must_some(disconnected.pipeline.pipeline.iter().find(|node| node.id == "dst"), "destination after join removal");
    assert_eq!(destination.input_source, InputSource::Node(seaglass_types::pipeline::NodeId::try_from("src_a").expect("valid fixture ID")));
    assert_eq!(destination.join_source, None);
    let removed_bytes = restored.save();
    let removed_restored = must_ok(
        seaglass_document::project::ProjectDocument::from_bytes(&removed_bytes),
        "reload graph after join removal",
    );
    let removed_snapshot = must_ok(removed_restored.materialize_fresh(), "read graph after reloading join removal");
    assert_eq!(removed_snapshot.editor_graph.edge_count(), 1);
    let destination = must_some(removed_snapshot.pipeline.pipeline.iter().find(|node| node.id == "dst"), "reloaded destination after join removal");
    assert_eq!(destination.input_source, InputSource::Node(seaglass_types::pipeline::NodeId::try_from("src_a").expect("valid fixture ID")));
    assert_eq!(destination.join_source, None);
}

#[test]
fn unmatched_graph_output_roundtrips_as_unmatched_pipeline_source() {
    use seaglass_types::pipeline::input_source::InputSource;

    let mut doc = edge_role_project();
    let snap = must_ok(doc.materialize_fresh(), "read unmatched test ports");
    let unmatched = must_some(snap.editor_graph.node("src_a"), "unmatched source").output_ports[1].id;
    let target = must_some(snap.editor_graph.node("dst"), "destination").input_ports[0].id;
    must_ok(doc.add_graph_edge(unmatched, target), "add unmatched edge");
    let bytes = doc.save();
    let restored = must_ok(
        seaglass_document::project::ProjectDocument::from_bytes(&bytes),
        "reload unmatched graph",
    );
    let snapshot = must_ok(restored.materialize_fresh(), "read unmatched graph after reload");
    assert_eq!(snapshot.editor_graph.edge_count(), 1);
    assert_eq!(
        must_some(snapshot.pipeline.pipeline.iter().find(|node| node.id == "dst"), "unmatched destination").input_source,
        InputSource::NodeUnmatched(seaglass_types::pipeline::NodeId::try_from("src_a").expect("valid fixture ID"))
    );
}
