fn assert_raw_graph_node_position(
    doc: &seaglass_document::project::ProjectDocument,
    node_id: &str,
    expected: ExpectedGraphNodePosition,
) {
    let nodes_obj = raw_graph_nodes_object(doc);
    let node_obj = must_ok(
        seaglass_document::common::schema_helpers::get_map(doc.doc(), &nodes_obj, node_id),
        "read raw graph node map",
    );
    let node_obj = must_some(node_obj, "raw graph node map");
    let x = must_ok(
        seaglass_document::common::schema_helpers::get_f64(
            doc.doc(),
            &node_obj,
            seaglass_document::project::graph_schema::X,
        ),
        "read raw graph node x",
    );
    let y = must_ok(
        seaglass_document::common::schema_helpers::get_f64(
            doc.doc(),
            &node_obj,
            seaglass_document::project::graph_schema::Y,
        ),
        "read raw graph node y",
    );
    assert_eq!(x, Some(expected.x));
    assert_eq!(y, Some(expected.y));
}

fn first_graph_edge_object(doc: &seaglass_document::project::ProjectDocument) -> automerge::ObjId {
    let edges_obj = raw_graph_edges_object(doc);
    let entry = must_ok(doc.doc().get(&edges_obj, 0), "read raw graph edge");
    let (value, object_id) = must_some(entry, "raw graph edge entry");
    match value {
        automerge::Value::Object(automerge::ObjType::Map) => object_id,
        other => {
            assert!(false, "expected graph edge map, got {other:?}");
            std::process::abort();
        }
    }
}

fn raw_graph_edge_count(doc: &seaglass_document::project::ProjectDocument) -> usize {
    let edges_obj = raw_graph_edges_object(doc);
    doc.doc().length(&edges_obj)
}

fn assert_raw_pipeline_node_input_source(
    doc: &seaglass_document::project::ProjectDocument,
    index: usize,
    expected: &str,
) {
    let node_obj = pipeline_node_object_at(doc, index);
    let input_source = must_ok(
        seaglass_document::common::schema_helpers::get_string(
            doc.doc(),
            &node_obj,
            seaglass_document::pipeline::schema::INPUT_SOURCE,
        ),
        "read raw pipeline node input source",
    );
    assert_eq!(input_source.as_deref(), Some(expected));
}

fn assert_raw_pipeline_node_input_source_missing(
    doc: &seaglass_document::project::ProjectDocument,
    index: usize,
) {
    let node_obj = pipeline_node_object_at(doc, index);
    let input_source = must_ok(
        seaglass_document::common::schema_helpers::get_string(
            doc.doc(),
            &node_obj,
            seaglass_document::pipeline::schema::INPUT_SOURCE,
        ),
        "read raw pipeline node input_source",
    );
    assert!(
        input_source.is_none(),
        "raw pipeline input_source was mutated"
    );
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn raw_metadata_description(doc: &seaglass_document::project::ProjectDocument) -> String {
    let metadata_obj = must_ok(
        seaglass_document::common::schema_helpers::get_map(
            doc.doc(),
            &automerge::ROOT,
            seaglass_document::pipeline::schema::METADATA,
        ),
        "read raw metadata map",
    );
    let metadata_obj = must_some(metadata_obj, "raw metadata map");
    let description = must_ok(
        seaglass_document::common::schema_helpers::get_string(
            doc.doc(),
            &metadata_obj,
            seaglass_document::pipeline::schema::DESCRIPTION,
        ),
        "read raw metadata description",
    );
    description.unwrap_or_default()
}

fn delete_first_pipeline_node_id(doc: &mut seaglass_document::project::ProjectDocument) {
    let node_obj = first_pipeline_node_object(doc);
    must_ok(
        doc.raw_doc_for_corruption_fixture()
            .delete(&node_obj, seaglass_document::pipeline::schema::ID),
        "delete stored pipeline id",
    );
}

fn add_cascade_test_nodes(doc: &mut seaglass_document::project::ProjectDocument) {
    const CASCADE_SOURCE_NODE_ID: &str = "a";
    const CASCADE_SOURCE_LABEL: &str = "A";
    const CASCADE_MIDDLE_NODE_ID: &str = "b";
    const CASCADE_MIDDLE_LABEL: &str = "B";
    const CASCADE_SINK_NODE_ID: &str = "c";
    const CASCADE_SINK_LABEL: &str = "C";

    debug_assert!(!CASCADE_SOURCE_NODE_ID.is_empty());
    debug_assert!(!CASCADE_SOURCE_LABEL.is_empty());
    debug_assert!(!CASCADE_MIDDLE_NODE_ID.is_empty());
    debug_assert!(!CASCADE_MIDDLE_LABEL.is_empty());
    debug_assert!(!CASCADE_SINK_NODE_ID.is_empty());
    debug_assert!(!CASCADE_SINK_LABEL.is_empty());

    must_ok(
        add_graph_node(
            doc,
            GraphNodeSpec {
                node_id: CASCADE_SOURCE_NODE_ID,
                label: CASCADE_SOURCE_LABEL,
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[data_port()],
            },
        ),
        "add node a for cascade",
    );
    must_ok(
        add_graph_node(
            doc,
            GraphNodeSpec {
                node_id: CASCADE_MIDDLE_NODE_ID,
                label: CASCADE_MIDDLE_LABEL,
                x: 100.0,
                y: 0.0,
                input_ports: &[data_port()],
                output_ports: &[data_port()],
            },
        ),
        "add node b for cascade",
    );
    must_ok(
        add_graph_node(
            doc,
            GraphNodeSpec {
                node_id: CASCADE_SINK_NODE_ID,
                label: CASCADE_SINK_LABEL,
                x: 200.0,
                y: 0.0,
                input_ports: &[data_port()],
                output_ports: &[],
            },
        ),
        "add node c for cascade",
    );
}

fn cascade_edge_ports(
    doc: &mut seaglass_document::project::ProjectDocument,
) -> (
    seaglass_types::pipeline::port::PortId,
    seaglass_types::pipeline::port::PortId,
    seaglass_types::pipeline::port::PortId,
    seaglass_types::pipeline::port::PortId,
) {
    const CASCADE_SOURCE_NODE_ID: &str = "a";
    const CASCADE_MIDDLE_NODE_ID: &str = "b";
    const CASCADE_SINK_NODE_ID: &str = "c";

    debug_assert!(!CASCADE_SOURCE_NODE_ID.is_empty());
    debug_assert!(!CASCADE_MIDDLE_NODE_ID.is_empty());
    debug_assert!(!CASCADE_SINK_NODE_ID.is_empty());

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh before cascade removal",
    );
    let a_output_endpoint = must_some(
        snap.editor_graph.node(CASCADE_SOURCE_NODE_ID),
        "node a before cascade removal",
    )
    .output_ports[0]
        .id;
    let b_input_endpoint = must_some(
        snap.editor_graph.node(CASCADE_MIDDLE_NODE_ID),
        "node b input before cascade removal",
    )
    .input_ports[0]
        .id;
    let b_output_endpoint = must_some(
        snap.editor_graph.node(CASCADE_MIDDLE_NODE_ID),
        "node b output before cascade removal",
    )
    .output_ports[0]
        .id;
    let c_input_endpoint = must_some(
        snap.editor_graph.node(CASCADE_SINK_NODE_ID),
        "node c before cascade removal",
    )
    .input_ports[0]
        .id;
    (
        a_output_endpoint,
        b_input_endpoint,
        b_output_endpoint,
        c_input_endpoint,
    )
}

fn assert_error_mentions(err: &seaglass_document::common::DocumentError, snippets: &[&str]) {
    let rendered = err.to_string();
    let has_any_mention = snippets.iter().any(|snippet| rendered.contains(snippet));
    assert!(
        has_any_mention,
        "expected error to mention one of {snippets:?}, got: {rendered}"
    );
}
