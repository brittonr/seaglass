#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn materialize_rejects_corrupt_stored_rule_json() {
    use automerge::ReadDoc;

    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    create_collection_with_timestamp(
        &mut doc,
        CollectionSpec {
            id: "c1",
            name: "C1",
            description: None,
            tags: &[],
            visibility: "public",
        },
    );
    must_ok(
        doc.add_rule("c1", &serde_json::json!({ "id": "r1", "type": "not_null" })),
        "add valid rule",
    );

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
    let collection = must_some(
        must_ok(
            seaglass_document::common::schema_helpers::get_map(doc.doc(), &collections, "c1"),
            "read c1",
        ),
        "c1 map exists",
    );
    let rules = must_some(
        must_ok(
            seaglass_document::common::schema_helpers::get_list(
                doc.doc(),
                &collection,
                seaglass_document::rules::schema::RULES,
            ),
            "read rules",
        ),
        "rules list exists",
    );
    let rule = match doc.doc().get(&rules, 0) {
        Ok(Some((automerge::Value::Object(automerge::ObjType::Map), id))) => id,
        other => {
            assert!(false, "first rule map exists: {other:?}");
            std::process::abort();
        }
    };
    must_ok(
        seaglass_document::common::schema_helpers::put_string(
            doc.raw_doc_for_corruption_fixture(),
            &rule,
            seaglass_document::rules::schema::RULE_JSON,
            Some("{"),
        ),
        "write corrupt rule JSON",
    );

    let err = must_err(
        doc.materialize_fresh(),
        "corrupt rule JSON should fail closed",
    );
    assert_error_mentions_any(&err, &["invalid stored rule JSON"]);
}
