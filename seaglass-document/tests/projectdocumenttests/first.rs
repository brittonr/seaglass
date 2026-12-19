use automerge::transaction::Transactable;
use automerge::ReadDoc;

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn must_some<T>(value: Option<T>, context: &str) -> T {
    match value {
        Some(inner) => inner,
        None => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn must_err<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> E {
    match result {
        Ok(_) => {
            assert!(false, "{context}: expected error");
            std::process::abort();
        }
        Err(error) => error,
    }
}

struct GraphNodeSpec<'a> {
    node_id: &'a str,
    label: &'a str,
    x: f32,
    y: f32,
    input_ports: &'a [seaglass_types::pipeline::port::PortSpec],
    output_ports: &'a [seaglass_types::pipeline::port::PortSpec],
}

fn make_project() -> seaglass_document::project::ProjectDocument {
    must_ok(
        seaglass_document::project::ProjectDocument::new(),
        "create empty project",
    )
}

fn materialize_cached(
    doc: &mut seaglass_document::project::ProjectDocument,
) -> &seaglass_document::project::ProjectSnapshot {
    must_ok(doc.materialize(), "materialize project")
}

fn data_port() -> seaglass_types::pipeline::port::PortSpec {
    seaglass_types::pipeline::port::PortSpec::new("data", "data")
}

fn add_graph_node(
    doc: &mut seaglass_document::project::ProjectDocument,
    node: GraphNodeSpec<'_>,
) -> Result<(), seaglass_document::common::DocumentError> {
    doc.add_graph_node(&seaglass_document::project::graph_mutations::NewGraphNode {
        node_id: node.node_id,
        label: node.label,
        x: node.x,
        y: node.y,
        input_ports: node.input_ports,
        output_ports: node.output_ports,
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn pipeline_node_object_at(
    doc: &seaglass_document::project::ProjectDocument,
    index: usize,
) -> automerge::ObjId {
    let pipeline_list = must_ok(
        seaglass_document::common::schema_helpers::get_list(
            doc.doc(),
            &automerge::ROOT,
            seaglass_document::pipeline::schema::PIPELINE,
        ),
        "read pipeline list for raw access",
    );
    let pipeline_list = must_some(pipeline_list, "pipeline list before raw access");
    let entry = must_ok(
        doc.doc().get(&pipeline_list, index),
        "read pipeline entry for raw access",
    );
    let (value, object_id) = must_some(entry, "pipeline entry before raw access");
    match value {
        automerge::Value::Object(automerge::ObjType::Map) => object_id,
        other => {
            assert!(false, "expected pipeline entry map, got {other:?}");
            std::process::abort();
        }
    }
}

fn first_pipeline_node_object(
    doc: &seaglass_document::project::ProjectDocument,
) -> automerge::ObjId {
    pipeline_node_object_at(doc, 0)
}

fn assert_raw_pipeline_node_name(
    doc: &seaglass_document::project::ProjectDocument,
    index: usize,
    expected: &str,
) {
    let node_obj = pipeline_node_object_at(doc, index);
    let name = must_ok(
        seaglass_document::common::schema_helpers::get_string(
            doc.doc(),
            &node_obj,
            seaglass_document::pipeline::schema::NAME,
        ),
        "read raw pipeline node name",
    );
    assert_eq!(name.as_deref(), Some(expected));
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn raw_graph_nodes_object(doc: &seaglass_document::project::ProjectDocument) -> automerge::ObjId {
    let graph_obj = must_ok(
        seaglass_document::common::schema_helpers::get_map(
            doc.doc(),
            &automerge::ROOT,
            seaglass_document::project::graph_schema::EDITOR_GRAPH,
        ),
        "read raw editor graph map",
    );
    let graph_obj = must_some(graph_obj, "raw editor graph map");
    let nodes_obj = must_ok(
        seaglass_document::common::schema_helpers::get_map(
            doc.doc(),
            &graph_obj,
            seaglass_document::project::graph_schema::NODES,
        ),
        "read raw graph nodes map",
    );
    must_some(nodes_obj, "raw graph nodes map")
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn raw_graph_edges_object(doc: &seaglass_document::project::ProjectDocument) -> automerge::ObjId {
    let graph_obj = must_ok(
        seaglass_document::common::schema_helpers::get_map(
            doc.doc(),
            &automerge::ROOT,
            seaglass_document::project::graph_schema::EDITOR_GRAPH,
        ),
        "read raw editor graph map",
    );
    let graph_obj = must_some(graph_obj, "raw editor graph map");
    let edges_obj = must_ok(
        seaglass_document::common::schema_helpers::get_list(
            doc.doc(),
            &graph_obj,
            seaglass_document::project::graph_schema::EDGES,
        ),
        "read raw graph edges list",
    );
    must_some(edges_obj, "raw graph edges list")
}

fn assert_raw_graph_node_exists(doc: &seaglass_document::project::ProjectDocument, node_id: &str) {
    let nodes_obj = raw_graph_nodes_object(doc);
    let node_obj = must_ok(
        seaglass_document::common::schema_helpers::get_map(doc.doc(), &nodes_obj, node_id),
        "read raw graph node map",
    );
    assert!(node_obj.is_some(), "raw graph node {node_id} was mutated");
}

fn assert_raw_graph_node_absent(doc: &seaglass_document::project::ProjectDocument, node_id: &str) {
    let nodes_obj = raw_graph_nodes_object(doc);
    let node_obj = must_ok(
        seaglass_document::common::schema_helpers::get_map(doc.doc(), &nodes_obj, node_id),
        "read raw graph node map",
    );
    assert!(node_obj.is_none(), "raw graph node {node_id} was created");
}

fn raw_pipeline_node_count(doc: &seaglass_document::project::ProjectDocument) -> usize {
    let pipeline_list = must_ok(
        seaglass_document::common::schema_helpers::get_list(
            doc.doc(),
            &automerge::ROOT,
            seaglass_document::pipeline::schema::PIPELINE,
        ),
        "read raw pipeline list",
    );
    let pipeline_list = must_some(pipeline_list, "raw pipeline list");
    doc.doc().length(&pipeline_list)
}

fn raw_pipeline_list_object(doc: &seaglass_document::project::ProjectDocument) -> automerge::ObjId {
    let pipeline_list = must_ok(
        seaglass_document::common::schema_helpers::get_list(
            doc.doc(),
            &automerge::ROOT,
            seaglass_document::pipeline::schema::PIPELINE,
        ),
        "read raw pipeline list",
    );
    must_some(pipeline_list, "raw pipeline list")
}

fn delete_pipeline_node_at(doc: &mut seaglass_document::project::ProjectDocument, index: usize) {
    let pipeline_list = raw_pipeline_list_object(doc);
    must_ok(
        doc.raw_doc_for_corruption_fixture()
            .delete(&pipeline_list, index),
        "delete raw pipeline node",
    );
}

fn first_graph_node_input_ports(
    doc: &seaglass_document::project::ProjectDocument,
    node_id: &str,
) -> automerge::ObjId {
    let nodes_obj = raw_graph_nodes_object(doc);
    let node_obj = must_ok(
        seaglass_document::common::schema_helpers::get_map(doc.doc(), &nodes_obj, node_id),
        "read raw graph node map",
    );
    let node_obj = must_some(node_obj, "raw graph node map");
    let incoming_connectors = must_ok(
        seaglass_document::common::schema_helpers::get_list(
            doc.doc(),
            &node_obj,
            seaglass_document::project::graph_schema::INPUT_PORTS,
        ),
        "read raw graph input ports",
    );
    must_some(incoming_connectors, "raw graph input ports")
}

struct ExpectedGraphNodePosition {
    x: f64,
    y: f64,
}
