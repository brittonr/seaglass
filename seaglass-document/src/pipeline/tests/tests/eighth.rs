    #[test]
    fn roundtrip_none_optional_fields() {
        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Bare",
        });
        node.position = None;
        node.transformations = vec![seaglass_types::pipeline::transformation::Transformation {
            type_name: seaglass_types::parsed::TransformationType::Trim,
            column: "c".to_string(),
            description: "d".to_string(),
            params: None,
            where_clause: None,
            validate: None,
            output_mode: seaglass_types::pipeline::transformation::OutputMode::Replace,
            ..seaglass_types::pipeline::transformation::Transformation::default()
        }];
        node.validations = vec![seaglass_types::pipeline::validation_item::Validation {
            name: "v".to_string(),
            description: None,
            expression: None,
            column: None,
            severity: None,
            where_clause: None,
            color: None,
            error_message: "validation failed".to_string(),
            ..seaglass_types::pipeline::validation_item::Validation::default()
        }];
        p.pipeline = vec![node];
        p.force_rebuild_index();

        let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert_eq!(result.pipeline[0].position, None);
        assert_eq!(result.pipeline[0].transformations[0].params, None);
        assert_eq!(result.pipeline[0].transformations[0].where_clause, None);
        assert_eq!(result.pipeline[0].transformations[0].validate, None);
        assert_eq!(result.pipeline[0].validations[0].description, None);
        assert_eq!(result.pipeline[0].validations[0].expression, None);
    }

    #[test]
    fn roundtrip_output_mode_replace() {
        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Replace",
        });
        node.transformations = vec![seaglass_types::pipeline::transformation::Transformation {
            output_mode: seaglass_types::pipeline::transformation::OutputMode::Replace,
            type_name: seaglass_types::parsed::TransformationType::Trim,
            column: "x".to_string(),
            description: "x".to_string(),
            ..seaglass_types::pipeline::transformation::Transformation::default()
        }];
        p.pipeline = vec![node];
        p.force_rebuild_index();

        let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert_eq!(result.pipeline.len(), 1);
        assert_eq!(
            result.pipeline[0].transformations[0].output_mode,
            seaglass_types::pipeline::transformation::OutputMode::Replace
        );
    }

    #[test]
    fn roundtrip_skipped_fields_get_defaults() {
        // #[serde(skip)] fields should not survive round-trip — they should be defaults
        let mut original = make_full_pipeline();
        original.file_loaded = true;
        original.selected_node_id = Some("node_1".to_string());

        let doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        // Skipped fields revert to defaults
        assert_eq!(result.file_loaded, false);
        assert_eq!(result.selected_node_id, None);
        assert_eq!(result.selected_row, None);
        assert_eq!(result.highlighted_rows.len(), 0);
    }

    #[test]
    fn roundtrip_file_formats() {
        let formats = [
            (seaglass_types::parsed::ParsedFileFormat::Csv, seaglass_types::parsed::ParsedFileFormat::Csv),
            (seaglass_types::parsed::ParsedFileFormat::Excel, seaglass_types::parsed::ParsedFileFormat::Json),
            (seaglass_types::parsed::ParsedFileFormat::Parquet, seaglass_types::parsed::ParsedFileFormat::Excel),
            (seaglass_types::parsed::ParsedFileFormat::Json, seaglass_types::parsed::ParsedFileFormat::Parquet),
        ];

        for (input_fmt, output_fmt) in &formats {
            let mut p = make_empty_pipeline();
            p.io.input_format = input_fmt.clone();
            p.io.output_format = output_fmt.clone();

            let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
            let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
            assert_eq!(
                &result.io.input_format, input_fmt,
                "input format round-trip failed for {input_fmt:?}"
            );
            assert_eq!(
                &result.io.output_format, output_fmt,
                "output format round-trip failed for {output_fmt:?}"
            );
        }
    }

    #[test]
    fn roundtrip_version() {
        let mut p = make_empty_pipeline();
        p.version = seaglass_types::parsed::SemVer::with_patch(2, 5, 0);

        let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert_eq!(result.version, seaglass_types::parsed::SemVer::with_patch(2, 5, 0));
    }
