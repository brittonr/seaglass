use automerge::transaction::Transactable;
use automerge::ReadDoc;

const FIXED_COLLECTION_TIMESTAMP: &str = "2025-01-02T03:04:05+00:00";

struct CollectionSpec<'a> {
    id: &'a str,
    name: &'a str,
    description: Option<&'a str>,
    tags: &'a [String],
    visibility: &'a str,
}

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
    doc: &mut seaglass_document::rules::document::RuleDocument,
) -> &serde_json::Value {
    must_ok(doc.materialize(), "materialize rule document")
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

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn must_object<'a>(
    value: &'a serde_json::Value,
    context: &str,
) -> &'a serde_json::Map<String, serde_json::Value> {
    match value.as_object() {
        Some(items) => items,
        None => {
            assert!(false, "{context}: expected object, got {value}");
            std::process::abort();
        }
    }
}

fn assert_error_mentions_any<E: std::fmt::Display>(error: &E, snippets: &[&str]) {
    let rendered = error.to_string();
    let has_any_mention = snippets.iter().any(|snippet| rendered.contains(snippet));
    assert!(
        has_any_mention,
        "expected error to mention one of {snippets:?}, got: {rendered}"
    );
}

fn create_collection_with_timestamp(
    doc: &mut seaglass_document::rules::document::RuleDocument,
    spec: CollectionSpec<'_>,
) {
    must_ok(
        doc.create_collection_at(&seaglass_document::rules::document::NewCollection {
            id: spec.id,
            name: spec.name,
            description: spec.description,
            tags: spec.tags,
            visibility: spec.visibility,
            now_rfc3339: FIXED_COLLECTION_TIMESTAMP,
        }),
        "create collection with fixed timestamp",
    );
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn raw_collection_object(
    doc: &seaglass_document::rules::document::RuleDocument,
    collection_id: &str,
) -> automerge::ObjId {
    let collections = must_some(
        must_ok(
            seaglass_document::common::schema_helpers::get_map(
                doc.doc(),
                &automerge::ROOT,
                seaglass_document::rules::schema::COLLECTIONS,
            ),
            "read collections",
        ),
        "collections map exists",
    );
    must_some(
        must_ok(
            seaglass_document::common::schema_helpers::get_map(
                doc.doc(),
                &collections,
                collection_id,
            ),
            "read collection map",
        ),
        "collection map exists",
    )
}

fn raw_rules_list(
    doc: &seaglass_document::rules::document::RuleDocument,
    collection_id: &str,
) -> automerge::ObjId {
    let collection = raw_collection_object(doc, collection_id);
    must_some(
        must_ok(
            seaglass_document::common::schema_helpers::get_list(
                doc.doc(),
                &collection,
                seaglass_document::rules::schema::RULES,
            ),
            "read rules",
        ),
        "rules list exists",
    )
}

fn raw_rule_object_at(
    doc: &seaglass_document::rules::document::RuleDocument,
    collection_id: &str,
    index: usize,
) -> automerge::ObjId {
    let rules = raw_rules_list(doc, collection_id);
    match doc.doc().get(&rules, index) {
        Ok(Some((automerge::Value::Object(automerge::ObjType::Map), id))) => id,
        other => {
            assert!(false, "rule map exists at index {index}: {other:?}");
            std::process::abort();
        }
    }
}

fn raw_metadata_object(doc: &seaglass_document::rules::document::RuleDocument) -> automerge::ObjId {
    must_some(
        must_ok(
            seaglass_document::common::schema_helpers::get_map(
                doc.doc(),
                &automerge::ROOT,
                seaglass_document::rules::schema::METADATA,
            ),
            "read metadata",
        ),
        "metadata map exists",
    )
}

// -----------------------------------------------------------------------
// Construction and round-trip
// -----------------------------------------------------------------------

#[test]
fn new_document_has_default_shape() {
    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    let val = materialize_cached(&mut doc);
    assert!(val["metadata"].is_object());
    assert!(val["global_tags"].is_array());
    assert!(val["collections"].is_object());
    assert_eq!(
        must_object(&val["collections"], "default collections").len(),
        0
    );
}

#[test]
fn materialize_rejects_nested_metadata_without_skipping() {
    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    let metadata = raw_metadata_object(&doc);
    let nested = must_ok(
        seaglass_document::common::schema_helpers::put_map(
            doc.raw_doc_for_corruption_fixture(),
            &metadata,
            "nested",
        ),
        "put nested metadata",
    );
    must_ok(
        seaglass_document::common::schema_helpers::put_string(
            doc.raw_doc_for_corruption_fixture(),
            &nested,
            "value",
            Some("ignored"),
        ),
        "put nested metadata value",
    );

    let err = must_err(
        doc.materialize_fresh(),
        "nested metadata must fail instead of being skipped",
    );
    let rendered = err.to_string();
    assert!(
        rendered.contains("metadata field 'nested'"),
        "unexpected error: {rendered}"
    );
    assert!(
        rendered.contains("string, number, or bool"),
        "unexpected error: {rendered}"
    );
    assert!(
        must_ok(
            seaglass_document::common::schema_helpers::get_map(doc.doc(), &metadata, "nested"),
            "read nested metadata after failed materialize",
        )
        .is_some(),
        "nested metadata was mutated"
    );
}
