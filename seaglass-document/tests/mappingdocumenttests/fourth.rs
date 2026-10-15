#[test]
fn merge_rejects_corrupt_other_document_without_mutating() {
    use automerge::ReadDoc;

    let mut left = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        left.add_mapping(&serde_json::json!({ "target_field": "left" })),
        "add left mapping before rejected merge",
    );
    let before = must_ok(
        left.materialize_fresh(),
        "materialize left before rejected mapping merge",
    );

    let mut right = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        right.add_mapping(&serde_json::json!({ "target_field": "right" })),
        "add right mapping before corrupting stored JSON",
    );
    let mappings = must_some(
        must_ok(
            seaglass_document::common::schema_helpers::get_list(
                right.doc(),
                &automerge::ROOT,
                seaglass_document::mapping::schema::MAPPINGS,
            ),
            "read right mappings",
        ),
        "right mappings list exists",
    );
    let mapping = match right.doc().get(&mappings, 0) {
        Ok(Some((automerge::Value::Object(automerge::ObjType::Map), id))) => id,
        other => {
            assert!(false, "right mapping map exists: {other:?}");
            std::process::abort();
        }
    };
    must_ok(
        seaglass_document::common::schema_helpers::put_string(
            right.raw_doc_for_corruption_fixture(),
            &mapping,
            seaglass_document::mapping::schema::MAPPING_JSON,
            Some("{"),
        ),
        "corrupt right stored mapping JSON",
    );

    let err = must_err(
        left.merge(&mut right),
        "merge with corrupt mapping document should fail closed",
    );
    assert_error_mentions_any(&err, &["invalid stored mapping JSON"]);

    let after = must_ok(
        left.materialize_fresh(),
        "materialize left after rejected mapping merge",
    );
    assert_eq!(after, before);
}

// -----------------------------------------------------------------------
// Undo via fork_at
// -----------------------------------------------------------------------

#[test]
fn fork_at_restores_previous_state() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    let heads_before = doc.get_heads();

    must_ok(
        doc.update_metadata(Some("changed"), None, None, None),
        "update metadata before fork restore",
    );

    let mut restored = must_ok(
        doc.fork_at(&heads_before),
        "fork mapping document at saved heads",
    );
    let val = materialize_cached(&mut restored);
    assert_ne!(val["metadata"]["name"], "changed");
}

// -----------------------------------------------------------------------
// Cache invalidation
// -----------------------------------------------------------------------

#[test]
fn mutations_invalidate_cache() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    let _ = materialize_cached(&mut doc);

    must_ok(
        doc.update_metadata(Some("after-cache"), None, None, None),
        "update metadata after cache prime",
    );

    let val = materialize_cached(&mut doc);
    assert_eq!(val["metadata"]["name"], "after-cache");
}

// -----------------------------------------------------------------------
// Edge cases
// -----------------------------------------------------------------------

#[test]
fn from_value_with_validation_config() {
    let input = serde_json::json!({
        "metadata": { "name": "val-test" },
        "source": { "format": "csv" },
        "target": { "format": "csv" },
        "mappings": [],
        "validation": {
            "on_error": "skip",
            "rules": [{ "type": "not_null", "column": "id" }]
        }
    });

    let mut doc = must_ok(
        seaglass_document::mapping::document::MappingSchemaDocument::from_value(&input),
        "valid mapping document",
    );
    let output = materialize_cached(&mut doc);
    assert!(!output["validation"].is_null());
}

#[test]
fn from_value_with_endpoint_options() {
    let input = serde_json::json!({
        "metadata": {},
        "source": { "format": "csv", "options": { "delimiter": "," } },
        "target": { "format": "csv" },
        "mappings": []
    });

    let mut doc = must_ok(
        seaglass_document::mapping::document::MappingSchemaDocument::from_value(&input),
        "valid mapping document",
    );
    let output = materialize_cached(&mut doc);
    assert_eq!(output["source"]["format"], "csv");
    assert!(output["source"].get("options").is_some());
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn materialize_rejects_corrupt_stored_mapping_json() {
    use automerge::ReadDoc;

    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc.add_mapping(&serde_json::json!({ "source_field": "id", "target_field": "identifier" })),
        "add valid mapping",
    );

    let mappings = must_some(
        must_ok(
            seaglass_document::common::schema_helpers::get_list(
                doc.doc(),
                &automerge::ROOT,
                seaglass_document::mapping::schema::MAPPINGS,
            ),
            "read mappings",
        ),
        "mappings list exists",
    );
    let mapping = match doc.doc().get(&mappings, 0) {
        Ok(Some((automerge::Value::Object(automerge::ObjType::Map), id))) => id,
        other => {
            assert!(false, "first mapping map exists: {other:?}");
            std::process::abort();
        }
    };
    must_ok(
        seaglass_document::common::schema_helpers::put_string(
            doc.raw_doc_for_corruption_fixture(),
            &mapping,
            seaglass_document::mapping::schema::MAPPING_JSON,
            Some("{"),
        ),
        "write corrupt mapping JSON",
    );

    let err = must_err(
        doc.materialize_fresh(),
        "corrupt stored mapping JSON should fail closed",
    );
    assert_error_mentions_any(&err, &["invalid stored mapping JSON"]);
}
