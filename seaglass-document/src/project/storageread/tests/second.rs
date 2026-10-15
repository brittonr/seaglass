    #[test]
    fn materialize_graph_missing_key_returns_empty_graph() {
        let doc = automerge::AutoCommit::new();
        let graph = materialize_graph(&doc, &automerge::ROOT).expect("materialize empty graph");

        assert_eq!(graph.nodes().count(), 0);
        assert_eq!(graph.edges().len(), 0);
    }

    #[test]
    fn materialize_graph_round_trip_preserves_structure() {
        let graph = sample_graph();
        let mut doc = automerge::AutoCommit::new();
        crate::project::graph_hydrate::hydrate_graph(&mut doc, &automerge::ROOT, &graph);

        let materialized = materialize_graph(&doc, &automerge::ROOT).expect("materialize graph");

        assert_eq!(materialized.nodes().count(), 2);
        assert_eq!(materialized.edges().len(), 1);
        assert_eq!(materialized.node("node_a").expect("node_a").x, 10.0);
        assert_eq!(materialized.node("node_a").expect("node_a").y, 20.0);
        assert_eq!(materialized.node("node_b").expect("node_b").x, 30.0);
        assert_eq!(materialized.node("node_b").expect("node_b").y, 40.0);

        let source = materialized.node("node_a").expect("node_a").output_ports[0].id;
        let target = materialized.node("node_b").expect("node_b").input_ports[0].id;
        assert_eq!(materialized.edges()[0].source, source);
        assert_eq!(materialized.edges()[0].target, target);
    }

    #[test]
    fn materialize_graph_rejects_empty_stored_node_id() {
        let doc = corrupt_graph_doc_with_node(&CorruptNode {
            node_id: "",
            label: "A",
            x: 0.0,
            y: 0.0,
        });

        assert_materialize_error_contains(&doc, "editor graph node id must not be empty");
    }

    #[test]
    fn materialize_graph_rejects_empty_stored_label() {
        let doc = corrupt_graph_doc_with_node(&CorruptNode {
            node_id: "node_a",
            label: "",
            x: 0.0,
            y: 0.0,
        });

        assert_materialize_error_contains(
            &doc,
            "editor graph node 'node_a' label must not be empty",
        );
    }

    #[test]
    fn materialize_graph_rejects_non_finite_stored_position() {
        let doc = corrupt_graph_doc_with_node(&CorruptNode {
            node_id: "node_a",
            label: "A",
            x: f64::INFINITY,
            y: 0.0,
        });

        assert_materialize_error_contains(
            &doc,
            "editor graph node 'node_a' position must be finite",
        );
    }

    #[test]
    fn materialize_graph_rejects_missing_stored_position_coordinate() {
        let mut doc = corrupt_graph_doc_with_node(&CorruptNode {
            node_id: "node_a",
            label: "A",
            x: 10.0,
            y: 20.0,
        });
        delete_first_stored_node_coordinate(&mut doc, GraphNodeCoordinate::X);

        assert_materialize_error_contains(&doc, "editor graph node coordinate 'x' missing");
    }

    #[test]
    fn materialize_graph_rejects_duplicate_stored_edge() {
        let graph = sample_graph();
        let mut doc = automerge::AutoCommit::new();
        crate::project::graph_hydrate::hydrate_graph(&mut doc, &automerge::ROOT, &graph);
        append_duplicate_first_edge(&mut doc);

        assert_materialize_error_contains(&doc, "duplicate editor graph edge at index 1");
    }

    #[test]
    fn materialize_graph_rejects_null_stored_edge_source() {
        let graph = sample_graph();
        let mut doc = automerge::AutoCommit::new();
        crate::project::graph_hydrate::hydrate_graph(&mut doc, &automerge::ROOT, &graph);
        let graph_obj = get_map(&doc, &automerge::ROOT, crate::project::graph_schema::EDITOR_GRAPH)
            .expect("read graph")
            .expect("graph exists");
        let edges_list = get_list(&doc, &graph_obj, crate::project::graph_schema::EDGES)
            .expect("read edges")
            .expect("edges exists");
        let first_edge = get_list_map(&doc, &edges_list, 0)
            .expect("read first edge")
            .expect("first edge exists");
        put_u64(&mut doc, &first_edge, crate::project::graph_schema::SOURCE, 0).expect("corrupt source");

        assert_materialize_error_contains(&doc, "source port id must not be null");
    }

    #[test]
    fn materialize_graph_rejects_unmapped_stored_edge_target() {
        let graph = sample_graph();
        let mut doc = automerge::AutoCommit::new();
        crate::project::graph_hydrate::hydrate_graph(&mut doc, &automerge::ROOT, &graph);
        overwrite_first_edge_target(&mut doc, u64::MAX);

        assert_materialize_error_contains(
            &doc,
            "editor graph edge target port port:18446744073709551615 not found",
        );
    }

    #[test]
    fn materialize_graph_rejects_missing_stored_port_id() {
        let mut doc = corrupt_graph_doc_with_input_port(&CorruptInputPort {
            id: 1,
            label: "input",
            type_tag: "df",
            direction: Some(crate::project::graph_schema::DIR_INPUT),
        });
        delete_first_input_port_key(&mut doc, crate::project::graph_schema::PORT_ID);

        assert_materialize_error_contains(&doc, "editor graph port id missing at index 0");
    }

    #[test]
    fn materialize_graph_rejects_null_stored_port_id() {
        let doc = corrupt_graph_doc_with_input_port(&CorruptInputPort {
            id: 0,
            label: "input",
            type_tag: "df",
            direction: Some(crate::project::graph_schema::DIR_INPUT),
        });

        assert_materialize_error_contains(&doc, "editor graph port id must not be null");
    }

    #[test]
    fn materialize_graph_rejects_missing_stored_port_label() {
        let mut doc = corrupt_graph_doc_with_input_port(&CorruptInputPort {
            id: 1,
            label: "input",
            type_tag: "df",
            direction: Some(crate::project::graph_schema::DIR_INPUT),
        });
        delete_first_input_port_key(&mut doc, crate::project::graph_schema::PORT_LABEL);

        assert_materialize_error_contains(&doc, "editor graph port label missing at index 0");
    }

    #[test]
    fn materialize_graph_rejects_empty_stored_port_label() {
        let doc = corrupt_graph_doc_with_input_port(&CorruptInputPort {
            id: 1,
            label: "",
            type_tag: "df",
            direction: Some(crate::project::graph_schema::DIR_INPUT),
        });

        assert_materialize_error_contains(&doc, "editor graph port label must not be empty");
    }

    #[test]
    fn materialize_graph_rejects_missing_stored_port_type_tag() {
        let mut doc = corrupt_graph_doc_with_input_port(&CorruptInputPort {
            id: 1,
            label: "input",
            type_tag: "df",
            direction: Some(crate::project::graph_schema::DIR_INPUT),
        });
        delete_first_input_port_key(&mut doc, crate::project::graph_schema::TYPE_TAG);

        assert_materialize_error_contains(&doc, "editor graph port type tag missing at index 0");
    }

    #[test]
    fn materialize_graph_rejects_empty_stored_port_type_tag() {
        let doc = corrupt_graph_doc_with_input_port(&CorruptInputPort {
            id: 1,
            label: "input",
            type_tag: "",
            direction: Some(crate::project::graph_schema::DIR_INPUT),
        });

        assert_materialize_error_contains(&doc, "editor graph port type tag must not be empty");
    }

    #[test]
    fn materialize_graph_rejects_missing_stored_port_direction() {
        let doc = corrupt_graph_doc_with_input_port(&CorruptInputPort {
            id: 1,
            label: "input",
            type_tag: "df",
            direction: None,
        });

        assert_materialize_error_contains(&doc, "editor graph port direction missing at index 0");
    }

    #[test]
    fn materialize_graph_rejects_invalid_stored_port_direction() {
        let doc = corrupt_graph_doc_with_input_port(&CorruptInputPort {
            id: 1,
            label: "input",
            type_tag: "df",
            direction: Some("sideways"),
        });

        assert_materialize_error_contains(
            &doc,
            "editor graph port direction 'sideways' is invalid at index 0",
        );
    }

    #[test]
    fn materialize_graph_rejects_mismatched_stored_port_direction() {
        let doc = corrupt_graph_doc_with_input_port(&CorruptInputPort {
            id: 1,
            label: "input",
            type_tag: "df",
            direction: Some(crate::project::graph_schema::DIR_OUTPUT),
        });

        assert_materialize_error_contains(
            &doc,
            "editor graph port direction 'output' does not match stored list 'input'",
        );
    }
