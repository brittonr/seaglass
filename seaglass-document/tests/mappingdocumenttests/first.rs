use automerge::ReadDoc;

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn materialize_cached(
    doc: &mut seaglass_document::mapping::document::MappingSchemaDocument,
) -> &serde_json::Value {
    must_ok(doc.materialize(), "materialize mapping document")
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn must_err<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> E {
    match result {
        Ok(_) => {
            assert!(false, "{context}: expected error");
            std::process::abort();
        }
        Err(error) => error,
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn must_some<T>(value: Option<T>, context: &str) -> T {
    match value {
        Some(value) => value,
        None => {
            assert!(false, "{context}: expected value");
            std::process::abort();
        }
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn must_array<'a>(value: &'a serde_json::Value, context: &str) -> &'a [serde_json::Value] {
    match value.as_array() {
        Some(items) => items.as_slice(),
        None => {
            assert!(false, "{context}: expected array, got {value}");
            std::process::abort();
        }
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn first_mapping_obj(
    doc: &seaglass_document::mapping::document::MappingSchemaDocument,
) -> automerge::ObjId {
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
    match doc.doc().get(&mappings, 0) {
        Ok(Some((automerge::Value::Object(automerge::ObjType::Map), id))) => id,
        other => {
            assert!(false, "first mapping map exists: {other:?}");
            std::process::abort();
        }
    }
}

fn corrupt_first_mapping_json(
    doc: &mut seaglass_document::mapping::document::MappingSchemaDocument,
) -> automerge::ObjId {
    let mapping = first_mapping_obj(doc);
    must_ok(
        seaglass_document::common::schema_helpers::put_string(
            doc.raw_doc_for_corruption_fixture(),
            &mapping,
            seaglass_document::mapping::schema::MAPPING_JSON,
            Some("{"),
        ),
        "write corrupt mapping JSON",
    );
    mapping
}

fn raw_mapping_count(doc: &seaglass_document::mapping::document::MappingSchemaDocument) -> usize {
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
    doc.doc().length(&mappings)
}

fn raw_endpoint_format(
    doc: &seaglass_document::mapping::document::MappingSchemaDocument,
    key: &str,
) -> Option<String> {
    let obj = must_some(
        must_ok(
            seaglass_document::common::schema_helpers::get_map(doc.doc(), &automerge::ROOT, key),
            "read endpoint map",
        ),
        "endpoint map exists",
    );
    must_ok(
        seaglass_document::common::schema_helpers::get_string(
            doc.doc(),
            &obj,
            seaglass_document::mapping::schema::FORMAT,
        ),
        "read endpoint format",
    )
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn raw_metadata_name(
    doc: &seaglass_document::mapping::document::MappingSchemaDocument,
) -> Option<String> {
    let obj = must_some(
        must_ok(
            seaglass_document::common::schema_helpers::get_map(
                doc.doc(),
                &automerge::ROOT,
                seaglass_document::mapping::schema::METADATA,
            ),
            "read metadata map",
        ),
        "metadata map exists",
    );
    must_ok(
        seaglass_document::common::schema_helpers::get_string(
            doc.doc(),
            &obj,
            seaglass_document::mapping::schema::NAME,
        ),
        "read metadata name",
    )
}

fn assert_error_mentions_any<E: std::fmt::Display>(error: &E, snippets: &[&str]) {
    let rendered = error.to_string();
    let has_any_mention = snippets.iter().any(|snippet| rendered.contains(snippet));
    assert!(
        has_any_mention,
        "expected error to mention one of {snippets:?}, got: {rendered}"
    );
}

// -----------------------------------------------------------------------
// Construction and round-trip
// -----------------------------------------------------------------------

#[test]
fn new_document_materializes_default_shape() {
    let mut doc = seaglass_document::mapping::document::MappingSchemaDocument::new();
    let val = materialize_cached(&mut doc);
    assert!(val["metadata"].is_object());
    assert!(val["mappings"].is_array());
    assert_eq!(must_array(&val["mappings"], "default mappings").len(), 0);
}

#[test]
fn from_value_round_trips() {
    let input = serde_json::json!({
        "metadata": { "name": "test-map", "version": "2.0" },
        "source": { "format": "csv" },
        "target": { "format": "json" },
        "mappings": [
            { "target_field": "name", "source_field": "full_name", "transform": "trim" }
        ]
    });

    let mut doc = must_ok(
        seaglass_document::mapping::document::MappingSchemaDocument::from_value(&input),
        "valid mapping document",
    );
    let output = materialize_cached(&mut doc);

    assert_eq!(output["metadata"]["name"], "test-map");
    assert_eq!(output["metadata"]["version"], "2.0");
    assert_eq!(output["source"]["format"], "csv");
    assert_eq!(output["target"]["format"], "json");

    let mappings = must_array(&output["mappings"], "mappings after round trip");
    assert_eq!(mappings.len(), 1);
    assert_eq!(mappings[0]["target_field"], "name");
}

#[test]
fn from_value_materializes_option_and_param_keys_in_canonical_order() {
    let input = serde_json::json!({
        "metadata": { "name": "canonical-map", "version": "1.0" },
        "source": {
            "format": "csv",
            "options": { "z_delimiter": ",", "a_header": true }
        },
        "target": { "format": "json" },
        "mappings": [
            {
                "target_field": "name",
                "source_field": "full_name",
                "transformation_type": "Replace",
                "params": { "replacement": "new", "pattern": "old" }
            }
        ]
    });

    let mut doc = must_ok(
        seaglass_document::mapping::document::MappingSchemaDocument::from_value(&input),
        "valid mapping document with unordered JSON maps",
    );
    let output = materialize_cached(&mut doc);
    let serialized = must_ok(
        serde_json::to_string(output),
        "serialize materialized mapping document",
    );

    assert!(serialized.contains(r#""options":{"a_header":true,"z_delimiter":","}"#));
    assert!(serialized.contains(r#""params":{"pattern":"old","replacement":"new"}"#));
}
