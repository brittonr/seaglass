    #[test]
    fn set_input_source_original() {
        let mut doc = make_populated_doc();
        doc.set_input_source("node_2", &seaglass_types::pipeline::input_source::InputSource::Node("node_1".to_string()))
            .unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(
            p.pipeline[1].input_source,
            seaglass_types::pipeline::input_source::InputSource::Node("node_1".to_string())
        );
    }

    #[test]
    fn set_input_source_back_to_original() {
        let mut doc = make_populated_doc();
        doc.set_input_source("node_2", &seaglass_types::pipeline::input_source::InputSource::Node("node_1".to_string()))
            .unwrap();
        doc.set_input_source("node_2", &seaglass_types::pipeline::input_source::InputSource::Original)
            .unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline[1].input_source, seaglass_types::pipeline::input_source::InputSource::Original);
    }

    #[test]
    fn set_input_source_rejects_empty_node_id_without_mutating() {
        let mut doc = make_populated_doc();

        let err = doc
            .set_input_source("node_2", &seaglass_types::pipeline::input_source::InputSource::Node(String::new()))
            .unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message)
                if message == "pipeline node 'node_2' input source node id must not be empty"
        ));

        let p = doc
            .materialize_fresh()
            .expect("materialize after rejection");
        assert_eq!(p.pipeline[1].input_source, seaglass_types::pipeline::input_source::InputSource::Original);
    }

    // -----------------------------------------------------------------------
    // Task 2.2: Transformation mutations
    // -----------------------------------------------------------------------

    #[test]
    fn add_transformation() {
        let mut doc = make_populated_doc();
        let t = make_transform("new_col", 2);
        doc.add_transformation("node_1", &t).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline[0].transformations.len(), 3);
        assert_eq!(p.pipeline[0].transformations[2].column, "new_col");
    }

    #[test]
    fn add_transformation_to_empty_node() {
        let mut doc = make_populated_doc();
        // node_2 has no transformations
        let t = make_transform("first", 0);
        doc.add_transformation("node_2", &t).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline[1].transformations.len(), 1);
        assert_eq!(p.pipeline[1].transformations[0].column, "first");
    }

    #[test]
    fn add_transformation_rejects_empty_output_column_without_mutating() {
        let mut doc = make_populated_doc();
        let mut t = make_transform("first", 0);
        t.output_mode = seaglass_types::pipeline::transformation::OutputMode::CustomColumn(String::new());

        let err = doc.add_transformation("node_2", &t).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message)
                if message == "pipeline node 'node_2' transformation output column must not be empty"
        ));

        let p = doc
            .materialize_fresh()
            .expect("materialize after rejection");
        assert!(p.pipeline[1].transformations.is_empty());
    }

    #[test]
    fn add_transformation_rejects_empty_type_before_node_lookup() {
        let mut doc = make_populated_doc();
        let mut t = make_transform("first", 0);
        t.type_name = seaglass_types::parsed::TransformationType::Custom(String::new());

        let err = doc.add_transformation("missing", &t).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message)
                if message == "pipeline node 'missing' transformation type must not be empty"
        ));

        let p = doc
            .materialize_fresh()
            .expect("materialize after rejection");
        assert_eq!(p.pipeline.len(), 2);
        assert!(p.pipeline[1].transformations.is_empty());
    }

    #[test]
    fn add_transformation_not_found_node() {
        let mut doc = make_populated_doc();
        let t = make_transform("x", 0);
        let err = doc.add_transformation("missing", &t).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::NotFound(_)
        ));
    }

    #[test]
    fn remove_transformation_by_index() {
        let mut doc = make_populated_doc();
        // node_1 has transforms at index 0 and 1
        doc.remove_transformation("node_1", 0).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline[0].transformations.len(), 1);
        assert_eq!(p.pipeline[0].transformations[0].column, "col_b");
    }

    #[test]
    fn remove_transformation_out_of_bounds() {
        let mut doc = make_populated_doc();
        let err = doc.remove_transformation("node_1", 99).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::IndexOutOfBounds { .. }
        ));
    }

    #[test]
    fn update_transformation_replaces() {
        let mut doc = make_populated_doc();
        let mut new_t = make_transform("replaced", 0);
        new_t.output_mode = seaglass_types::pipeline::transformation::OutputMode::NewColumn;
        new_t.enabled = false;

        doc.update_transformation("node_1", 0, &new_t).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline[0].transformations[0].column, "replaced");
        assert_eq!(
            p.pipeline[0].transformations[0].output_mode,
            seaglass_types::pipeline::transformation::OutputMode::NewColumn
        );
        assert_eq!(p.pipeline[0].transformations[0].enabled, false);
        // Second transform unchanged
        assert_eq!(p.pipeline[0].transformations[1].column, "col_b");
    }

    #[test]
    fn update_transformation_rejects_empty_param_key_without_mutating() {
        let mut doc = make_populated_doc();
        let mut new_t = make_transform("replaced", 0);
        new_t.params = Some(std::collections::HashMap::from([("".to_string(), "value".to_string())]));

        let err = doc.update_transformation("node_1", 0, &new_t).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message)
                if message == "pipeline node 'node_1' transformation parameter key must not be empty"
        ));

        let p = doc
            .materialize_fresh()
            .expect("materialize after rejection");
        assert_eq!(p.pipeline[0].transformations.len(), 2);
        assert_eq!(p.pipeline[0].transformations[0].column, "col_a");
        assert_eq!(p.pipeline[0].transformations[1].column, "col_b");
    }

    #[test]
    fn update_transformation_rejects_empty_type_without_mutating() {
        let mut doc = make_populated_doc();
        let mut new_t = make_transform("replaced", 0);
        new_t.type_name = seaglass_types::parsed::TransformationType::Custom(String::new());

        let err = doc.update_transformation("node_1", 0, &new_t).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message)
                if message == "pipeline node 'node_1' transformation type must not be empty"
        ));
        assert_node_1_transforms_unchanged(&doc);
    }

    #[test]
    fn update_transformation_out_of_bounds() {
        let mut doc = make_populated_doc();
        let t = make_transform("x", 0);
        let err = doc.update_transformation("node_1", 10, &t).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::IndexOutOfBounds { .. }
        ));
    }

    // -----------------------------------------------------------------------
    // Task 2.3: Config mutations
    // -----------------------------------------------------------------------
