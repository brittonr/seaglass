    #[test]
    fn materialize_preserves_all_config_sections() {
        let original = make_full_pipeline();
        let doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");

        assert_eq!(result.metadata.description, "Test pipeline");
        assert_eq!(result.metadata.author, "Test Author");
        assert_eq!(result.metadata.tags, vec!["etl", "test"]);
        assert_eq!(result.io.delimiter, ";");
        assert_eq!(result.io.has_header, false);
        assert_eq!(result.execution.parallel, true);
        assert_eq!(result.execution.batch_size_rows, 500);
        assert_eq!(result.validation.enabled, false);
        assert_eq!(result.validation.stop_on_error, true);
    }

    #[test]
    fn materialize_preserves_transformation_details() {
        let original = make_full_pipeline();
        let doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");

        let t = &result.pipeline[0].transformations[0];
        assert_eq!(t.column, "email");
        assert_eq!(t.enabled, true);
        assert_eq!(t.output_mode, seaglass_types::pipeline::transformation::OutputMode::NewColumn);
        assert_eq!(t.where_clause.as_deref(), Some("age > 18"));
        let params = t.params.as_ref().expect("params missing");
        assert_eq!(params.get("pattern").map(|s| s.as_str()), Some(r"\d+"));
        assert_eq!(params.get("replacement").map(|s| s.as_str()), Some("NUM"));
    }

    #[test]
    fn materialize_preserves_present_empty_transformation_params() {
        let mut original = make_full_pipeline();
        original.pipeline[0].transformations[0].params = Some(std::collections::HashMap::new());
        let doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");

        let params = result.pipeline[0].transformations[0]
            .params
            .as_ref()
            .expect("present empty params must stay present");
        assert!(params.is_empty());
    }

    #[test]
    fn materialize_preserves_validation_items() {
        let original = make_full_pipeline();
        let doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");

        let v = &result.pipeline[0].validations[0];
        assert_eq!(v.name, "check_positive");
        assert_eq!(v.description.as_deref(), Some("Values must be positive"));
        assert_eq!(v.severity.as_deref(), Some("error"));
        assert_eq!(v.mode, seaglass_types::validation::ValidationMode::Strict);
        assert_eq!(v.color.as_deref(), Some("#FF0000"));
        assert_eq!(v.tags, vec!["finance", "required"]);
    }

    #[test]
    fn materialize_preserves_custom_output_mode() {
        let original = make_full_pipeline();
        let doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");

        let t = &result.pipeline[0].transformations[1];
        assert_eq!(
            t.output_mode,
            seaglass_types::pipeline::transformation::OutputMode::CustomColumn("name_upper".to_string())
        );
    }

    #[test]
    fn materialize_preserves_node_input_source() {
        let original = make_full_pipeline();
        let doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");

        assert_eq!(result.pipeline[0].input_source, seaglass_types::pipeline::input_source::InputSource::Original);
        assert_eq!(
            result.pipeline[1].input_source,
            seaglass_types::pipeline::input_source::InputSource::Node(seaglass_types::pipeline::NodeId::try_from("node_1").expect("valid fixture ID"))
        );
    }

    // -----------------------------------------------------------------------
    // Round-trip tests (Task 1.4)
    // -----------------------------------------------------------------------

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn roundtrip_empty_pipeline() {
        let original = make_empty_pipeline();
        let doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert_pipelines_equal(&original, &result);
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn roundtrip_full_pipeline() {
        let original = make_full_pipeline();
        let doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert_pipelines_equal(&original, &result);
    }

    #[test]
    fn roundtrip_single_node_no_transforms() {
        let mut p = make_empty_pipeline();
        p.pipeline = vec![make_node(NodeFixture {
            id: "solo",
            name: "Solo Node",
        })];
        p.force_rebuild_index();

        let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert_pipelines_equal(&p, &result);
    }

    #[test]
    fn roundtrip_all_config_sections() {
        let original = make_full_pipeline();
        let doc = crate::pipeline::hydrate::hydrate(&original).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");

        // Check every config section round-trips
        assert_eq!(original.io.input_format, result.io.input_format);
        assert_eq!(original.io.output_format, result.io.output_format);
        assert_eq!(
            original.execution.memory_limit_mb,
            result.execution.memory_limit_mb
        );
        assert_eq!(
            original.execution.timeout_secs,
            result.execution.timeout_secs
        );
        assert_eq!(
            original.validation.max_errors_count,
            result.validation.max_errors_count
        );
    }

    #[test]
    fn roundtrip_empty_strings() {
        let mut p = make_empty_pipeline();
        p.metadata.description = String::new();
        p.metadata.author = String::new();
        p.metadata.created_at = String::new();

        let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert_eq!(result.metadata.description, "");
        assert_eq!(result.metadata.author, "");
        assert_eq!(result.metadata.created_at, "");
    }

    #[test]
    fn roundtrip_unicode_node_names() {
        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n_日本",
            name: "データ変換",
        });
        node.transformations = vec![{
            let mut t = seaglass_types::pipeline::transformation::Transformation::default();
            t.column = "名前".to_string();
            t.description = "日本語テスト".to_string();
            t.type_name = seaglass_types::parsed::TransformationType::Trim;
            t
        }];
        p.pipeline = vec![node];
        p.force_rebuild_index();

        let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert_eq!(result.pipeline[0].id, "n_日本");
        assert_eq!(result.pipeline[0].name, "データ変換");
        assert_eq!(result.pipeline[0].transformations[0].column, "名前");
    }

    #[test]
    fn roundtrip_large_params_map() {
        const PARAM_COUNT: usize = 50;

        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Params",
        });
        let mut params = std::collections::HashMap::with_capacity(PARAM_COUNT);
        for i in 0..PARAM_COUNT {
            params.insert(format!("key_{i}"), format!("value_{i}"));
        }
        node.transformations = vec![seaglass_types::pipeline::transformation::Transformation {
            type_name: seaglass_types::parsed::TransformationType::Trim,
            column: "col".to_string(),
            description: "many params".to_string(),
            params: Some(params.clone()),
            ..seaglass_types::pipeline::transformation::Transformation::default()
        }];
        p.pipeline = vec![node];
        p.force_rebuild_index();

        let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        let result_params = result.pipeline[0].transformations[0]
            .params
            .as_ref()
            .expect("params missing");
        assert_eq!(result_params.len(), PARAM_COUNT);
        for i in 0..PARAM_COUNT {
            assert_eq!(
                result_params.get(&format!("key_{i}")),
                Some(&format!("value_{i}"))
            );
        }
    }
