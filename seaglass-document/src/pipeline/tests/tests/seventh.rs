    #[test]
    fn roundtrip_many_nodes() {
        let mut p = make_empty_pipeline();
        for i in 0..100 {
            let node_id = format!("node_{i}");
            let node_name = format!("Node {i}");
            let mut node = make_node(NodeFixture {
                id: &node_id,
                name: &node_name,
            });
            node.position = Some(seaglass_types::pipeline::position::Position::new(i as f32 * 10.0, i as f32 * 5.0));
            if i > 0 {
                node.input_source = seaglass_types::pipeline::input_source::InputSource::Node(seaglass_types::pipeline::NodeId::try_from(format!("node_{}", i - 1)).expect("valid fixture ID"));
            }
            p.pipeline.push(node);
        }
        p.force_rebuild_index();

        let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert_eq!(result.pipeline.len(), 100);
        assert_eq!(result.pipeline[99].id, "node_99");
        assert_eq!(
            result.pipeline[50].input_source,
            seaglass_types::pipeline::input_source::InputSource::Node(seaglass_types::pipeline::NodeId::try_from("node_49").expect("valid fixture ID"))
        );
    }

    #[test]
    fn roundtrip_all_validation_modes() {
        let mut p = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Validations",
        });
        let modes = [
            seaglass_types::validation::ValidationMode::Strict,
            seaglass_types::validation::ValidationMode::Warn,
            seaglass_types::validation::ValidationMode::Collect,
            seaglass_types::validation::ValidationMode::Skip,
            seaglass_types::validation::ValidationMode::Fail,
        ];
        for (i, mode) in modes.iter().enumerate() {
            node.validations.push(seaglass_types::pipeline::validation_item::Validation {
                name: format!("val_{i}"),
                error_message: format!("validation {i} failed"),
                mode: mode.clone(),
                index: i as u32,
                ..seaglass_types::pipeline::validation_item::Validation::default()
            });
        }
        p.pipeline = vec![node];
        p.force_rebuild_index();

        let doc = crate::pipeline::hydrate::hydrate(&p).expect("hydrate failed");
        let result = crate::pipeline::materialize::materialize(&doc).expect("materialize failed");
        assert_eq!(result.pipeline.len(), 1);
        assert_eq!(result.pipeline[0].validations.len(), modes.len());
        for (i, mode) in modes.iter().enumerate() {
            assert_eq!(&result.pipeline[0].validations[i].mode, mode);
        }
    }

    // -----------------------------------------------------------------------
    // Binary round-trip tests
    // -----------------------------------------------------------------------

    #[test]
    fn binary_roundtrip_save_load() {
        let original = make_full_pipeline();
        let mut doc_wrapper = crate::pipeline::PipelineDocument::from_pipeline(&original);
        let bytes = doc_wrapper.save();

        let loaded = crate::pipeline::PipelineDocument::from_bytes(&bytes).expect("load failed");
        let result = loaded.materialize_fresh().expect("materialize failed");
        assert_pipelines_equal(&original, &result);
    }

    #[test]
    fn binary_roundtrip_empty() {
        let mut doc = crate::pipeline::PipelineDocument::new();
        let bytes = doc.save();
        assert!(!bytes.is_empty());

        let loaded = crate::pipeline::PipelineDocument::from_bytes(&bytes).expect("load failed");
        let result = loaded.materialize_fresh().expect("materialize failed");
        assert!(result.pipeline.is_empty());
    }

    // -----------------------------------------------------------------------
    // PipelineDocument tests (Task 1.5)
    // -----------------------------------------------------------------------

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn document_new_creates_empty_pipeline() {
        let mut doc = crate::pipeline::PipelineDocument::new();
        let p = doc.materialize().expect("materialize failed");
        assert!(p.pipeline.is_empty());
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn document_from_pipeline_roundtrips() {
        let original = make_full_pipeline();
        let mut doc = crate::pipeline::PipelineDocument::from_pipeline(&original);
        let result = doc.materialize().expect("materialize failed");
        assert_pipelines_equal(&original, result);
    }

    #[test]
    fn document_materialize_caches() {
        let mut doc = crate::pipeline::PipelineDocument::from_pipeline(&make_full_pipeline());
        // First call populates cache
        let first_ptr = {
            let first = doc.materialize().expect("materialize failed");
            assert_eq!(first.pipeline.len(), 2);
            first as *const _
        };
        // Second call should return the same cached reference
        let second = doc.materialize().expect("materialize failed");
        assert_eq!(second.pipeline.len(), 2);
        assert_eq!(first_ptr, second as *const _);
    }

    #[test]
    fn document_invalidate_cache_forces_rematerialize() {
        let original = make_full_pipeline();
        let mut doc = crate::pipeline::PipelineDocument::from_pipeline(&original);
        let cached = doc.materialize().expect("materialize failed");
        assert_pipelines_equal(&original, cached);
        doc.invalidate_cache();
        let result = doc.materialize().expect("materialize failed");
        assert_pipelines_equal(&original, result);
    }

    #[test]
    fn document_corruption_fixture_raw_access_invalidates_cache() {
        let mut doc = crate::pipeline::PipelineDocument::from_pipeline(&make_full_pipeline());
        let cached = doc.materialize().expect("materialize failed");
        assert_eq!(cached.pipeline.len(), 2);
        // Explicit fixture raw access should auto-invalidate.
        let raw_doc = doc.raw_doc_for_corruption_fixture();
        assert!(!raw_doc.get_heads().is_empty());
        // After doc_mut, next materialize re-reads from automerge
        let p = doc.materialize().expect("materialize failed");
        assert_eq!(p.pipeline.len(), 2);
    }

    #[test]
    fn document_materialize_returns_error_for_corrupt_state() {
        let overflow = u64::from(u32::MAX).saturating_add(1);
        let mut doc = crate::pipeline::PipelineDocument::from_pipeline(&make_full_pipeline());
        let cached = doc.materialize().expect("materialize failed");
        assert_eq!(cached.pipeline.len(), 2);

        let validation = required_map(doc.doc(), &automerge::ROOT, crate::pipeline::schema::VALIDATION);
        doc.raw_doc_for_corruption_fixture()
            .put(&validation, crate::pipeline::schema::MAX_ERRORS_COUNT, overflow)
            .expect("overflow field write failed");

        match doc.materialize() {
            Err(crate::common::error::DocumentError::MaterializeError(message)) => {
                assert!(
                    message.contains(crate::pipeline::schema::MAX_ERRORS_COUNT),
                    "expected message to mention {}, got {message}",
                    crate::pipeline::schema::MAX_ERRORS_COUNT
                );
                assert!(
                    message.contains("u32::MAX"),
                    "expected message to mention u32::MAX, got {message}"
                );
            }
            Ok(pipeline) => panic!(
                "expected corrupt document to fail, materialized pipeline with {} nodes",
                pipeline.pipeline.len()
            ),
            Err(other) => panic!("expected materialize error for corrupt document, got {other}"),
        }
    }

    #[test]
    fn document_get_heads() {
        let mut doc = crate::pipeline::PipelineDocument::from_pipeline(&make_full_pipeline());
        let heads = doc.get_heads();
        assert!(!heads.is_empty(), "new doc should have at least one head");
    }

    #[test]
    fn document_fork_at_heads() {
        let original = make_full_pipeline();
        let mut doc = crate::pipeline::PipelineDocument::from_pipeline(&original);
        let heads = doc.get_heads();

        let forked = doc.fork_at(&heads).expect("fork_at failed");
        let result = forked.materialize_fresh().expect("materialize failed");
        assert_pipelines_equal(&original, &result);
    }

    #[test]
    fn document_save_incremental() {
        let mut doc = crate::pipeline::PipelineDocument::from_pipeline(&make_full_pipeline());
        let full = doc.save();
        assert!(!full.is_empty());
        // Incremental after full save should be small (no changes)
        let incr = doc.save_incremental();
        assert!(incr.len() <= full.len());
    }

    // -----------------------------------------------------------------------
    // Edge cases
    // -----------------------------------------------------------------------
