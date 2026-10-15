#[test]
fn add_mapping_stores_param_keys_in_canonical_order() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc.add_mapping(&serde_json::json!({
            "target_field": "name",
            "source_field": "full_name",
            "transformation_type": "Replace",
            "params": { "replacement": "new", "pattern": "old" }
        })),
        "add mapping with unordered params",
    );

    let output = materialize_cached(&mut doc);
    let serialized = must_ok(
        serde_json::to_string(output),
        "serialize materialized mapping document",
    );

    assert!(serialized.contains(r#""params":{"pattern":"old","replacement":"new"}"#));
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn nested_mapping_param_objects_serialize_in_canonical_order() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc.add_mapping(&serde_json::json!({
            "target_field": "name",
            "source_field": "full_name",
            "transformation_type": "Replace",
            "params": {
                "z_outer": { "z_inner": 2, "a_inner": 1 },
                "a_outer": [{ "z_item": false, "a_item": true }]
            }
        })),
        "add mapping with nested unordered params",
    );

    let output = materialize_cached(&mut doc);
    let serialized = must_ok(
        serde_json::to_string(output),
        "serialize materialized mapping document",
    );

    assert!(serialized.contains(
        r#""params":{"a_outer":[{"a_item":true,"z_item":false}],"z_outer":{"a_inner":1,"z_inner":2}}"#
    ));
}

#[test]
fn set_source_preserves_option_keys_in_canonical_order() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc.set_source(&serde_json::json!({
            "format": "csv",
            "schema": "source-schema.json",
            "options": { "z_delimiter": ",", "a_header": true }
        })),
        "set source with unordered options",
    );

    let output = materialize_cached(&mut doc);
    let serialized = must_ok(
        serde_json::to_string(output),
        "serialize materialized mapping document",
    );

    assert_eq!(output["source"]["schema"], "source-schema.json");
    assert!(serialized.contains(r#""options":{"a_header":true,"z_delimiter":","}"#));
}

#[test]
fn binary_round_trip() {
    let input = serde_json::json!({
        "metadata": { "name": "persist-test" },
        "source": { "format": "csv" },
        "target": { "format": "parquet" },
        "mappings": []
    });

    let mut doc = must_ok(
        seaglass_document::mapping::document::MappingSchemaDocument::from_value(&input),
        "valid mapping document",
    );
    let bytes = doc.save();

    let mut restored = must_ok(
        seaglass_document::mapping::document::MappingSchemaDocument::from_bytes(&bytes),
        "restore mapping schema bytes",
    );
    let output = materialize_cached(&mut restored);
    assert_eq!(output["metadata"]["name"], "persist-test");
    assert_eq!(output["target"]["format"], "parquet");
}

// -----------------------------------------------------------------------
// Mutations
// -----------------------------------------------------------------------

#[test]
fn update_metadata_partial() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc.update_metadata(Some("updated"), None, Some("a description"), None),
        "update mapping metadata",
    );

    let val = materialize_cached(&mut doc);
    assert_eq!(val["metadata"]["name"], "updated");
    assert_eq!(val["metadata"]["description"], "a description");
}

#[test]
fn set_source_and_target() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc.set_source(&serde_json::json!({ "format": "xml", "schema": "/path/to/schema.xsd" })),
        "set mapping source",
    );
    must_ok(
        doc.set_target(&serde_json::json!({ "format": "json" })),
        "set mapping target",
    );

    let val = materialize_cached(&mut doc);
    assert_eq!(val["source"]["format"], "xml");
    assert_eq!(val["source"]["schema"], "/path/to/schema.xsd");
    assert_eq!(val["target"]["format"], "json");
}

#[test]
fn from_value_rejects_empty_mapping_target_field_without_defaulting() {
    let input = serde_json::json!({
        "metadata": {},
        "source": { "format": "csv" },
        "target": { "format": "json" },
        "mappings": [{ "source_field": "id", "target_field": "" }]
    });

    let err = must_err(
        seaglass_document::mapping::document::MappingSchemaDocument::try_from_value(&input),
        "empty imported mapping target field should fail closed",
    );
    assert_error_mentions_any(&err, &["mapping 0 target_field must not be empty"]);
}

#[test]
fn set_source_rejects_empty_format_without_mutating() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    let err = must_err(
        doc.set_source(&serde_json::json!({ "format": "" })),
        "empty source format should fail closed",
    );
    assert_error_mentions_any(&err, &["mapping source format must not be empty"]);

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected source update",
    );
    assert_eq!(val["source"]["format"], "csv");
}

#[test]
fn set_source_rejects_malformed_options_without_mutating() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc.set_source(&serde_json::json!({ "format": "xml" })),
        "seed source before malformed options update",
    );

    let err = must_err(
        doc.set_source(&serde_json::json!({ "format": "json", "options": "header=true" })),
        "malformed source options should fail closed",
    );
    assert_error_mentions_any(&err, &["mapping source options must be a JSON object"]);

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected source options update",
    );
    assert_eq!(val["source"]["format"], "xml");
}

#[test]
fn add_mapping_rejects_empty_target_field_without_mutating() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    let err = must_err(
        doc.add_mapping(&serde_json::json!({ "source_field": "id", "target_field": "" })),
        "empty target_field should fail closed",
    );
    assert_error_mentions_any(&err, &["mapping target_field must not be empty"]);

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected mapping add",
    );
    assert_eq!(
        must_array(&val["mappings"], "mappings after rejected add").len(),
        0
    );
}

#[test]
fn update_metadata_rejects_corrupt_stored_mapping_without_mutating() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    must_ok(
        doc.update_metadata(Some("before"), None, None, None),
        "seed metadata before corrupting mapping",
    );
    must_ok(
        doc.add_mapping(&serde_json::json!({ "target_field": "identifier" })),
        "add mapping before corrupting stored JSON",
    );
    corrupt_first_mapping_json(&mut doc);

    let err = must_err(
        doc.update_metadata(Some("after"), None, None, None),
        "metadata update should reject corrupt stored mapping first",
    );
    assert_error_mentions_any(&err, &["invalid stored mapping JSON"]);
    assert_eq!(raw_metadata_name(&doc).as_deref(), Some("before"));
}
