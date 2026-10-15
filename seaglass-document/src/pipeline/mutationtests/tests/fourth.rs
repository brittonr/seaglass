    #[test]
    fn update_metadata() {
        let mut doc = make_doc();
        let meta = seaglass_types::pipeline::config::Metadata {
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
            input_files: vec!["a.csv".to_string()],
            output_file: Some("out.parquet".to_string()),
            input_format: seaglass_types::parsed::ParsedFileFormat::Json,
            output_format: seaglass_types::parsed::ParsedFileFormat::Parquet,
            delimiter: "\t".to_string(),
            excel_sheet_name: Some("Data".to_string()),
            has_header: false,
        };
        doc.update_io_config(&io).unwrap();

        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.io.input_files, vec!["a.csv"]);
        assert_eq!(p.io.output_file.as_deref(), Some("out.parquet"));
        assert_eq!(p.io.input_format, seaglass_types::parsed::ParsedFileFormat::Json);
        assert_eq!(p.io.delimiter, "\t");
        assert_eq!(p.io.has_header, false);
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
