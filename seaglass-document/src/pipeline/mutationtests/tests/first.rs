
    use automerge::transaction::Transactable;
use {automerge::ReadDoc};


    // -----------------------------------------------------------------------
    // Helpers
    // -----------------------------------------------------------------------

    fn make_doc() -> crate::pipeline::PipelineDocument {
        crate::pipeline::PipelineDocument::new()
    }

    struct NodeFixture<'a> {
        id: &'a str,
        name: &'a str,
    }

    fn make_node(fixture: NodeFixture<'_>) -> seaglass_types::pipeline::node::Node {
        let mut n = seaglass_types::pipeline::node::Node::new(fixture.id, fixture.name);
        n.input_source = seaglass_types::pipeline::input_source::InputSource::Original;
        n.position = Some(seaglass_types::pipeline::position::Position::new(100.0, 200.0));
        n
    }

    fn make_transform(col: &str, idx: u32) -> seaglass_types::pipeline::transformation::Transformation {
        seaglass_types::pipeline::transformation::Transformation {
            type_name: seaglass_types::parsed::TransformationType::Trim,
            column: col.to_string(),
            description: "test".to_string(),
            enabled: true,
            index: idx,
            params: Some(std::collections::HashMap::from([("key".to_string(), "val".to_string())])),
            ..seaglass_types::pipeline::transformation::Transformation::default()
        }
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn delete_pipeline_list(doc: &mut crate::pipeline::PipelineDocument) {
        doc.raw_doc_for_corruption_fixture()
            .delete(&automerge::ROOT, crate::pipeline::schema::PIPELINE)
            .expect("delete pipeline list");
        assert!(doc.doc().get(&automerge::ROOT, crate::pipeline::schema::PIPELINE).unwrap().is_none());
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn first_pipeline_node(doc: &crate::pipeline::PipelineDocument) -> automerge::ObjId {
        let pipeline = doc
            .doc()
            .get(&automerge::ROOT, crate::pipeline::schema::PIPELINE)
            .expect("read pipeline list");
        let pipeline = match pipeline {
            Some((automerge::Value::Object(automerge::ObjType::List), obj)) => obj,
            other => panic!("expected pipeline list, got {other:?}"),
        };
        match doc
            .doc()
            .get(&pipeline, 0)
            .expect("read first pipeline node")
        {
            Some((automerge::Value::Object(automerge::ObjType::Map), obj)) => obj,
            other => panic!("expected first pipeline node map, got {other:?}"),
        }
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn raw_pipeline_len(doc: &crate::pipeline::PipelineDocument) -> usize {
        let pipeline = doc
            .doc()
            .get(&automerge::ROOT, crate::pipeline::schema::PIPELINE)
            .expect("read pipeline list");
        let pipeline = match pipeline {
            Some((automerge::Value::Object(automerge::ObjType::List), obj)) => obj,
            other => panic!("expected pipeline list, got {other:?}"),
        };
        doc.doc().length(&pipeline)
    }

    fn raw_metadata_description(doc: &crate::pipeline::PipelineDocument) -> Option<String> {
        let metadata = doc
            .doc()
            .get(&automerge::ROOT, crate::pipeline::schema::METADATA)
            .expect("read metadata map");
        let metadata = match metadata {
            Some((automerge::Value::Object(automerge::ObjType::Map), obj)) => obj,
            other => panic!("expected metadata map, got {other:?}"),
        };
        match doc
            .doc()
            .get(&metadata, crate::pipeline::schema::DESCRIPTION)
            .expect("read metadata description")
        {
            Some((automerge::Value::Scalar(value), _)) => value.to_str().map(str::to_string),
            None => None,
            other => panic!("expected metadata description string, got {other:?}"),
        }
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn delete_first_pipeline_node_id(doc: &mut crate::pipeline::PipelineDocument) {
        let node = first_pipeline_node(doc);
        doc.raw_doc_for_corruption_fixture()
            .delete(&node, crate::pipeline::schema::ID)
            .expect("delete first pipeline node id");
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn assert_pipeline_list_missing(doc: &crate::pipeline::PipelineDocument) {
        assert!(doc.doc().get(&automerge::ROOT, crate::pipeline::schema::PIPELINE).unwrap().is_none());
    }

    fn assert_node_1_transforms_unchanged(doc: &crate::pipeline::PipelineDocument) {
        let p = doc
            .materialize_fresh()
            .expect("materialize after rejection");
        assert_eq!(p.pipeline[0].transformations.len(), 2);
        assert_eq!(p.pipeline[0].transformations[0].column, "col_a");
        assert_eq!(p.pipeline[0].transformations[1].column, "col_b");
    }

    fn make_populated_doc() -> crate::pipeline::PipelineDocument {
        let mut p = seaglass_types::pipeline::pipeline::Pipeline::create_pipeline("2026-01-01T00:00:00Z".to_string());
        let mut n1 = make_node(NodeFixture {
            id: "node_1",
            name: "First",
        });
        n1.transformations = vec![make_transform("col_a", 0), make_transform("col_b", 1)];
        let n2 = make_node(NodeFixture {
            id: "node_2",
            name: "Second",
        });
        p.pipeline = vec![n1, n2];
        p.force_rebuild_index();
        crate::pipeline::PipelineDocument::from_pipeline(&p)
    }

    // -----------------------------------------------------------------------
    // Task 2.1: Node mutations
    // -----------------------------------------------------------------------

    #[test]
    fn add_node_appends() {
        let mut doc = make_doc();
        let node = make_node(NodeFixture {
            id: "n1",
            name: "Added",
        });
        doc.add_node(&node).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline.len(), 1);
        assert_eq!(p.pipeline[0].id, "n1");
        assert_eq!(p.pipeline[0].name, "Added");
    }

    #[test]
    fn add_multiple_nodes() {
        let mut doc = make_doc();
        doc.add_node(&make_node(NodeFixture { id: "a", name: "A" }))
            .unwrap();
        doc.add_node(&make_node(NodeFixture { id: "b", name: "B" }))
            .unwrap();
        doc.add_node(&make_node(NodeFixture { id: "c", name: "C" }))
            .unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline.len(), 3);
        assert_eq!(p.pipeline[0].id, "a");
        assert_eq!(p.pipeline[1].id, "b");
        assert_eq!(p.pipeline[2].id, "c");
    }

    #[test]
    fn add_node_preserves_fields() {
        let mut doc = make_doc();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Full",
        });
        node.input_source = seaglass_types::pipeline::input_source::InputSource::Node("other".to_string());
        node.transformations = vec![make_transform("x", 0)];
        doc.add_node(&node).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(
            p.pipeline[0].input_source,
            seaglass_types::pipeline::input_source::InputSource::Node("other".to_string())
        );
        assert_eq!(p.pipeline[0].transformations.len(), 1);
        assert_eq!(p.pipeline[0].position, Some(seaglass_types::pipeline::position::Position::new(100.0, 200.0)));
    }

    #[test]
    fn add_node_rejects_empty_id_without_mutating() {
        let mut doc = make_doc();
        let mut node = make_node(NodeFixture {
            id: "valid",
            name: "Invalid",
        });
        node.id.clear();

        let err = doc.add_node(&node).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message)
                if message == "pipeline node id must not be empty"
        ));

        let p = doc
            .materialize_fresh()
            .expect("materialize after rejection");
        assert!(p.pipeline.is_empty());
    }
