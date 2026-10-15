#[test]
fn delete_collection() {
    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    create_collection_with_timestamp(
        &mut doc,
        CollectionSpec {
            id: "to_delete",
            name: "Delete Me",
            description: None,
            tags: &[],
            visibility: "public",
        },
    );
    create_collection_with_timestamp(
        &mut doc,
        CollectionSpec {
            id: "to_keep",
            name: "Keep Me",
            description: None,
            tags: &[],
            visibility: "public",
        },
    );

    must_ok(
        doc.delete_collection("to_delete"),
        "delete collection to_delete",
    );

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after deleting collection",
    );
    let colls = must_object(&val["collections"], "collections after delete");
    assert_eq!(colls.len(), 1);
    assert!(colls.contains_key("to_keep"));
    assert!(!colls.contains_key("to_delete"));
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn delete_collection_rejects_corrupt_stored_rule_without_mutating() {
    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    create_collection_with_timestamp(
        &mut doc,
        CollectionSpec {
            id: "to_delete",
            name: "Delete Me",
            description: None,
            tags: &[],
            visibility: "public",
        },
    );
    must_ok(
        doc.add_rule(
            "to_delete",
            &serde_json::json!({ "id": "r1", "type": "not_null" }),
        ),
        "add rule before corruption",
    );
    let rule = raw_rule_object_at(&doc, "to_delete", 0);
    must_ok(
        seaglass_document::common::schema_helpers::put_string(
            doc.raw_doc_for_corruption_fixture(),
            &rule,
            seaglass_document::rules::schema::RULE_JSON,
            Some("{"),
        ),
        "corrupt stored rule JSON",
    );

    let err = must_err(
        doc.delete_collection("to_delete"),
        "delete corrupt collection should fail closed",
    );
    assert_error_mentions_any(&err, &["invalid stored rule JSON"]);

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
    assert!(must_ok(
        seaglass_document::common::schema_helpers::get_map(doc.doc(), &collections, "to_delete"),
        "read to_delete after rejected delete"
    )
    .is_some());
}

// -----------------------------------------------------------------------
// Rule mutations
// -----------------------------------------------------------------------

#[test]
fn add_rule_to_collection() {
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
        doc.add_rule(
            "c1",
            &serde_json::json!({ "id": "r1", "type": "not_null", "column": "id" }),
        ),
        "add first rule to c1",
    );
    must_ok(
        doc.add_rule(
            "c1",
            &serde_json::json!({ "id": "r2", "type": "regex", "pattern": "^\\d+$" }),
        ),
        "add second rule to c1",
    );

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after adding rules",
    );
    let rules = must_array(&val["collections"]["c1"]["rules"], "rules in c1");
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0]["id"], "r1");
    assert_eq!(rules[1]["id"], "r2");
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn add_rule_rejects_empty_rule_id_without_mutating() {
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

    let err = must_err(
        doc.add_rule("c1", &serde_json::json!({ "id": "", "type": "not_null" })),
        "empty rule id should fail closed",
    );
    assert_error_mentions_any(&err, &["rule id must not be empty"]);

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected empty rule id",
    );
    assert_eq!(
        must_array(
            &val["collections"]["c1"]["rules"],
            "rules after rejected add"
        )
        .len(),
        0
    );
}

#[test]
fn add_rule_rejects_duplicate_id_without_mutating() {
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
        "add original rule",
    );

    let err = must_err(
        doc.add_rule("c1", &serde_json::json!({ "id": "r1", "type": "regex" })),
        "duplicate rule id should fail closed",
    );
    assert_error_mentions_any(&err, &["rule 'r1' already exists in collection 'c1'"]);

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected duplicate rule",
    );
    let rules = must_array(
        &val["collections"]["c1"]["rules"],
        "rules after duplicate add",
    );
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["type"], "not_null");
}
