    fn required_map(doc: &automerge::AutoCommit, parent: &automerge::ObjId, key: &str) -> automerge::ObjId {
        crate::common::schema_helpers::get_map(doc, parent, key)
            .expect("map lookup failed")
            .unwrap_or_else(|| panic!("missing map '{key}'"))
    }

    fn required_list_map(doc: &automerge::AutoCommit, parent: &automerge::ObjId, key: &str, index: usize) -> automerge::ObjId {
        let list = crate::common::schema_helpers::get_list(doc, parent, key)
            .expect("list lookup failed")
            .unwrap_or_else(|| panic!("missing list '{key}'"));
        crate::common::schema_helpers::get_list_map(doc, &list, index)
            .expect("list map lookup failed")
            .unwrap_or_else(|| panic!("missing list map '{key}[{index}]'"))
    }

    fn assert_materialize_overflow(doc: &automerge::AutoCommit, field: &str) {
        match crate::pipeline::materialize::materialize(doc) {
            Err(crate::common::error::DocumentError::MaterializeError(message)) => {
                assert!(
                    message.contains(field),
                    "expected overflow message to mention {field}, got {message}"
                );
                assert!(
                    message.contains("u32::MAX"),
                    "expected overflow message to mention u32::MAX, got {message}"
                );
            }
            Ok(pipeline) => panic!(
                "expected overflow error for {field}, materialized pipeline with {} nodes",
                pipeline.pipeline.len()
            ),
            Err(other) => panic!("expected overflow materialize error for {field}, got {other}"),
        }
    }

    fn assert_materialize_error_contains(doc: &automerge::AutoCommit, expected: &str) {
        match crate::pipeline::materialize::materialize(doc) {
            Err(crate::common::error::DocumentError::MaterializeError(message)) => assert!(
                message.contains(expected),
                "expected materialize error to contain {expected:?}, got {message:?}"
            ),
            Ok(pipeline) => panic!(
                "expected materialize error containing {expected:?}, materialized pipeline with {} nodes",
                pipeline.pipeline.len()
            ),
            Err(other) => panic!(
                "expected materialize error containing {expected:?}, got different error {other}"
            ),
        }
    }

    fn assert_materialize_any_error_contains(doc: &automerge::AutoCommit, expected: &str) {
        match crate::pipeline::materialize::materialize(doc) {
            Err(error) => {
                let message = error.to_string();
                assert!(
                    message.contains(expected),
                    "expected error to contain {expected:?}, got {message:?}"
                );
            }
            Ok(pipeline) => panic!(
                "expected error containing {expected:?}, materialized pipeline with {} nodes",
                pipeline.pipeline.len()
            ),
        }
    }

    fn assert_hydrate_validation_error(pipeline: &seaglass_types::pipeline::pipeline::Pipeline, expected: &str) {
        let err = crate::pipeline::hydrate::try_hydrate(pipeline).expect_err("invalid pipeline should fail hydration");
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message) if message == expected
        ));

        let mut doc = automerge::AutoCommit::new();
        let err = crate::pipeline::hydrate::hydrate_into(&mut doc, &automerge::ROOT, pipeline)
            .expect_err("invalid pipeline should fail hydration into existing doc");
        assert!(matches!(
            err,
            crate::common::error::DocumentError::ValidationError(message) if message == expected
        ));
        assert!(
            crate::common::schema_helpers::get_string(&doc, &automerge::ROOT, crate::pipeline::schema::VERSION)
                .expect("version lookup failed")
                .is_none(),
            "failed hydration must not write version"
        );
        assert!(
            crate::common::schema_helpers::get_list(&doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE)
                .expect("pipeline lookup failed")
                .is_none(),
            "failed hydration must not write pipeline list"
        );
    }

    fn assert_root_stays_empty_after_hydrate_error(pipeline: &seaglass_types::pipeline::pipeline::Pipeline, expected: &str) {
        assert_hydrate_validation_error(pipeline, expected);
        assert!(
            crate::pipeline::hydrate::hydrate(pipeline).is_err(),
            "hydrate must not return an empty default document for invalid input"
        );
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn pipeline_with_validation(validation: seaglass_types::pipeline::validation_item::Validation) -> seaglass_types::pipeline::pipeline::Pipeline {
        let mut pipeline = make_empty_pipeline();
        let mut node = make_node(NodeFixture {
            id: "n1",
            name: "Invalid",
        });
        node.validations = vec![validation];
        pipeline.pipeline = vec![node];
        pipeline
    }

    fn assert_hydrate_rejects_validation(validation: seaglass_types::pipeline::validation_item::Validation, expected: &str) {
        let pipeline = pipeline_with_validation(validation);
        assert_hydrate_validation_error(&pipeline, expected);
    }

    fn first_validation_object(doc: &automerge::AutoCommit) -> automerge::ObjId {
        let first_node = required_list_map(doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE, 0);
        required_list_map(doc, &first_node, crate::pipeline::schema::VALIDATIONS, 0)
    }

    fn assert_materialize_rejects_empty_validation_name(original: &seaglass_types::pipeline::pipeline::Pipeline) {
        let mut doc = crate::pipeline::hydrate::hydrate(original).expect("hydrate failed");
        let first_validation = first_validation_object(&doc);
        doc.put(&first_validation, crate::pipeline::schema::NAME, "")
            .expect("write empty validation name");
        assert_materialize_error_contains(&doc, "pipeline validation name must not be empty");
    }

    struct ValidationFieldCorruption<'a> {
        key: &'a str,
        expected: &'a str,
    }

    fn assert_materialize_rejects_empty_validation_field(
        original: &seaglass_types::pipeline::pipeline::Pipeline,
        corruption: ValidationFieldCorruption<'_>,
    ) {
        let mut doc = crate::pipeline::hydrate::hydrate(original).expect("hydrate failed");
        let first_validation = first_validation_object(&doc);
        doc.put(&first_validation, corruption.key, "")
            .expect("write empty optional validation field");
        assert_materialize_error_contains(&doc, corruption.expected);
    }

    fn assert_materialize_rejects_empty_validation_tag(original: &seaglass_types::pipeline::pipeline::Pipeline) {
        let mut doc = crate::pipeline::hydrate::hydrate(original).expect("hydrate failed");
        let first_validation = first_validation_object(&doc);
        let tags_list = crate::common::schema_helpers::get_list(&doc, &first_validation, crate::pipeline::schema::TAGS)
            .expect("read validation tags")
            .expect("validation tags exist");
        doc.put(&tags_list, 0, "")
            .expect("write empty validation tag");
        assert_materialize_error_contains(
            &doc,
            "pipeline validation 'check_positive' tag must not be empty",
        );
    }

    fn assert_materialize_rejects_invalid_validation_mode(original: &seaglass_types::pipeline::pipeline::Pipeline) {
        let mut doc = crate::pipeline::hydrate::hydrate(original).expect("hydrate failed");
        let first_validation = first_validation_object(&doc);
        doc.put(&first_validation, crate::pipeline::schema::MODE, "Sometimes")
            .expect("write invalid validation mode");
        assert_materialize_error_contains(&doc, "pipeline validation mode 'Sometimes' is invalid");
    }

    /// Compare two pipelines field-by-field, ignoring #[serde(skip)] runtime state.
    fn assert_pipelines_equal(a: &seaglass_types::pipeline::pipeline::Pipeline, b: &seaglass_types::pipeline::pipeline::Pipeline) {
        assert_eq!(a.version, b.version, "version mismatch");
        assert_eq!(a.metadata, b.metadata, "metadata mismatch");
        assert_eq!(a.io, b.io, "io mismatch");
        assert_eq!(a.execution, b.execution, "execution mismatch");
        assert_eq!(a.validation, b.validation, "validation mismatch");
        assert_eq!(a.pipeline.len(), b.pipeline.len(), "node count mismatch");

        for (i, (na, nb)) in a.pipeline.iter().zip(b.pipeline.iter()).enumerate() {
            assert_eq!(na.id, nb.id, "node[{i}].id");
            assert_eq!(na.name, nb.name, "node[{i}].name");
            assert_eq!(na.input_source, nb.input_source, "node[{i}].input_source");
            assert_eq!(na.position, nb.position, "node[{i}].position");
            assert_eq!(
                na.transformations, nb.transformations,
                "node[{i}].transformations"
            );
            assert_eq!(na.validations, nb.validations, "node[{i}].validations");
        }
    }

    // -----------------------------------------------------------------------
    // Hydrate tests
    // -----------------------------------------------------------------------
