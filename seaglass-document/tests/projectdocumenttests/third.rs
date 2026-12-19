// -----------------------------------------------------------------------
// Construction
// -----------------------------------------------------------------------

#[test]
fn new_project_materializes_empty() {
    let mut doc = make_project();
    let snap = materialize_cached(&mut doc);
    assert!(snap.pipeline.pipeline.is_empty());
    assert_eq!(snap.editor_graph.node_count(), 0);
    assert_eq!(snap.editor_graph.edge_count(), 0);
}

#[test]
fn new_at_preserves_created_at_in_the_materialized_project() {
    const CREATED_AT: &str = "2026-01-01T00:00:00Z";
    let mut doc = must_ok(
        seaglass_document::project::ProjectDocument::new_at(CREATED_AT),
        "create timestamped project",
    );
    let snapshot = materialize_cached(&mut doc);

    assert_eq!(snapshot.pipeline.metadata.created_at, CREATED_AT);
    assert!(snapshot.pipeline.pipeline.is_empty());
    assert_eq!(snapshot.editor_graph.node_count(), 0);
}

#[test]
fn from_pipeline_creates_matching_graph() {
    let mut pipeline = seaglass_types::pipeline::pipeline::Pipeline::create_pipeline(
        "2026-01-01T00:00:00Z".to_string(),
    );
    let mut n = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from("n1").expect("valid fixture ID"), "First");
    n.input_source = seaglass_types::pipeline::input_source::InputSource::Original;
    pipeline.pipeline = vec![n];
    pipeline.force_rebuild_index();

    let mut doc = must_ok(
        seaglass_document::project::ProjectDocument::try_from_pipeline(&pipeline),
        "project graph projection",
    );
    let snap = materialize_cached(&mut doc);
    assert_eq!(snap.pipeline.pipeline.len(), 1);
    assert_eq!(snap.editor_graph.node_count(), 1);
    assert!(snap.editor_graph.node("n1").is_some());
}

#[test]
fn from_pipeline_rejects_unavailable_unmatched_role_without_losing_nodes() {
    use seaglass_types::pipeline::input_source::InputSource;
    use seaglass_types::pipeline::node::Node;

    let source = Node::new(seaglass_types::pipeline::NodeId::try_from("source").expect("valid fixture ID"), "Source");
    let mut target = Node::new(seaglass_types::pipeline::NodeId::try_from("target").expect("valid fixture ID"), "Target");
    target.input_source = InputSource::NodeUnmatched(seaglass_types::pipeline::NodeId::try_from("source").expect("valid fixture ID"));
    let pipeline = seaglass_types::pipeline::Pipeline::with_nodes(vec![source, target]);

    let error = must_err(
        seaglass_document::project::ProjectDocument::try_from_pipeline(&pipeline),
        "missing unmatched source role must reject import",
    );
    assert!(matches!(
        error,
        seaglass_document::common::DocumentError::GraphProjection(
            seaglass_types::pipeline::editor_graph::GraphError::RolePortNotFound {
                node_id,
                role,
            }
        ) if node_id == "source" && role == "unmatched"
    ));
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn try_from_pipeline_and_graph_rejects_invalid_graph() {
    let pipeline = seaglass_types::pipeline::pipeline::Pipeline::create_pipeline(
        "2026-01-01T00:00:00Z".to_string(),
    );
    let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
    must_ok(
        graph.add_node("n1", "Node", &[], &[]),
        "build graph before corruption",
    );
    let node = must_some(graph.node_mut("n1"), "node n1 before label corruption");
    node.label.clear();

    let err = must_err(
        seaglass_document::project::ProjectDocument::try_from_pipeline_and_graph(&pipeline, &graph),
        "invalid graph should fail project import",
    );

    assert!(
        err.to_string()
            .contains("editor graph node 'n1' label must not be empty"),
        "unexpected error: {err}"
    );
}

#[test]
fn try_from_pipeline_and_graph_round_trips() {
    let pipeline = seaglass_types::pipeline::pipeline::Pipeline::create_pipeline(
        "2026-01-01T00:00:00Z".to_string(),
    );
    let graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();

    let mut doc = must_ok(
        seaglass_document::project::ProjectDocument::try_from_pipeline_and_graph(
            &pipeline, &graph,
        ),
        "import valid project",
    );
    let snap = materialize_cached(&mut doc);
    assert!(snap.pipeline.pipeline.is_empty());
    assert_eq!(snap.editor_graph.node_count(), 0);
    assert_eq!(snap.pipeline.metadata.created_at, pipeline.metadata.created_at);
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::function_length, reason = "negative corruption test keeps setup, failure, and unchanged-state checks in one ordered oracle"))]
fn materialize_propagates_corrupt_graph_error() {
    let mut doc = make_project();
    {
        let graph_obj = must_ok(
            seaglass_document::common::schema_helpers::get_map(
                doc.doc(),
                &automerge::ROOT,
                seaglass_document::project::graph_schema::EDITOR_GRAPH,
            ),
            "read editor graph map",
        )
        .unwrap_or_else(|| {
            must_ok(
                seaglass_document::common::schema_helpers::put_map(
                    doc.raw_doc_for_corruption_fixture(),
                    &automerge::ROOT,
                    seaglass_document::project::graph_schema::EDITOR_GRAPH,
                ),
                "create editor graph map",
            )
        });
        let nodes_obj = must_ok(
            seaglass_document::common::schema_helpers::get_map(
                doc.doc(),
                &graph_obj,
                seaglass_document::project::graph_schema::NODES,
            ),
            "read graph nodes map",
        )
        .unwrap_or_else(|| {
            must_ok(
                seaglass_document::common::schema_helpers::put_map(
                    doc.raw_doc_for_corruption_fixture(),
                    &graph_obj,
                    seaglass_document::project::graph_schema::NODES,
                ),
                "create graph nodes map",
            )
        });
        let node_obj = must_ok(
            seaglass_document::common::schema_helpers::put_map(
                doc.raw_doc_for_corruption_fixture(),
                &nodes_obj,
                "corrupt",
            ),
            "create corrupt graph node",
        );
        must_ok(
            seaglass_document::common::schema_helpers::put_string(
                doc.raw_doc_for_corruption_fixture(),
                &node_obj,
                seaglass_document::project::graph_schema::NODE_ID,
                Some(""),
            ),
            "write corrupt node id",
        );
        must_ok(
            seaglass_document::common::schema_helpers::put_string(
                doc.raw_doc_for_corruption_fixture(),
                &node_obj,
                seaglass_document::project::graph_schema::LABEL,
                Some("Corrupt"),
            ),
            "write corrupt node label",
        );
        must_ok(
            seaglass_document::common::schema_helpers::put_f64(
                doc.raw_doc_for_corruption_fixture(),
                &node_obj,
                seaglass_document::project::graph_schema::X,
                0.0,
            ),
            "write corrupt node x",
        );
        must_ok(
            seaglass_document::common::schema_helpers::put_f64(
                doc.raw_doc_for_corruption_fixture(),
                &node_obj,
                seaglass_document::project::graph_schema::Y,
                0.0,
            ),
            "write corrupt node y",
        );
    }

    let err = must_err(
        doc.materialize(),
        "corrupt graph should fail project materialization",
    );
    assert_error_mentions(&err, &["graph node id must not be empty"]);
}

// -----------------------------------------------------------------------
// Binary persistence
// -----------------------------------------------------------------------

#[test]
fn save_and_load_round_trip() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Node 1",
                x: 10.0,
                y: 20.0,
                input_ports: &[data_port()],
                output_ports: &[data_port()],
            },
        ),
        "add graph node for save round trip",
    );

    let bytes = doc.save();
    let mut restored = must_ok(
        seaglass_document::project::ProjectDocument::from_bytes(&bytes),
        "load project bytes",
    );
    let snap = materialize_cached(&mut restored);
    assert_eq!(snap.editor_graph.node_count(), 1);
    assert_eq!(snap.pipeline.pipeline.len(), 1);
}

// -----------------------------------------------------------------------
// Graph node mutations
// -----------------------------------------------------------------------

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn add_graph_node_creates_in_both() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Alpha",
                x: 50.0,
                y: 100.0,
                input_ports: &[data_port()],
                output_ports: &[data_port()],
            },
        ),
        "add graph node to both",
    );

    let snap = must_ok(doc.materialize_fresh(), "materialize fresh after graph add");

    // Graph side
    assert_eq!(snap.editor_graph.node_count(), 1);
    let gnode = must_some(snap.editor_graph.node("n1"), "graph node n1");
    assert_eq!(gnode.label, "Alpha");
    assert!((gnode.x - 50.0).abs() < 0.01);
    assert!((gnode.y - 100.0).abs() < 0.01);
    assert_eq!(gnode.input_ports.len(), 1);
    assert_eq!(gnode.output_ports.len(), 1);

    // Pipeline side
    assert_eq!(snap.pipeline.pipeline.len(), 1);
    assert_eq!(snap.pipeline.pipeline[0].id, "n1");
    assert_eq!(snap.pipeline.pipeline[0].name, "Alpha");
}
