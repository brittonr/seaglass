#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn set_endpoint_rejects_corrupt_stored_mapping_without_mutating() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc.set_source(&serde_json::json!({ "format": "xml" })),
        "seed source before corrupting mapping",
    );
    must_ok(
        doc.add_mapping(&serde_json::json!({ "target_field": "identifier" })),
        "add mapping before corrupting stored JSON",
    );
    corrupt_first_mapping_json(&mut doc);

    let err = must_err(
        doc.set_source(&serde_json::json!({ "format": "json" })),
        "source update should reject corrupt stored mapping first",
    );
    assert_error_mentions_any(&err, &["invalid stored mapping JSON"]);
    assert_eq!(
        raw_endpoint_format(&doc, seaglass_document::mapping::schema::SOURCE).as_deref(),
        Some("xml")
    );
}

#[test]
fn add_mapping_rejects_corrupt_existing_mapping_without_appending() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc.add_mapping(&serde_json::json!({ "target_field": "identifier" })),
        "add mapping before corrupting stored JSON",
    );
    corrupt_first_mapping_json(&mut doc);

    let err = must_err(
        doc.add_mapping(&serde_json::json!({ "target_field": "second" })),
        "mapping add should reject corrupt stored mapping first",
    );
    assert_error_mentions_any(&err, &["invalid stored mapping JSON"]);
    assert_eq!(raw_mapping_count(&doc), 1);
}

#[test]
fn add_and_remove_mappings() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();

    must_ok(
        doc.add_mapping(&serde_json::json!({ "target_field": "age", "source_field": "user_age" })),
        "add first mapping",
    );
    must_ok(
        doc.add_mapping(
            &serde_json::json!({ "target_field": "name", "source_field": "user_name" }),
        ),
        "add second mapping",
    );

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after adding mappings",
    );
    assert_eq!(must_array(&val["mappings"], "mappings after add").len(), 2);

    must_ok(doc.remove_mapping(0), "remove mapping at index 0");

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after removing mapping",
    );
    let mappings = must_array(&val["mappings"], "mappings after remove");
    assert_eq!(mappings.len(), 1);
    assert_eq!(mappings[0]["target_field"], "name");
}

#[test]
fn remove_mapping_out_of_bounds() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    let err = must_err(
        doc.remove_mapping(5),
        "remove out-of-bounds mapping should fail",
    );
    assert_error_mentions_any(&err, &["out of bounds", "not found", "missing"]);
}

#[test]
fn remove_mapping_rejects_corrupt_stored_mapping_without_mutating() {
    use automerge::ReadDoc;

    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc.add_mapping(&serde_json::json!({ "source_field": "id", "target_field": "identifier" })),
        "add valid mapping before corrupting stored JSON",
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
        doc.remove_mapping(0),
        "remove mapping should reject corrupt stored mapping before deleting",
    );
    assert_error_mentions_any(&err, &["invalid stored mapping JSON"]);

    let mappings = must_some(
        must_ok(
            seaglass_document::common::schema_helpers::get_list(
                doc.doc(),
                &automerge::ROOT,
                seaglass_document::mapping::schema::MAPPINGS,
            ),
            "read mappings after failed remove",
        ),
        "mappings list still exists",
    );
    assert_eq!(doc.doc().length(&mappings), 1);
    let stored = must_ok(
        seaglass_document::common::schema_helpers::get_string(
            doc.doc(),
            &mapping,
            seaglass_document::mapping::schema::MAPPING_JSON,
        ),
        "read corrupt mapping JSON after failed remove",
    );
    assert_eq!(stored.as_deref(), Some("{"));
}

#[test]
fn add_mapping_up_to_capacity() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    for i in 0..10 {
        must_ok(
            doc.add_mapping(&serde_json::json!({ "target_field": format!("field_{i}") })),
            "add bounded mapping fixture",
        );
    }
    let val = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after bounded mapping add",
    );
    assert_eq!(
        must_array(&val["mappings"], "bounded mappings after add").len(),
        10
    );
}

// -----------------------------------------------------------------------
// Merge
// -----------------------------------------------------------------------

#[test]
fn merge_two_documents() {
    const LEFT_DOC_NAME: &str = "doc_a";
    const LEFT_MAPPING_FIELD: &str = "from_a";
    const RIGHT_MAPPING_FIELD: &str = "from_b";

    debug_assert!(!LEFT_DOC_NAME.is_empty());
    debug_assert!(!LEFT_MAPPING_FIELD.is_empty());
    debug_assert!(!RIGHT_MAPPING_FIELD.is_empty());

    let mut doc_a = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc_a.update_metadata(Some(LEFT_DOC_NAME), None, None, None),
        "update metadata for doc_a",
    );
    must_ok(
        doc_a.add_mapping(&serde_json::json!({ "target_field": LEFT_MAPPING_FIELD })),
        "add mapping to doc_a",
    );

    let mut doc_b = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc_b.add_mapping(&serde_json::json!({ "target_field": RIGHT_MAPPING_FIELD })),
        "add mapping to doc_b",
    );

    must_ok(doc_a.merge(&mut doc_b), "merge mapping documents");

    let val = must_ok(
        doc_a.materialize_fresh(),
        "materialize merged mapping document",
    );
    assert!(val["mappings"].is_array());
}
