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
    fn saved_custom_output_mode_named_like_builtin_preserves_column_name() {
        use seaglass_types::pipeline::transformation::{OutputMode, Transformation};

        for name in ["replace", "newcolumn"] {
            let mut pipeline = make_empty_pipeline();
            let mut node = make_node(NodeFixture {
                id: "n1",
                name: "Transform",
            });
            let mut transform = Transformation::new("Trim", "input", "trim input");
            transform.output_mode = OutputMode::CustomColumn(name.to_string());
            node.transformations.push(transform);
            pipeline.pipeline.push(node);
            pipeline.force_rebuild_index();

            let mut document = crate::pipeline::PipelineDocument::try_from_pipeline(&pipeline)
                .expect("save custom output mode");
            let restored = crate::pipeline::PipelineDocument::from_bytes(&document.save())
                .expect("load saved custom output mode")
                .materialize_fresh()
                .expect("materialize saved custom output mode");
            assert_eq!(
                restored.pipeline[0].transformations[0].output_mode,
                OutputMode::CustomColumn(name.to_string()),
                "custom output column {name} must survive saved document round-trip",
            );
            assert_eq!(
                restored.pipeline[0].transformations[0].get_output_column_name(),
                name,
            );
            assert!(restored.pipeline[0].transformations[0].creates_new_column());
        }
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
            let io = crate::common::schema_helpers::get_map(
                &doc, &automerge::ROOT, crate::pipeline::schema::IO,
            ).unwrap().unwrap();
            assert_eq!(
                crate::common::schema_helpers::get_string(&doc, &io, crate::pipeline::schema::INPUT_FORMAT).unwrap().as_deref(),
                Some(input_fmt.as_str()),
            );
            assert_eq!(
                crate::common::schema_helpers::get_string(&doc, &io, crate::pipeline::schema::OUTPUT_FORMAT).unwrap().as_deref(),
                Some(output_fmt.as_str()),
            );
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

    #[test]
    fn roundtrip_endpoint_mapping_and_declared_roles_through_saved_document() {
        use seaglass_types::pipeline::config::ProviderEndpointSpec;
        use seaglass_types::pipeline::node_role::NodeRoleKind;

        let mut pipeline = make_empty_pipeline();
        pipeline.io.input = seaglass_types::pipeline::config::InputEndpoint::Provider(
            ProviderEndpointSpec::new(seaglass_types::pipeline::ProviderEndpointRequest { provider: "plugin:warehouse".to_string(), endpoint: "incoming".to_string(), params: std::collections::BTreeMap::from([("partition".to_string(), "today".to_string())]) }).unwrap()
        );
        pipeline.io.output = seaglass_types::pipeline::config::OutputEndpoint::Provider(
            ProviderEndpointSpec::new(seaglass_types::pipeline::ProviderEndpointRequest { provider: "file".to_string(), endpoint: "archive".to_string(), params: std::collections::BTreeMap::new() }).unwrap()
        );
        pipeline.io.json_row_pointer = Some("/payload/items".to_string());
        pipeline.io.json_column_paths = Some(std::collections::BTreeMap::from([
            ("customer".to_string(), "/customer/name".to_string()),
            ("total".to_string(), "/price/total".to_string()),
        ]));
        pipeline.io.xml_row_path = Some("/orders/order".to_string());
        pipeline.io.xml_column_paths = Some(std::collections::BTreeMap::new());
        for (index, role) in [
            NodeRoleKind::Source, NodeRoleKind::Transform, NodeRoleKind::Sink,
            NodeRoleKind::Compatibility, NodeRoleKind::Unknown,
        ].into_iter().enumerate() {
            let mut node = make_node(NodeFixture { id: &format!("node_{index}"), name: "Endpoint" });
            node.role = Some(role);
            pipeline.pipeline.push(node);
        }
        pipeline.force_rebuild_index();

        let mut doc = crate::pipeline::PipelineDocument::try_from_pipeline(&pipeline).expect("hydrate endpoint pipeline");
        let loaded = crate::pipeline::PipelineDocument::from_bytes(&doc.save()).expect("load saved document");
        let result = loaded.materialize_fresh().expect("materialize saved document");
        assert_eq!(result.io, pipeline.io);
        assert_eq!(
            result.pipeline.iter().map(|node| node.role).collect::<Vec<_>>(),
            pipeline.pipeline.iter().map(|node| node.role).collect::<Vec<_>>()
        );
    }

    #[test]
    fn saved_endpoint_map_preserves_empty_legacy_file_projection_and_selected_endpoints() {
        use automerge::ReadDoc;
        use seaglass_types::pipeline::config::{InputEndpoint, OutputEndpoint, ProviderEndpointSpec};

        let mut pipeline = make_empty_pipeline();
        pipeline.io.input = InputEndpoint::Provider(ProviderEndpointSpec::new(seaglass_types::pipeline::ProviderEndpointRequest { provider: "plugin:warehouse".to_string(), endpoint: "incoming".to_string(), params: std::collections::BTreeMap::new() }).unwrap());
        pipeline.io.output = OutputEndpoint::Provider(ProviderEndpointSpec::new(seaglass_types::pipeline::ProviderEndpointRequest { provider: "plugin:warehouse".to_string(), endpoint: "outgoing".to_string(), params: std::collections::BTreeMap::new() }).unwrap());
        let raw = crate::pipeline::hydrate::hydrate(&pipeline).unwrap();
        let io = crate::common::schema_helpers::get_map(&raw, &automerge::ROOT, crate::pipeline::schema::IO)
            .unwrap().unwrap();
        let files = crate::common::schema_helpers::get_list(&raw, &io, crate::pipeline::schema::INPUT_FILES)
            .unwrap().unwrap();
        assert_eq!(raw.length(&files), 0);
        assert!(raw.get(&io, crate::pipeline::schema::OUTPUT_FILE).unwrap().is_none());
        assert!(raw.get(&io, crate::pipeline::schema::SOURCE_ENDPOINT).unwrap().is_some());
        assert!(raw.get(&io, crate::pipeline::schema::SINK_ENDPOINT).unwrap().is_some());
    }

    #[test]
    fn saved_document_rejects_conflicting_source_and_sink_fields() {
        let endpoint = seaglass_types::pipeline::config::ProviderEndpointSpec::new(seaglass_types::pipeline::config::ProviderEndpointRequest { provider: "plugin:warehouse".to_string(), endpoint: "incoming".to_string(), params: std::collections::BTreeMap::new() }).unwrap();
        for conflicting_field in [crate::pipeline::schema::INPUT_FILES, crate::pipeline::schema::OUTPUT_FILE] {
            let mut pipeline = make_empty_pipeline();
            if conflicting_field == crate::pipeline::schema::INPUT_FILES {
                pipeline.io.input = seaglass_types::pipeline::config::InputEndpoint::Provider(endpoint.clone());
            } else {
                pipeline.io.output = seaglass_types::pipeline::config::OutputEndpoint::Provider(endpoint.clone());
            }
            let mut raw = crate::pipeline::hydrate::hydrate(&pipeline).unwrap();
            let io = crate::common::schema_helpers::get_map(&raw, &automerge::ROOT, crate::pipeline::schema::IO)
                .unwrap().unwrap();
            if conflicting_field == crate::pipeline::schema::INPUT_FILES {
                let files = raw.put_object(&io, conflicting_field, automerge::ObjType::List).unwrap();
                raw.insert(&files, 0, "input.csv").unwrap();
            } else {
                raw.put(&io, conflicting_field, "out.csv").unwrap();
            }
            let loaded = crate::pipeline::PipelineDocument::from_bytes(&raw.save()).unwrap();
            let error = loaded.materialize_fresh().expect_err("conflicting fields must be rejected");
            assert!(matches!(error, crate::common::error::DocumentError::MaterializeError(_)));
            assert!(error.to_string().contains("conflicts"));
        }
    }

    #[test]
    fn legacy_document_without_endpoint_mapping_or_role_remains_absent() {
        use automerge::ReadDoc;

        let mut pipeline = make_empty_pipeline();
        pipeline.pipeline.push(make_node(NodeFixture { id: "legacy", name: "Legacy" }));
        pipeline.force_rebuild_index();
        let mut doc = crate::pipeline::hydrate::hydrate(&pipeline).expect("hydrate legacy pipeline");
        let io = crate::common::schema_helpers::get_map(&doc, &automerge::ROOT, crate::pipeline::schema::IO)
            .expect("read io").expect("io exists");
        let node = required_list_map(&doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        assert!(doc.get(&io, crate::pipeline::schema::SOURCE_ENDPOINT).unwrap().is_none());
        assert!(doc.get(&io, crate::pipeline::schema::JSON_COLUMN_PATHS).unwrap().is_none());
        assert!(doc.get(&node, crate::pipeline::schema::ROLE).unwrap().is_none());
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize legacy pipeline");
        assert_eq!(result.io.input, seaglass_types::pipeline::config::InputEndpoint::None);
        assert_eq!(result.io.output, seaglass_types::pipeline::config::OutputEndpoint::None);
        assert_eq!(result.io.json_row_pointer, None);
        assert_eq!(result.io.json_column_paths, None);
        assert_eq!(result.io.xml_row_path, None);
        assert_eq!(result.io.xml_column_paths, None);
        assert_eq!(result.pipeline[0].role, None);
        let loaded = crate::pipeline::PipelineDocument::from_bytes(&doc.save()).expect("load legacy bytes");
        assert_eq!(loaded.materialize_fresh().unwrap().pipeline[0].role, None);
    }

    #[test]
    fn reject_malformed_endpoint_and_mapping_documents() {
        let pipeline = make_empty_pipeline();
        let mut missing_provider = crate::pipeline::hydrate::hydrate(&pipeline).unwrap();
        let io = crate::common::schema_helpers::get_map(&missing_provider, &automerge::ROOT, crate::pipeline::schema::IO)
            .unwrap().unwrap();
        missing_provider.delete(&io, crate::pipeline::schema::INPUT_FILES).unwrap();
        let source = missing_provider.put_object(&io, crate::pipeline::schema::SOURCE_ENDPOINT, automerge::ObjType::Map).unwrap();
        missing_provider.put(&source, crate::pipeline::schema::ENDPOINT, "in").unwrap();
        assert!(matches!(
            crate::pipeline::materialize::materialize(&missing_provider),
            Err(crate::common::error::DocumentError::MaterializeError(_))
        ));

        let mut authority = crate::pipeline::hydrate::hydrate(&pipeline).unwrap();
        let io = crate::common::schema_helpers::get_map(&authority, &automerge::ROOT, crate::pipeline::schema::IO)
            .unwrap().unwrap();
        authority.delete(&io, crate::pipeline::schema::INPUT_FILES).unwrap();
        let source = authority.put_object(&io, crate::pipeline::schema::SOURCE_ENDPOINT, automerge::ObjType::Map).unwrap();
        authority.put(&source, crate::pipeline::schema::PROVIDER, "file").unwrap();
        authority.put(&source, crate::pipeline::schema::ENDPOINT, "in").unwrap();
        authority.put(&source, "credentials", "secret").unwrap();
        assert!(matches!(
            crate::pipeline::materialize::materialize(&authority),
            Err(crate::common::error::DocumentError::MaterializeError(_))
        ));

        let mut mapping = crate::pipeline::hydrate::hydrate(&pipeline).unwrap();
        let io = crate::common::schema_helpers::get_map(&mapping, &automerge::ROOT, crate::pipeline::schema::IO)
            .unwrap().unwrap();
        let columns = mapping.put_object(&io, crate::pipeline::schema::JSON_COLUMN_PATHS, automerge::ObjType::Map).unwrap();
        mapping.put(&columns, "column", true).unwrap();
        assert!(matches!(
            crate::pipeline::materialize::materialize(&mapping),
            Err(crate::common::error::DocumentError::TypeMismatch { key, .. }) if key == "column"
        ));
    }

    #[test]
    fn reject_invalid_role() {
        let mut pipeline = make_empty_pipeline();
        pipeline.pipeline.push(make_node(NodeFixture { id: "n1", name: "Node" }));
        pipeline.force_rebuild_index();
        let mut role_doc = crate::pipeline::hydrate::hydrate(&pipeline).unwrap();
        let node = required_list_map(&role_doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        role_doc.put(&node, crate::pipeline::schema::ROLE, "Administrator").unwrap();
        assert!(matches!(
            crate::pipeline::materialize::materialize(&role_doc),
            Err(crate::common::error::DocumentError::MaterializeError(_))
        ));
    }

    #[test]
    fn endpoint_credentials_are_rejected_at_document_deserialization_boundary() {
        let secret = "postgres://user:password@host/db";
        for field in [crate::pipeline::schema::SOURCE_ENDPOINT, crate::pipeline::schema::SINK_ENDPOINT] {
            for key in ["dsn", "DsN", "password", "ToKeN", "AUTHORIZATION", "dsn_ref"] {
                let mut raw = crate::pipeline::hydrate::hydrate(&make_empty_pipeline()).unwrap();
                let io = crate::common::schema_helpers::get_map(&raw, &automerge::ROOT, crate::pipeline::schema::IO)
                    .unwrap().unwrap();
                if field == crate::pipeline::schema::SOURCE_ENDPOINT {
                    raw.delete(&io, crate::pipeline::schema::INPUT_FILES).unwrap();
                }
                let endpoint = raw.put_object(&io, field, automerge::ObjType::Map).unwrap();
                raw.put(&endpoint, crate::pipeline::schema::PROVIDER, "plugin:warehouse").unwrap();
                raw.put(&endpoint, crate::pipeline::schema::ENDPOINT, "database").unwrap();
                let params = raw.put_object(&endpoint, crate::pipeline::schema::ENDPOINT_PARAMS, automerge::ObjType::Map).unwrap();
                raw.put(&params, key, secret).unwrap();
                let loaded = crate::pipeline::PipelineDocument::from_bytes(&raw.save()).unwrap();
                let error = loaded.materialize_fresh().expect_err("credential must not load into a pipeline");
                assert!(matches!(error, crate::common::error::DocumentError::MaterializeError(_)));
                assert!(error.to_string().contains(field));
                assert!(!error.to_string().contains(secret));
            }
        }
    }

    #[test]
    fn endpoint_parameter_key_and_value_are_validated_together_on_import() {
        for field in [crate::pipeline::schema::SOURCE_ENDPOINT, crate::pipeline::schema::SINK_ENDPOINT] {
            for (key, value) in [
                ("credential_ref", "not-a-cred-reference"),
                ("d%73n", "not-secret"),
                ("partition", "password=secret"),
            ] {
                let mut raw = crate::pipeline::hydrate::hydrate(&make_empty_pipeline()).unwrap();
                let io = crate::common::schema_helpers::get_map(&raw, &automerge::ROOT, crate::pipeline::schema::IO)
                    .unwrap().unwrap();
                if field == crate::pipeline::schema::SOURCE_ENDPOINT {
                    raw.delete(&io, crate::pipeline::schema::INPUT_FILES).unwrap();
                }
                let endpoint = raw.put_object(&io, field, automerge::ObjType::Map).unwrap();
                raw.put(&endpoint, crate::pipeline::schema::PROVIDER, "plugin:warehouse").unwrap();
                raw.put(&endpoint, crate::pipeline::schema::ENDPOINT, "database").unwrap();
                let params = raw.put_object(&endpoint, crate::pipeline::schema::ENDPOINT_PARAMS, automerge::ObjType::Map).unwrap();
                raw.put(&params, key, value).unwrap();
                let loaded = crate::pipeline::PipelineDocument::from_bytes(&raw.save()).unwrap();
                let error = loaded.materialize_fresh().expect_err("credential parameter must be rejected");
                assert!(matches!(error, crate::common::error::DocumentError::MaterializeError(_)));
                assert!(error.to_string().contains(field));
                assert!(!error.to_string().contains(value));
            }
        }
    }

    #[test]
    fn endpoint_identity_with_inline_authority_is_rejected_on_load() {
        let secret = "postgres://user:password@host/db";
        for field in [crate::pipeline::schema::SOURCE_ENDPOINT, crate::pipeline::schema::SINK_ENDPOINT] {
            for identity_field in [crate::pipeline::schema::PROVIDER, crate::pipeline::schema::ENDPOINT] {
                let provider = if identity_field == crate::pipeline::schema::PROVIDER { secret } else { "plugin:warehouse" };
                let endpoint_name = if identity_field == crate::pipeline::schema::ENDPOINT { secret } else { "database" };
                let mut raw = crate::pipeline::hydrate::hydrate(&make_empty_pipeline()).unwrap();
                let io = crate::common::schema_helpers::get_map(&raw, &automerge::ROOT, crate::pipeline::schema::IO)
                    .unwrap().unwrap();
                if field == crate::pipeline::schema::SOURCE_ENDPOINT {
                    raw.delete(&io, crate::pipeline::schema::INPUT_FILES).unwrap();
                }
                let endpoint = raw.put_object(&io, field, automerge::ObjType::Map).unwrap();
                raw.put(&endpoint, crate::pipeline::schema::PROVIDER, provider).unwrap();
                raw.put(&endpoint, crate::pipeline::schema::ENDPOINT, endpoint_name).unwrap();
                let loaded = crate::pipeline::PipelineDocument::from_bytes(&raw.save()).unwrap();
                let error = loaded.materialize_fresh().expect_err("inline credentials cannot be imported");
                assert!(error.to_string().contains(field));
                assert!(!error.to_string().contains(secret));
            }
        }
    }

    #[test]
    fn endpoint_secret_references_survive_saved_document_roundtrip() {
        use seaglass_types::pipeline::config::ProviderEndpointSpec;

        let mut pipeline = make_empty_pipeline();
        pipeline.io.input = seaglass_types::pipeline::config::InputEndpoint::Provider(ProviderEndpointSpec::new(seaglass_types::pipeline::ProviderEndpointRequest { provider: "plugin:warehouse".to_string(), endpoint: "incoming".to_string(), params: std::collections::BTreeMap::from([
            ("dsn_ref".to_string(), "cred://postgres/source".to_string()),
            ("partition".to_string(), "today".to_string()),
        ]) }).unwrap());
        pipeline.io.output = seaglass_types::pipeline::config::OutputEndpoint::Provider(ProviderEndpointSpec::new(seaglass_types::pipeline::ProviderEndpointRequest { provider: "plugin:warehouse".to_string(), endpoint: "outgoing".to_string(), params: std::collections::BTreeMap::from([
            ("DsN_ReF".to_string(), "cred://postgres/sink".to_string()),
            ("credential_ref".to_string(), "cred://postgres/sink-user".to_string()),
        ]) }).unwrap());

        let mut doc = crate::pipeline::PipelineDocument::try_from_pipeline(&pipeline).unwrap();
        let loaded = crate::pipeline::PipelineDocument::from_bytes(&doc.save()).unwrap();
        assert_eq!(loaded.materialize_fresh().unwrap().io, pipeline.io);
    }

    #[test]
    fn saved_document_preserves_typed_sources_and_legacy_scalar_sources() {
        use seaglass_types::pipeline::InputSource;
        let mut pipeline = make_empty_pipeline();
        let root = make_node(NodeFixture { id: "original", name: "Root" });
        let mut split = make_node(NodeFixture { id: "file", name: "Split" });
        split.input_source = InputSource::Node(seaglass_types::pipeline::NodeId::try_from("original").expect("valid fixture ID"));
        split.transformations.push(seaglass_types::pipeline::transformation::Transformation {
            type_name: seaglass_types::parsed::TransformationType::ConditionalSplit,
            column: "*".to_string(),
            description: "Route adults".to_string(),
            params: Some(std::collections::HashMap::from([("where_clause".to_string(), "age >= 18".to_string())])),
            ..Default::default()
        });
        let mut joined = make_node(NodeFixture { id: "joined", name: "Joined" });
        joined.input_source = InputSource::NodeUnmatched(seaglass_types::pipeline::NodeId::try_from("file").expect("valid fixture ID"));
        joined.join_source = Some(InputSource::Node(seaglass_types::pipeline::NodeId::try_from("original").expect("valid fixture ID")));
        joined.transformations.push(seaglass_types::pipeline::transformation::Transformation {
            type_name: seaglass_types::parsed::TransformationType::Join,
            column: "*".to_string(),
            description: "Cross join".to_string(),
            params: Some(std::collections::HashMap::from([("join_type".to_string(), "cross".to_string())])),
            ..Default::default()
        });
        pipeline.pipeline = vec![root, split, joined];
        pipeline.force_rebuild_index();

        let mut document = crate::pipeline::PipelineDocument::try_from_pipeline(&pipeline).unwrap();
        let loaded = crate::pipeline::PipelineDocument::from_bytes(&document.save()).unwrap();
        let nodes = &loaded.materialize_fresh().unwrap().pipeline;
        assert_eq!(nodes[1].input_source, InputSource::Node(seaglass_types::pipeline::NodeId::try_from("original").expect("valid fixture ID")));
        assert_eq!(nodes[2].input_source, InputSource::NodeUnmatched(seaglass_types::pipeline::NodeId::try_from("file").expect("valid fixture ID")));
        assert_eq!(nodes[2].join_source, Some(InputSource::Node(seaglass_types::pipeline::NodeId::try_from("original").expect("valid fixture ID"))));

        document.set_input_source("joined", &InputSource::Node(seaglass_types::pipeline::NodeId::try_from("file").expect("valid fixture ID"))).unwrap();
        let updated = crate::pipeline::PipelineDocument::from_bytes(&document.save()).unwrap();
        assert_eq!(updated.materialize_fresh().unwrap().pipeline[2].input_source, InputSource::Node(seaglass_types::pipeline::NodeId::try_from("file").expect("valid fixture ID")));
        document.set_input_source("joined", &InputSource::Original).unwrap();
        let reset = crate::pipeline::PipelineDocument::from_bytes(&document.save()).unwrap();
        assert_eq!(reset.materialize_fresh().unwrap().pipeline[2].input_source, InputSource::Original);
        let mut old = crate::pipeline::hydrate::hydrate(&pipeline).unwrap();
        let split_obj = required_list_map(&old, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 1);
        old.delete(&split_obj, crate::pipeline::schema::INPUT_SOURCE_KIND).unwrap();
        old.put(&split_obj, crate::pipeline::schema::INPUT_SOURCE, "original").unwrap();
        let joined_obj = required_list_map(&old, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 2);
        old.delete(&joined_obj, crate::pipeline::schema::JOIN_SOURCE_KIND).unwrap();
        old.put(&joined_obj, crate::pipeline::schema::JOIN_SOURCE, "file").unwrap();
        let restored = crate::pipeline::PipelineDocument::from_bytes(&old.save()).unwrap();
        let old_nodes = &restored.materialize_fresh().unwrap().pipeline;
        assert_eq!(old_nodes[1].input_source, InputSource::Original);
        assert_eq!(old_nodes[2].join_source, Some(InputSource::File));
    }

    #[test]
    fn materialize_rejects_invalid_explicit_source_kind() {
        let mut pipeline = make_empty_pipeline();
        pipeline.pipeline.push(make_node(NodeFixture { id: "root", name: "Root" }));
        let mut doc = crate::pipeline::hydrate::hydrate(&pipeline).unwrap();
        let node = required_list_map(&doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        doc.put(&node, crate::pipeline::schema::INPUT_SOURCE_KIND, "unknown").unwrap();
        assert!(matches!(
            crate::pipeline::materialize::materialize(&doc),
            Err(crate::common::error::DocumentError::MaterializeError(message))
                if message.contains("invalid source kind")
        ));
    }

    #[test]
    fn materialize_rejects_blank_node_and_source_ids_from_existing_document() {
        use seaglass_types::pipeline::InputSource;
        let mut pipeline = make_empty_pipeline();
        pipeline.pipeline.push(make_node(NodeFixture { id: "valid", name: "Source" }));
        let mut doc = crate::pipeline::hydrate::hydrate(&pipeline).unwrap();
        let node = required_list_map(&doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);

        doc.put(&node, crate::pipeline::schema::ID, " \t").unwrap();
        assert!(matches!(
            crate::pipeline::materialize::materialize(&doc),
            Err(crate::common::error::DocumentError::MaterializeError(message))
                if message.contains("node id is invalid") && !message.contains("\t")
        ));

        doc.put(&node, crate::pipeline::schema::ID, "valid").unwrap();
        doc.put(&node, crate::pipeline::schema::INPUT_SOURCE, "\t  ").unwrap();
        doc.put(&node, crate::pipeline::schema::INPUT_SOURCE_KIND, "node").unwrap();
        assert!(matches!(
            crate::pipeline::materialize::materialize(&doc),
            Err(crate::common::error::DocumentError::MaterializeError(message))
                if message.contains("invalid node id") && !message.contains('\t')
        ));

        doc.delete(&node, crate::pipeline::schema::INPUT_SOURCE_KIND).unwrap();
        doc.put(&node, crate::pipeline::schema::INPUT_SOURCE, ":unmatched").unwrap();
        assert!(matches!(
            crate::pipeline::materialize::materialize(&doc),
            Err(crate::common::error::DocumentError::MaterializeError(message))
                if message.contains("invalid source")
        ));

        doc.put(&node, crate::pipeline::schema::ID, "file").unwrap();
        doc.put(&node, crate::pipeline::schema::INPUT_SOURCE, "original").unwrap();
        let restored = crate::pipeline::materialize::materialize(&doc).unwrap();
        assert_eq!(restored.pipeline[0].id.as_str(), "file");
        assert_eq!(restored.pipeline[0].input_source, InputSource::Original);
    }