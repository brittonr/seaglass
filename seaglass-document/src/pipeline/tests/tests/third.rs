    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn hydrate_empty_pipeline() {
        let p = make_empty_pipeline();
        let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
        // Should produce a valid doc with zero nodes
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert!(result.pipeline.is_empty());
    }

    #[test]
    fn hydrate_single_node_no_transforms() {
        let mut p = make_empty_pipeline();
        let node = make_node(NodeFixture {
            id: "n1",
            name: "First",
        });
        p.pipeline = vec![node];
        p.force_rebuild_index();

        let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert_eq!(result.pipeline.len(), 1);
        assert_eq!(result.pipeline[0].id, "n1");
        assert_eq!(result.pipeline[0].name, "First");
    }

    #[test]
    fn hydrate_multiple_transformations() {
        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Transforms",
        });
        node.transformations = vec![make_transformation("col_a", seaglass_types::parsed::TransformationType::Trim), {
            let mut t = make_transformation("col_b", seaglass_types::parsed::TransformationType::UpperCase);
            t.index = 1;
            t
        }];
        p.pipeline = vec![node];
        p.force_rebuild_index();

        let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert_eq!(result.pipeline[0].transformations.len(), 2);
        assert_eq!(result.pipeline[0].transformations[0].column, "col_a");
        assert_eq!(result.pipeline[0].transformations[1].column, "col_b");
    }

    #[test]
    fn hydrate_rejects_empty_node_id_without_mutating() {
        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "valid",
            name: "Invalid",
        });
        node.id.clear();
        p.pipeline = vec![node];

        assert_root_stays_empty_after_hydrate_error(&p, "pipeline node id must not be empty");
    }

    #[test]
    fn hydrate_rejects_empty_node_name_without_mutating() {
        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Invalid",
        });
        node.name.clear();
        p.pipeline = vec![node];

        assert_hydrate_validation_error(&p, "pipeline node 'n1' name must not be empty");
    }

    #[test]
    fn hydrate_rejects_duplicate_node_id_without_mutating() {
        let mut p = make_empty_pipeline();
        p.pipeline = vec![
            make_node(NodeFixture {
                id: "n1",
                name: "First",
            }),
            make_node(NodeFixture {
                id: "n1",
                name: "Duplicate",
            }),
        ];

        assert_hydrate_validation_error(&p, "pipeline node 'n1' already exists");
    }

    #[test]
    fn hydrate_rejects_non_finite_position_without_mutating() {
        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Invalid",
        });
        node.position = Some(seaglass_types::pipeline::position::Position::new(f32::NAN, 0.0));
        p.pipeline = vec![node];

        assert_hydrate_validation_error(&p, "pipeline node 'n1' position must be finite");
    }

    #[test]
    fn hydrate_rejects_empty_node_input_source_without_mutating() {
        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Invalid",
        });
        node.input_source = seaglass_types::pipeline::input_source::InputSource::Node(String::new());
        p.pipeline = vec![node];

        assert_hydrate_validation_error(
            &p,
            "pipeline node 'n1' input source node id must not be empty",
        );
    }

    #[test]
    fn hydrate_rejects_empty_join_source_without_mutating() {
        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Invalid",
        });
        node.join_source = Some(seaglass_types::pipeline::input_source::InputSource::NodeUnmatched(String::new()));
        p.pipeline = vec![node];

        assert_hydrate_validation_error(
            &p,
            "pipeline node 'n1' join source node id must not be empty",
        );
    }

    #[test]
    fn hydrate_rejects_invalid_transformation_boundary_values_without_mutating() {
        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Invalid",
        });
        let mut transform = make_transformation("col_a", seaglass_types::parsed::TransformationType::Trim);
        transform.output_mode = seaglass_types::pipeline::transformation::OutputMode::CustomColumn(String::new());
        node.transformations = vec![transform];
        p.pipeline = vec![node];

        assert_hydrate_validation_error(
            &p,
            "pipeline node 'n1' transformation output column must not be empty",
        );
    }

    #[test]
    fn hydrate_rejects_empty_transformation_parameter_key_without_mutating() {
        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Invalid",
        });
        let mut transform = make_transformation("col_a", seaglass_types::parsed::TransformationType::Trim);
        transform.params = Some(std::collections::HashMap::from([(String::new(), "value".to_string())]));
        node.transformations = vec![transform];
        p.pipeline = vec![node];

        assert_hydrate_validation_error(
            &p,
            "pipeline node 'n1' transformation parameter key must not be empty",
        );
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete document fixture result"))]
    fn hydrate_rejects_invalid_validation_boundary_values_without_mutating() {
        let cases = [
            (
                empty_expression_validation(),
                "expression must not be empty",
            ),
            (empty_column_validation(), "column must not be empty"),
            (empty_severity_validation(), "severity must not be empty"),
            (
                empty_where_clause_validation(),
                "where clause must not be empty",
            ),
            (
                empty_error_message_validation(),
                "error message must not be empty",
            ),
            (empty_color_validation(), "color must not be empty"),
            (empty_tag_validation(), "tag must not be empty"),
        ];

        for (validation, expected_suffix) in cases {
            assert_hydrate_rejects_validation(
                validation,
                &format!("pipeline node 'n1' validation 'check_positive' {expected_suffix}"),
            );
        }
    }

    #[test]
    fn hydrate_transformation_into_rejects_empty_custom_type_without_mutating() {
        let mut doc = automerge::AutoCommit::new();
        let transform_obj = automerge::ROOT;
        let mut transform = make_transformation("col_a", seaglass_types::parsed::TransformationType::Custom(String::new()));
        transform.params = None;

        let err = crate::pipeline::hydrate::hydrate_transformation_into(&mut doc, &transform_obj, &transform)
            .expect_err("invalid standalone transformation should fail hydration");
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message)
                if message == "pipeline transformation type must not be empty"
        ));
        assert!(
            crate::common::schema_helpers::get_string(&doc, &transform_obj, crate::pipeline::schema::TYPE_NAME)
                .expect("type lookup failed")
                .is_none(),
            "failed transformation hydration must not write type name"
        );
    }

    // -----------------------------------------------------------------------
    // Materialize tests
    // -----------------------------------------------------------------------
