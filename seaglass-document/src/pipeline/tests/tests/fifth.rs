    fn assert_materialize_rejects_missing_transformation_fields(original: &seaglass_types::pipeline::pipeline::Pipeline) {
        for (field, expected) in [
            (
                crate::pipeline::schema::TYPE_NAME,
                "pipeline transformation type must be a string",
            ),
            (crate::pipeline::schema::COLUMN, "pipeline transformation column must be a string"),
            (crate::pipeline::schema::ENABLED, "pipeline transformation enabled must be a bool"),
            (crate::pipeline::schema::INDEX, "pipeline transformation index must be a u64"),
            (
                crate::pipeline::schema::OUTPUT_MODE,
                "pipeline transformation output_mode must be a string",
            ),
        ] {
            let mut doc = crate::pipeline::hydrate::hydrate(original).expect("hydrate failed");
            let first_node = required_list_map(&doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
            let first_transform = required_list_map(&doc, &first_node, crate::pipeline::schema::TRANSFORMATIONS, 0);
            doc.delete(&first_transform, field)
                .expect("delete required transformation field");
            assert_materialize_error_contains(&doc, expected);
        }
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete document fixture result"))]
    fn materialize_rejects_invalid_stored_validation_boundaries() {
        let original = make_full_pipeline();

        assert_materialize_rejects_empty_validation_name(&original);
        for corruption in [
            ValidationFieldCorruption {
                key: crate::pipeline::schema::EXPRESSION,
                expected: "pipeline validation 'check_positive' expression must not be empty",
            },
            ValidationFieldCorruption {
                key: crate::pipeline::schema::COLUMN,
                expected: "pipeline validation 'check_positive' column must not be empty",
            },
            ValidationFieldCorruption {
                key: crate::pipeline::schema::SEVERITY,
                expected: "pipeline validation 'check_positive' severity must not be empty",
            },
            ValidationFieldCorruption {
                key: crate::pipeline::schema::WHERE_CLAUSE,
                expected: "pipeline validation 'check_positive' where clause must not be empty",
            },
            ValidationFieldCorruption {
                key: crate::pipeline::schema::ERROR_MESSAGE,
                expected: "pipeline validation 'check_positive' error message must not be empty",
            },
            ValidationFieldCorruption {
                key: crate::pipeline::schema::COLOR,
                expected: "pipeline validation 'check_positive' color must not be empty",
            },
        ] {
            assert_materialize_rejects_empty_validation_field(&original, corruption);
        }
        assert_materialize_rejects_empty_validation_tag(&original);
        assert_materialize_rejects_invalid_validation_mode(&original);

        assert_materialize_rejects_missing_validation_item_fields(&original);

        let mut invalid_tag_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&invalid_tag_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        let first_validation = required_list_map(&invalid_tag_doc, &first_node, crate::pipeline::schema::VALIDATIONS, 0);
        let tags = crate::common::schema_helpers::get_list(&invalid_tag_doc, &first_validation, crate::pipeline::schema::TAGS)
            .expect("tags list lookup failed")
            .expect("missing tags list");
        invalid_tag_doc
            .put(&tags, 0, 10_u64)
            .expect("write non-string validation tag");
        assert_materialize_any_error_contains(&invalid_tag_doc, "expected string");

        let mut signed_index_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let first_node = required_list_map(&signed_index_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        let first_validation = required_list_map(&signed_index_doc, &first_node, crate::pipeline::schema::VALIDATIONS, 0);
        signed_index_doc
            .put(&first_validation, crate::pipeline::schema::INDEX, 1_i64)
            .expect("write signed validation item index");
        assert_materialize_error_contains(
            &signed_index_doc,
            "pipeline validation item index must be a u64",
        );
    }

    fn assert_materialize_rejects_missing_validation_item_fields(original: &seaglass_types::pipeline::pipeline::Pipeline) {
        for (field, expected) in [
            (crate::pipeline::schema::MODE, "pipeline validation item mode must be a string"),
            (crate::pipeline::schema::NAME, "pipeline validation item name must be a string"),
            (crate::pipeline::schema::ACTIVE, "pipeline validation item active must be a bool"),
            (
                crate::pipeline::schema::ENABLED,
                "pipeline validation item enabled must be a bool",
            ),
            (
                crate::pipeline::schema::ERROR_MESSAGE,
                "pipeline validation item error_message must be a string",
            ),
            (crate::pipeline::schema::INDEX, "pipeline validation item index must be a u64"),
        ] {
            let mut doc = crate::pipeline::hydrate::hydrate(original).expect("hydrate failed");
            let first_node = required_list_map(&doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
            let first_validation = required_list_map(&doc, &first_node, crate::pipeline::schema::VALIDATIONS, 0);
            doc.delete(&first_validation, field)
                .expect("delete required validation item field");
            assert_materialize_error_contains(&doc, expected);
        }
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn materialize_rejects_invalid_stored_pipeline_config() {
        let original = make_full_pipeline();

        let mut invalid_version_doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        invalid_version_doc
            .put(&automerge::ROOT, crate::pipeline::schema::VERSION, "not-a-version")
            .expect("write invalid version");
        assert_materialize_error_contains(
            &invalid_version_doc,
            "pipeline version 'not-a-version' is invalid",
        );

        assert_materialize_rejects_missing_io_fields(&original);
        assert_materialize_rejects_missing_execution_fields(&original);
        assert_materialize_rejects_missing_config_validation_fields(&original);
        assert_materialize_rejects_invalid_io_formats(&original);
    }

    fn assert_materialize_rejects_missing_io_fields(original: &seaglass_types::pipeline::pipeline::Pipeline) {
        for (field, expected) in [
            (crate::pipeline::schema::INPUT_FORMAT, "pipeline io input_format must be a string"),
            (
                crate::pipeline::schema::OUTPUT_FORMAT,
                "pipeline io output_format must be a string",
            ),
            (crate::pipeline::schema::DELIMITER, "pipeline io delimiter must be a string"),
            (crate::pipeline::schema::HAS_HEADER, "pipeline io has_header must be a bool"),
        ] {
            let mut doc = crate::pipeline::hydrate::hydrate(original).expect("hydrate failed");
            let io = required_map(&doc, &automerge::ROOT, crate::pipeline::schema::IO);
            doc.delete(&io, field).expect("delete required io field");
            assert_materialize_error_contains(&doc, expected);
        }
    }

    fn assert_materialize_rejects_missing_execution_fields(original: &seaglass_types::pipeline::pipeline::Pipeline) {
        for (field, expected) in [
            (crate::pipeline::schema::PARALLEL, "pipeline execution parallel must be a bool"),
            (
                crate::pipeline::schema::BATCH_SIZE_ROWS,
                "pipeline execution batch_size_rows must be a u64",
            ),
            (
                crate::pipeline::schema::LOG_LEVEL,
                "pipeline execution log_level must be a string",
            ),
            (
                crate::pipeline::schema::CACHE_ENABLED,
                "pipeline execution cache_enabled must be a bool",
            ),
            (
                crate::pipeline::schema::MEMORY_LIMIT_MB,
                "pipeline execution memory_limit_mb must be a u64",
            ),
            (
                crate::pipeline::schema::TIMEOUT_SECS,
                "pipeline execution timeout_secs must be a u64",
            ),
            (
                crate::pipeline::schema::VALIDATE_INPUT,
                "pipeline execution validate_input must be a bool",
            ),
            (
                crate::pipeline::schema::VALIDATE_OUTPUT,
                "pipeline execution validate_output must be a bool",
            ),
            (
                crate::pipeline::schema::ENABLE_TYPE_INFERENCE,
                "pipeline execution enable_type_inference must be a bool",
            ),
        ] {
            let mut doc = crate::pipeline::hydrate::hydrate(original).expect("hydrate failed");
            let execution = required_map(&doc, &automerge::ROOT, crate::pipeline::schema::EXECUTION);
            doc.delete(&execution, field)
                .expect("delete required execution field");
            assert_materialize_error_contains(&doc, expected);
        }
    }

    fn assert_materialize_rejects_missing_config_validation_fields(original: &seaglass_types::pipeline::pipeline::Pipeline) {
        for (field, expected) in [
            (crate::pipeline::schema::ENABLED, "pipeline validation enabled must be a bool"),
            (
                crate::pipeline::schema::STOP_ON_ERROR,
                "pipeline validation stop_on_error must be a bool",
            ),
            (
                crate::pipeline::schema::MAX_ERRORS_COUNT,
                "pipeline validation max_errors_count must be a u64",
            ),
            (
                crate::pipeline::schema::MAX_WARNINGS_COUNT,
                "pipeline validation max_warnings_count must be a u64",
            ),
            (
                crate::pipeline::schema::VALIDATE_TYPES,
                "pipeline validation validate_types must be a bool",
            ),
            (
                crate::pipeline::schema::VALIDATE_RANGES,
                "pipeline validation validate_ranges must be a bool",
            ),
            (
                crate::pipeline::schema::VALIDATE_FORMATS,
                "pipeline validation validate_formats must be a bool",
            ),
            (
                crate::pipeline::schema::VALIDATE_BUSINESS_RULES,
                "pipeline validation validate_business_rules must be a bool",
            ),
            (
                crate::pipeline::schema::VALIDATE_REFERENCES,
                "pipeline validation validate_references must be a bool",
            ),
        ] {
            let mut doc = crate::pipeline::hydrate::hydrate(original).expect("hydrate failed");
            let validation = required_map(&doc, &automerge::ROOT, crate::pipeline::schema::VALIDATION);
            doc.delete(&validation, field)
                .expect("delete required validation field");
            assert_materialize_error_contains(&doc, expected);
        }
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete document fixture result"))]
    fn assert_materialize_rejects_invalid_io_formats(original: &seaglass_types::pipeline::pipeline::Pipeline) {
        let mut invalid_input_format_doc = crate::pipeline::hydrate::hydrate(original).expect("hydrate failed");
        let io = required_map(&invalid_input_format_doc, &automerge::ROOT, crate::pipeline::schema::IO);
        invalid_input_format_doc
            .put(&io, crate::pipeline::schema::INPUT_FORMAT, "spreadsheet")
            .expect("write invalid input format");
        assert_materialize_error_contains(
            &invalid_input_format_doc,
            "pipeline input_format value 'spreadsheet' is invalid",
        );

        let mut invalid_output_format_doc = crate::pipeline::hydrate::hydrate(original).expect("hydrate failed");
        let io = required_map(&invalid_output_format_doc, &automerge::ROOT, crate::pipeline::schema::IO);
        invalid_output_format_doc
            .put(&io, crate::pipeline::schema::OUTPUT_FORMAT, "dataset")
            .expect("write invalid output format");
        assert_materialize_error_contains(
            &invalid_output_format_doc,
            "pipeline output_format value 'dataset' is invalid",
        );
    }
