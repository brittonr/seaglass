    #[test]
    fn materialize_empty_doc() {
        let doc = automerge::AutoCommit::new();
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert!(result.pipeline.is_empty());
        assert_eq!(result.metadata, seaglass_types::pipeline::config::Metadata::default());
        assert_eq!(
            result.io,
            seaglass_types::pipeline::config::IoConfig {
                input_files: Vec::new(),
                output_file: None,
                input_format: seaglass_types::parsed::ParsedFileFormat::Csv,
                output_format: seaglass_types::parsed::ParsedFileFormat::Csv,
                delimiter: ",".to_string(),
                excel_sheet_name: None,
                has_header: true,
            }
        );
        assert_eq!(
            result.execution,
            seaglass_types::pipeline::config::ExecutionConfig {
                parallel: false,
                batch_size_rows: 1000,
                log_level: "info".to_string(),
                cache_enabled: false,
                memory_limit_mb: 512,
                timeout_secs: 300,
                validate_input: true,
                validate_output: true,
                enable_type_inference: false,
            }
        );
        assert_eq!(
            result.validation,
            seaglass_types::pipeline::config::ValidationConfig {
                enabled: true,
                stop_on_error: false,
                max_errors_count: 100,
                max_warnings_count: 1000,
                validate_types: true,
                validate_ranges: true,
                validate_formats: true,
                validate_business_rules: true,
                validate_references: true,
            }
        );
    }

    #[test]
    fn materialize_rejects_overflowing_top_level_u32_fields() {
        let overflow = u64::from(u32::MAX).saturating_add(1);
        let fields = [
            (crate::pipeline::schema::EXECUTION, crate::pipeline::schema::BATCH_SIZE_ROWS),
            (crate::pipeline::schema::EXECUTION, crate::pipeline::schema::MEMORY_LIMIT_MB),
            (crate::pipeline::schema::EXECUTION, crate::pipeline::schema::TIMEOUT_SECS),
            (crate::pipeline::schema::VALIDATION, crate::pipeline::schema::MAX_ERRORS_COUNT),
            (crate::pipeline::schema::VALIDATION, crate::pipeline::schema::MAX_WARNINGS_COUNT),
        ];

        for (section_key, field_key) in fields {
            let original = make_full_pipeline();
            let mut doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
            let section = required_map(&doc, &automerge::ROOT, section_key);
            doc.put(&section, field_key, overflow)
                .expect("overflow field write failed");
            assert_materialize_overflow(&doc, field_key);
        }
    }

    #[test]
    fn materialize_rejects_overflowing_item_indices() {
        let overflow = u64::from(u32::MAX).saturating_add(1);

        let original = make_full_pipeline();
        let mut transform_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&transform_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        let first_transform = required_list_map(&transform_doc, &first_node, crate::pipeline::schema::TRANSFORMATIONS, 0);
        transform_doc
            .put(&first_transform, crate::pipeline::schema::INDEX, overflow)
            .expect("overflow transform index write failed");
        assert_materialize_overflow(&transform_doc, "transformation.index");

        let mut validation_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&validation_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        let first_validation = required_list_map(&validation_doc, &first_node, crate::pipeline::schema::VALIDATIONS, 0);
        validation_doc
            .put(&first_validation, crate::pipeline::schema::INDEX, overflow)
            .expect("overflow validation index write failed");
        assert_materialize_overflow(&validation_doc, "validation.index");
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete document fixture result"))]
    fn materialize_rejects_invalid_stored_node_boundaries() {
        let original = make_full_pipeline();

        let mut empty_id_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&empty_id_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        empty_id_doc
            .put(&first_node, crate::pipeline::schema::ID, "")
            .expect("write empty node id");
        assert_materialize_error_contains(&empty_id_doc, "pipeline node id must not be empty");

        let mut empty_name_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&empty_name_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        empty_name_doc
            .put(&first_node, crate::pipeline::schema::NAME, "")
            .expect("write empty node name");
        assert_materialize_error_contains(
            &empty_name_doc,
            "pipeline node 'node_1' name must not be empty",
        );

        let mut empty_input_source_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&empty_input_source_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        empty_input_source_doc
            .put(&first_node, crate::pipeline::schema::INPUT_SOURCE, "")
            .expect("write empty input source");
        assert_materialize_error_contains(
            &empty_input_source_doc,
            "pipeline node 'node_1' input source node id must not be empty",
        );

        let mut non_finite_position_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&non_finite_position_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        let position = required_map(&non_finite_position_doc, &first_node, crate::pipeline::schema::POSITION);
        non_finite_position_doc
            .put(&position, crate::pipeline::schema::X, f64::INFINITY)
            .expect("write non-finite position");
        assert_materialize_error_contains(
            &non_finite_position_doc,
            "pipeline node 'node_1' position must be finite",
        );

        let mut missing_position_x_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&missing_position_x_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        let position = required_map(&missing_position_x_doc, &first_node, crate::pipeline::schema::POSITION);
        missing_position_x_doc
            .delete(&position, crate::pipeline::schema::X)
            .expect("delete position x");
        assert_materialize_error_contains(
            &missing_position_x_doc,
            "pipeline node 'node_1' position x coordinate is required",
        );

        let mut missing_position_y_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&missing_position_y_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        let position = required_map(&missing_position_y_doc, &first_node, crate::pipeline::schema::POSITION);
        missing_position_y_doc
            .delete(&position, crate::pipeline::schema::Y)
            .expect("delete position y");
        assert_materialize_error_contains(
            &missing_position_y_doc,
            "pipeline node 'node_1' position y coordinate is required",
        );

        let mut duplicate_id_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let second_node = required_list_map(&duplicate_id_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 1);
        duplicate_id_doc
            .put(&second_node, crate::pipeline::schema::ID, "node_1")
            .expect("write duplicate node id");
        assert_materialize_error_contains(
            &duplicate_id_doc,
            "pipeline node 'node_1' already exists",
        );
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete document fixture result"))]
    fn materialize_rejects_invalid_stored_transformation_boundaries() {
        let original = make_full_pipeline();

        let mut empty_type_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&empty_type_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        let first_transform =
            required_list_map(&empty_type_doc, &first_node, crate::pipeline::schema::TRANSFORMATIONS, 0);
        empty_type_doc
            .put(&first_transform, crate::pipeline::schema::TYPE_NAME, "")
            .expect("write empty transformation type");
        assert_materialize_error_contains(
            &empty_type_doc,
            "pipeline transformation type must not be empty",
        );

        let mut empty_output_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&empty_output_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        let first_transform =
            required_list_map(&empty_output_doc, &first_node, crate::pipeline::schema::TRANSFORMATIONS, 0);
        empty_output_doc
            .put(&first_transform, crate::pipeline::schema::OUTPUT_MODE, "")
            .expect("write empty output mode");
        assert_materialize_error_contains(
            &empty_output_doc,
            "pipeline transformation output column must not be empty",
        );

        assert_materialize_rejects_missing_transformation_fields(&original);

        let mut invalid_param_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&invalid_param_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        let first_transform =
            required_list_map(&invalid_param_doc, &first_node, crate::pipeline::schema::TRANSFORMATIONS, 0);
        let params = required_map(&invalid_param_doc, &first_transform, crate::pipeline::schema::PARAMS);
        invalid_param_doc
            .put(&params, "pattern", 10_u64)
            .expect("write non-string transformation param");
        assert_materialize_any_error_contains(&invalid_param_doc, "expected string");

        let mut signed_index_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&signed_index_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        let first_transform =
            required_list_map(&signed_index_doc, &first_node, crate::pipeline::schema::TRANSFORMATIONS, 0);
        signed_index_doc
            .put(&first_transform, crate::pipeline::schema::INDEX, 1_i64)
            .expect("write signed transformation index");
        assert_materialize_error_contains(
            &signed_index_doc,
            "pipeline transformation index must be a u64",
        );
    }
