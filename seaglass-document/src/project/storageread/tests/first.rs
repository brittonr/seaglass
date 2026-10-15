    use automerge::transaction::Transactable;

    use super::*;

    struct CorruptNode<'a> {
        node_id: &'a str,
        label: &'a str,
        x: f64,
        y: f64,
    }

    struct CorruptInputPort<'a> {
        id: u64,
        label: &'a str,
        type_tag: &'a str,
        direction: Option<&'a str>,
    }

    const FIRST_PORT_INDEX: usize = 0;

    fn sample_graph() -> seaglass_types::pipeline::editor_graph::EditorGraph {
        let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
        graph
            .add_node("node_a", "A", &[], &[seaglass_types::pipeline::port::PortSpec::new("out", "df")])
            .expect("add node_a");
        graph
            .add_node("node_b", "B", &[seaglass_types::pipeline::port::PortSpec::new("in", "df")], &[])
            .expect("add node_b");

        graph.node_mut("node_a").expect("node_a exists").x = 10.0;
        graph.node_mut("node_a").expect("node_a exists").y = 20.0;
        graph.node_mut("node_b").expect("node_b exists").x = 30.0;
        graph.node_mut("node_b").expect("node_b exists").y = 40.0;

        let source = graph.node("node_a").expect("node_a exists").output_ports[0].id;
        let target = graph.node("node_b").expect("node_b exists").input_ports[0].id;
        graph.add_edge(source, target).expect("add edge");
        graph
    }

    fn corrupt_graph_doc_with_node(corrupt_node: &CorruptNode<'_>) -> automerge::AutoCommit {
        let mut doc = automerge::AutoCommit::new();
        let graph_obj = put_map(&mut doc, &automerge::ROOT, crate::project::graph_schema::EDITOR_GRAPH).expect("create graph");
        let nodes_obj = put_map(&mut doc, &graph_obj, crate::project::graph_schema::NODES).expect("create nodes");
        let node_obj = put_map(&mut doc, &nodes_obj, "stored_node").expect("create node");
        put_string(&mut doc, &node_obj, crate::project::graph_schema::NODE_ID, Some(corrupt_node.node_id))
            .expect("write node id");
        put_string(&mut doc, &node_obj, crate::project::graph_schema::LABEL, Some(corrupt_node.label)).expect("write label");
        put_f64(&mut doc, &node_obj, crate::project::graph_schema::X, corrupt_node.x).expect("write x");
        put_f64(&mut doc, &node_obj, crate::project::graph_schema::Y, corrupt_node.y).expect("write y");
        doc
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete document fixture result"))]
    fn corrupt_graph_doc_with_input_port(corrupt_port: &CorruptInputPort<'_>) -> automerge::AutoCommit {
        let mut doc = corrupt_graph_doc_with_node(&CorruptNode {
            node_id: "node_a",
            label: "A",
            x: 0.0,
            y: 0.0,
        });
        let graph_obj = get_map(&doc, &automerge::ROOT, crate::project::graph_schema::EDITOR_GRAPH)
            .expect("read graph")
            .expect("graph exists");
        let nodes_obj = get_map(&doc, &graph_obj, crate::project::graph_schema::NODES)
            .expect("read nodes")
            .expect("nodes exists");
        let node_obj = get_map(&doc, &nodes_obj, "stored_node")
            .expect("read node")
            .expect("node exists");
        let inputs_obj = put_list(&mut doc, &node_obj, crate::project::graph_schema::INPUT_PORTS).expect("create inputs");
        let input_obj =
            insert_map_in_list(&mut doc, &inputs_obj, FIRST_PORT_INDEX).expect("create port");
        put_u64(&mut doc, &input_obj, crate::project::graph_schema::PORT_ID, corrupt_port.id).expect("write port id");
        put_string(
            &mut doc,
            &input_obj,
            crate::project::graph_schema::PORT_LABEL,
            Some(corrupt_port.label),
        )
        .expect("write port label");
        put_string(
            &mut doc,
            &input_obj,
            crate::project::graph_schema::TYPE_TAG,
            Some(corrupt_port.type_tag),
        )
        .expect("write type tag");
        if let Some(direction) = corrupt_port.direction {
            put_string(&mut doc, &input_obj, crate::project::graph_schema::DIRECTION, Some(direction))
                .expect("write direction");
        }
        doc
    }

    fn delete_first_input_port_key(doc: &mut automerge::AutoCommit, key: &str) {
        let graph_obj = get_map(doc, &automerge::ROOT, crate::project::graph_schema::EDITOR_GRAPH)
            .expect("read graph")
            .expect("graph exists");
        let nodes_obj = get_map(doc, &graph_obj, crate::project::graph_schema::NODES)
            .expect("read nodes")
            .expect("nodes exists");
        let node_obj = get_map(doc, &nodes_obj, "stored_node")
            .expect("read node")
            .expect("node exists");
        let inputs_obj = get_list(doc, &node_obj, crate::project::graph_schema::INPUT_PORTS)
            .expect("read inputs")
            .expect("inputs exist");
        let connector_obj = get_list_map(doc, &inputs_obj, FIRST_PORT_INDEX)
            .expect("read input port")
            .expect("input port exists");
        doc.delete(&connector_obj, key)
            .expect("delete input port key");
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete document fixture result"))]
    fn append_duplicate_first_edge(doc: &mut automerge::AutoCommit) {
        let graph_obj = get_map(doc, &automerge::ROOT, crate::project::graph_schema::EDITOR_GRAPH)
            .expect("read graph")
            .expect("graph exists");
        let edges_list = get_list(doc, &graph_obj, crate::project::graph_schema::EDGES)
            .expect("read edges")
            .expect("edges exists");
        let first_edge = get_list_map(doc, &edges_list, 0)
            .expect("read first edge")
            .expect("first edge exists");
        let source = get_u64(doc, &first_edge, crate::project::graph_schema::SOURCE)
            .expect("read source")
            .expect("source exists");
        let target = get_u64(doc, &first_edge, crate::project::graph_schema::TARGET)
            .expect("read target")
            .expect("target exists");
        let duplicate_edge = insert_map_in_list(doc, &edges_list, list_length(doc, &edges_list))
            .expect("append duplicate edge");
        put_u64(doc, &duplicate_edge, crate::project::graph_schema::SOURCE, source).expect("write source");
        put_u64(doc, &duplicate_edge, crate::project::graph_schema::TARGET, target).expect("write target");
    }

    fn delete_first_stored_node_coordinate(doc: &mut automerge::AutoCommit, coordinate: GraphNodeCoordinate) {
        let graph_obj = get_map(doc, &automerge::ROOT, crate::project::graph_schema::EDITOR_GRAPH)
            .expect("read graph")
            .expect("graph exists");
        let nodes_obj = get_map(doc, &graph_obj, crate::project::graph_schema::NODES)
            .expect("read nodes")
            .expect("nodes exists");
        let node_obj = get_map(doc, &nodes_obj, "stored_node")
            .expect("read node")
            .expect("node exists");
        doc.delete(&node_obj, coordinate.key())
            .expect("delete coordinate");
    }

    fn overwrite_first_edge_target(doc: &mut automerge::AutoCommit, target: u64) {
        let graph_obj = get_map(doc, &automerge::ROOT, crate::project::graph_schema::EDITOR_GRAPH)
            .expect("read graph")
            .expect("graph exists");
        let edges_list = get_list(doc, &graph_obj, crate::project::graph_schema::EDGES)
            .expect("read edges")
            .expect("edges exists");
        let first_edge = get_list_map(doc, &edges_list, 0)
            .expect("read first edge")
            .expect("first edge exists");
        put_u64(doc, &first_edge, crate::project::graph_schema::TARGET, target).expect("write target");
    }

    fn assert_materialize_error_contains(doc: &automerge::AutoCommit, expected: &str) {
        let err = materialize_graph(doc, &automerge::ROOT).expect_err("corrupt graph rejected");
        assert!(
            err.to_string().contains(expected),
            "expected {expected:?} in {err}"
        );
    }
