    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn add_node_rejects_empty_id_without_creating_missing_pipeline_list() {
        let mut doc = make_doc();
        delete_pipeline_list(&mut doc);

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
        assert_pipeline_list_missing(&doc);
    }

    #[test]
    fn add_node_rejects_empty_name_without_mutating() {
        let mut doc = make_doc();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Invalid",
        });
        node.name.clear();

        let err = doc.add_node(&node).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message)
                if message == "pipeline node 'n1' name must not be empty"
        ));

        let p = doc
            .materialize_fresh()
            .expect("materialize after rejection");
        assert!(p.pipeline.is_empty());
    }

    #[test]
    fn add_node_rejects_duplicate_id_without_mutating() {
        let mut doc = make_populated_doc();
        let node = make_node(NodeFixture {
            id: "node_1",
            name: "Duplicate",
        });

        let err = doc.add_node(&node).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message)
                if message == "pipeline node 'node_1' already exists"
        ));

        let p = doc
            .materialize_fresh()
            .expect("materialize after rejection");
        assert_eq!(p.pipeline.len(), 2);
        assert_eq!(p.pipeline[0].id, "node_1");
        assert_eq!(p.pipeline[0].name, "First");
        assert_eq!(p.pipeline[1].id, "node_2");
    }

    #[test]
    fn add_node_rejects_missing_existing_node_id_without_appending() {
        let mut doc = make_populated_doc();
        let initial_len = raw_pipeline_len(&doc);
        delete_first_pipeline_node_id(&mut doc);
        let node = make_node(NodeFixture {
            id: "node_3",
            name: "Third",
        });

        let err = doc.add_node(&node).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::MaterializeError(message)
                if message == "pipeline node id must be a string"
        ));
        assert_eq!(raw_pipeline_len(&doc), initial_len);
    }

    #[test]
    fn add_node_rejects_non_finite_position_without_mutating() {
        let mut doc = make_doc();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Invalid",
        });
        node.position = Some(seaglass_types::pipeline::position::Position::new(f32::INFINITY, 0.0));

        let err = doc.add_node(&node).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message)
                if message == "pipeline node 'n1' position must be finite"
        ));

        let p = doc
            .materialize_fresh()
            .expect("materialize after rejection");
        assert!(p.pipeline.is_empty());
    }

    #[test]
    fn remove_node_by_id() {
        let mut doc = make_populated_doc();
        doc.remove_node("node_1").unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline.len(), 1);
        assert_eq!(p.pipeline[0].id, "node_2");
    }

    #[test]
    fn remove_node_not_found() {
        let mut doc = make_populated_doc();
        let err = doc.remove_node("nonexistent").unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::NotFound(_)
        ));
    }

    #[test]
    fn remove_last_node_leaves_empty() {
        let mut doc = make_doc();
        doc.add_node(&make_node(NodeFixture {
            id: "only",
            name: "Only",
        }))
        .unwrap();
        doc.remove_node("only").unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert!(p.pipeline.is_empty());
    }

    #[test]
    fn update_node_name() {
        let mut doc = make_populated_doc();
        doc.update_node_name("node_1", "Renamed").unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline[0].name, "Renamed");
        // Other node unchanged
        assert_eq!(p.pipeline[1].name, "Second");
    }

    #[test]
    fn update_node_name_not_found() {
        let mut doc = make_populated_doc();
        let err = doc.update_node_name("missing", "X").unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::NotFound(_)
        ));
    }

    #[test]
    fn update_node_name_rejects_empty_name_without_mutating() {
        let mut doc = make_populated_doc();

        let err = doc.update_node_name("node_1", "").unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message)
                if message == "pipeline node 'node_1' name must not be empty"
        ));

        let p = doc
            .materialize_fresh()
            .expect("materialize after rejection");
        assert_eq!(p.pipeline[0].name, "First");
        assert_eq!(p.pipeline[1].name, "Second");
    }

    #[test]
    fn update_node_position() {
        let mut doc = make_populated_doc();
        doc.update_node_position("node_2", 500.0, 600.0).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline[1].position, Some(seaglass_types::pipeline::position::Position::new(500.0, 600.0)));
        // First node unchanged
        assert_eq!(p.pipeline[0].position, Some(seaglass_types::pipeline::position::Position::new(100.0, 200.0)));
    }

    #[test]
    fn update_node_position_creates_if_missing() {
        let mut doc = make_doc();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "No Pos",
        });
        node.position = None;
        doc.add_node(&node).unwrap();

        doc.update_node_position("n1", 42.0, 99.0).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline[0].position, Some(seaglass_types::pipeline::position::Position::new(42.0, 99.0)));
    }

    #[test]
    fn update_node_position_rejects_non_finite_without_mutating() {
        let mut doc = make_populated_doc();

        let err = doc
            .update_node_position("node_1", f32::NAN, 600.0)
            .unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message)
                if message == "pipeline node 'node_1' position must be finite"
        ));

        let p = doc
            .materialize_fresh()
            .expect("materialize after rejection");
        assert_eq!(p.pipeline[0].position, Some(seaglass_types::pipeline::position::Position::new(100.0, 200.0)));
        assert_eq!(p.pipeline[1].position, Some(seaglass_types::pipeline::position::Position::new(100.0, 200.0)));
    }
