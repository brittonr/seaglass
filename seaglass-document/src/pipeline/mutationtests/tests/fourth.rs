    #[test]
    fn update_metadata() {
        let mut doc = make_doc();
        let meta = seaglass_types::pipeline::config::Metadata {
            name: String::new(),
            version: String::new(),
            created_at: "2026-06-01".to_string(),
            description: "Updated".to_string(),
            author: "New Author".to_string(),
            tags: vec!["a".to_string(), "b".to_string()],
        };
        doc.update_metadata(&meta).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.metadata.description, "Updated");
        assert_eq!(p.metadata.author, "New Author");
        assert_eq!(p.metadata.tags, vec!["a", "b"]);
    }

    #[test]
    fn update_io_config() {
        let mut doc = make_doc();
        let io = seaglass_types::pipeline::config::IoConfig {
            input: seaglass_types::pipeline::config::InputEndpoint::Files(vec!["a.csv".to_string()]),
            output: seaglass_types::pipeline::config::OutputEndpoint::File("out.parquet".to_string()),
            source_endpoints: std::collections::BTreeMap::new(),
            sink_endpoints: std::collections::BTreeMap::new(),
            input_format: seaglass_types::parsed::ParsedFileFormat::Json,
            output_format: seaglass_types::parsed::ParsedFileFormat::Parquet,
            delimiter: "\t".to_string(),
            excel_sheet_name: Some("Data".to_string()),
            has_header: false,
            parquet_options: Some(seaglass_types::pipeline::config::ParquetOptions {
                compression: seaglass_types::pipeline::config::ParquetCompression::Uncompressed,
            }),
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        };
        doc.update_io_config(&io).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.io.input, seaglass_types::pipeline::config::InputEndpoint::Files(vec!["a.csv".to_string()]));
        assert_eq!(p.io.output, seaglass_types::pipeline::config::OutputEndpoint::File("out.parquet".to_string()));
        assert_eq!(p.io.input_format, seaglass_types::parsed::ParsedFileFormat::Json);
        assert_eq!(p.io.delimiter, "\t");
        assert_eq!(p.io.has_header, false);
        assert_eq!(
            p.io.parquet_options.unwrap().compression,
            seaglass_types::pipeline::config::ParquetCompression::Uncompressed
        );
        let loaded = crate::pipeline::PipelineDocument::from_bytes(&doc.save()).unwrap();
        assert_eq!(
            loaded.materialize_fresh().unwrap().io.parquet_options,
            io.parquet_options
        );
    }

    #[test]
    fn io_update_replaces_existing_source_and_sink_choices_in_place() {
        use automerge::ReadDoc;
        use seaglass_types::pipeline::config::{InputEndpoint, OutputEndpoint, ProviderEndpointSpec};

        let mut doc = make_doc();
        let mut io = doc.materialize_fresh().unwrap().io;
        doc.update_io_config(&io).unwrap();
        let source = ProviderEndpointSpec::new(seaglass_types::pipeline::ProviderEndpointRequest { provider: "plugin:warehouse".to_string(), endpoint: "incoming".to_string(), params: std::collections::BTreeMap::from([("dsn_ref".to_string(), "cred://postgres/source".to_string())]) }).unwrap();
        let sink = ProviderEndpointSpec::new(seaglass_types::pipeline::ProviderEndpointRequest { provider: "plugin:warehouse".to_string(), endpoint: "outgoing".to_string(), params: std::collections::BTreeMap::new() }).unwrap();
        for (input, output) in [
            (InputEndpoint::Provider(source.clone()), OutputEndpoint::Provider(sink.clone())),
            (InputEndpoint::Files(vec!["first.csv".to_string()]), OutputEndpoint::File("first.csv".to_string())),
            (InputEndpoint::Provider(source.clone()), OutputEndpoint::Provider(sink.clone())),
            (InputEndpoint::None, OutputEndpoint::None),
            (InputEndpoint::Files(vec!["second.csv".to_string()]), OutputEndpoint::File("second.csv".to_string())),
            (InputEndpoint::None, OutputEndpoint::None),
            (InputEndpoint::Provider(source), OutputEndpoint::Provider(sink)),
        ] {
            io.input = input;
            io.output = output;
            doc.mutate_raw_for_storage(|raw| {
                let io_obj = crate::common::schema_helpers::get_map(raw, &automerge::ROOT, crate::pipeline::schema::IO)?
                    .expect("existing IO map");
                crate::pipeline::hydrate::hydrate_io_config_into(raw, &io_obj, &io)
            }).unwrap();

            let loaded = crate::pipeline::PipelineDocument::from_bytes(&doc.save()).unwrap();
            let materialized = loaded.materialize_fresh().unwrap();
            assert_eq!(materialized.io.input, io.input);
            assert_eq!(materialized.io.output, io.output);

            let raw = doc.doc();
            let io_obj = crate::common::schema_helpers::get_map(raw, &automerge::ROOT, crate::pipeline::schema::IO)
                .unwrap().unwrap();
            let files = crate::common::schema_helpers::get_list(raw, &io_obj, crate::pipeline::schema::INPUT_FILES)
                .unwrap().unwrap();
            assert_eq!(raw.length(&files), io.input_files().len());
            assert_eq!(raw.get(&io_obj, crate::pipeline::schema::SOURCE_ENDPOINT).unwrap().is_some(),
                matches!(io.input, InputEndpoint::Provider(_)));
            assert_eq!(raw.get(&io_obj, crate::pipeline::schema::SINK_ENDPOINT).unwrap().is_some(),
                matches!(io.output, OutputEndpoint::Provider(_)));
            assert_eq!(raw.get(&io_obj, crate::pipeline::schema::OUTPUT_FILE).unwrap().is_some(),
                matches!(io.output, OutputEndpoint::File(_)));
        }
    }

    #[test]
    fn update_execution_config() {
        let mut doc = make_doc();
        let exec = seaglass_types::pipeline::config::ExecutionConfig {
            parallel: true,
            batch_size_rows: 2000,
            log_level: "trace".to_string(),
            cache_enabled: true,
            memory_limit_mb: 4096,
            timeout_secs: 120,
            validate_input: false,
            validate_output: false,
            enable_type_inference: true,
        };
        doc.update_execution_config(&exec).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.execution.parallel, true);
        assert_eq!(p.execution.batch_size_rows, 2000);
        assert_eq!(p.execution.log_level, "trace");
        assert_eq!(p.execution.memory_limit_mb, 4096);
        assert_eq!(p.execution.enable_type_inference, true);
    }

    #[test]
    fn update_validation_config() {
        let mut doc = make_doc();
        let val = seaglass_types::pipeline::config::ValidationConfig {
            enabled: false,
            stop_on_error: true,
            max_errors_count: 10,
            max_warnings_count: 20,
            validate_types: false,
            validate_ranges: false,
            validate_formats: false,
            validate_business_rules: false,
            validate_references: false,
            rejected_output: None,
            on_failure: seaglass_types::pipeline::config::ValidationFailureMode::Keep,
        };
        doc.update_validation_config(&val).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.validation.enabled, false);
        assert_eq!(p.validation.stop_on_error, true);
        assert_eq!(p.validation.max_errors_count, 10);
        assert_eq!(p.validation.validate_types, false);
    }

    #[test]
    fn config_update_preserves_nodes() {
        let mut doc = make_populated_doc();
        let meta = seaglass_types::pipeline::config::Metadata {
            description: "Changed".to_string(),
            ..seaglass_types::pipeline::config::Metadata::default()
        };
        doc.update_metadata(&meta).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.metadata.description, "Changed");
        // Nodes still intact
        assert_eq!(p.pipeline.len(), 2);
        assert_eq!(p.pipeline[0].id, "node_1");
    }

    #[test]
    fn update_metadata_rejects_corrupt_existing_node_without_mutating() {
        let mut doc = make_populated_doc();
        let before = raw_metadata_description(&doc);
        delete_first_pipeline_node_id(&mut doc);
        let meta = seaglass_types::pipeline::config::Metadata {
            description: "Changed".to_string(),
            ..seaglass_types::pipeline::config::Metadata::default()
        };

        let err = doc.update_metadata(&meta).unwrap_err();
        assert!(matches!(
            err,
            crate::common::error::DocumentError::MaterializeError(message)
                if message == "pipeline node id must be a string"
        ));
        assert_eq!(raw_metadata_description(&doc), before);
    }

    // -----------------------------------------------------------------------
    // Combined mutation sequences
    // -----------------------------------------------------------------------

    #[test]
    fn add_node_then_add_transform_then_rename() {
        let mut doc = make_doc();
        doc.add_node(&make_node(NodeFixture {
            id: "n1",
            name: "Original",
        }))
        .unwrap();
        doc.add_transformation("n1", &make_transform("col", 0))
            .unwrap();
        doc.update_node_name("n1", "Final").unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline.len(), 1);
        assert_eq!(p.pipeline[0].name, "Final");
        assert_eq!(p.pipeline[0].transformations.len(), 1);
    }

    #[test]
    fn add_remove_add_node() {
        let mut doc = make_doc();
        doc.add_node(&make_node(NodeFixture { id: "a", name: "A" }))
            .unwrap();
        doc.add_node(&make_node(NodeFixture { id: "b", name: "B" }))
            .unwrap();
        doc.remove_node("a").unwrap();
        doc.add_node(&make_node(NodeFixture { id: "c", name: "C" }))
            .unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline.len(), 2);
        assert_eq!(p.pipeline[0].id, "b");
        assert_eq!(p.pipeline[1].id, "c");
    }

    #[test]
    fn mutations_survive_binary_roundtrip() {
        let mut doc = make_doc();
        doc.add_node(&make_node(NodeFixture {
            id: "n1",
            name: "Saved",
        }))
        .unwrap();
        doc.add_transformation("n1", &make_transform("col", 0))
            .unwrap();
        doc.update_node_position("n1", 42.0, 84.0).unwrap();

        let bytes = doc.save();
        let loaded = crate::pipeline::PipelineDocument::from_bytes(&bytes).unwrap();
        let p = loaded.materialize_fresh().unwrap();

        assert_eq!(p.pipeline.len(), 1);
        assert_eq!(p.pipeline[0].name, "Saved");
        assert_eq!(p.pipeline[0].transformations.len(), 1);
        assert_eq!(p.pipeline[0].position, Some(seaglass_types::pipeline::position::Position::new(42.0, 84.0)));
    }
