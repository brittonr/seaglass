#[test]
fn from_value_round_trips() {
    let input = serde_json::json!({
        "metadata": { "version": "2.0.0" },
        "global_tags": ["finance", "compliance"],
        "collections": {
            "coll_1": {
                "id": "coll_1",
                "name": "Financial Rules",
                "description": "Rules for financial data",
                "tags": ["finance"],
                "rules": [
                    { "id": "r1", "name": "not_null_check", "column": "amount" },
                    { "id": "r2", "name": "range_check", "min": 0, "max": 999999 }
                ],
                "rule_order": ["r1", "r2"],
                "subcollections": [],
                "contributors": ["alice"]
            }
        }
    });

    let mut doc = must_ok(
        seaglass_document::rules::document::RuleDocument::from_value(&input),
        "valid rule document",
    );
    let output = materialize_cached(&mut doc);

    assert_eq!(output["metadata"]["version"], "2.0.0");

    let tags = must_array(&output["global_tags"], "global tags after round trip");
    assert_eq!(tags.len(), 2);
    assert_eq!(tags[0], "finance");

    let coll = &output["collections"]["coll_1"];
    assert_eq!(coll["name"], "Financial Rules");

    let rules = must_array(&coll["rules"], "rules after round trip");
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0]["id"], "r1");
    assert_eq!(rules[1]["id"], "r2");

    let rule_order = must_array(&coll["rule_order"], "rule order after round trip");
    assert_eq!(rule_order.len(), 2);

    let contributors = must_array(&coll["contributors"], "contributors after round trip");
    assert_eq!(contributors[0], "alice");
}

#[test]
fn binary_round_trip() {
    let input = serde_json::json!({
        "metadata": { "version": "1.0.0" },
        "global_tags": ["test"],
        "collections": {
            "c1": {
                "id": "c1",
                "name": "Test Collection",
                "rules": [{ "id": "r1", "type": "not_null" }],
                "tags": [],
                "rule_order": [],
                "subcollections": [],
                "contributors": []
            }
        }
    });

    let mut doc = must_ok(
        seaglass_document::rules::document::RuleDocument::from_value(&input),
        "valid rule document",
    );
    let bytes = doc.save();

    let mut restored = must_ok(
        seaglass_document::rules::document::RuleDocument::from_bytes(&bytes),
        "restore rule document bytes",
    );
    let output = materialize_cached(&mut restored);
    assert_eq!(output["collections"]["c1"]["name"], "Test Collection");
    assert_eq!(
        must_array(
            &output["collections"]["c1"]["rules"],
            "restored collection rules",
        )
        .len(),
        1
    );
}

// -----------------------------------------------------------------------
// Collection mutations
// -----------------------------------------------------------------------

#[test]
fn create_collection() {
    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    let tags = ["tag1".to_string(), "tag2".to_string()];
    create_collection_with_timestamp(
        &mut doc,
        CollectionSpec {
            id: "new_coll",
            name: "New Collection",
            description: Some("A test collection"),
            tags: &tags,
            visibility: "private",
        },
    );

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after creating collection",
    );
    let coll = &val["collections"]["new_coll"];
    assert_eq!(coll["id"], "new_coll");
    assert_eq!(coll["name"], "New Collection");
    assert_eq!(coll["description"], "A test collection");
    assert_eq!(coll["visibility"], "private");
    assert_eq!(coll["created_at"], FIXED_COLLECTION_TIMESTAMP);
    assert_eq!(coll["updated_at"], FIXED_COLLECTION_TIMESTAMP);

    let tags = must_array(&coll["tags"], "created collection tags");
    assert_eq!(tags.len(), 2);
    assert_eq!(tags[0], "tag1");
}

#[test]
fn create_collection_at_preserves_explicit_id_in_materialized_document() {
    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    let tags = ["tag1".to_string()];
    create_collection_with_timestamp(
        &mut doc,
        CollectionSpec {
            id: "collection-explicit-id",
            name: "New Collection",
            description: Some("A test collection"),
            tags: &tags,
            visibility: "private",
        },
    );

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after explicit-id collection",
    );
    let coll = &val["collections"]["collection-explicit-id"];

    assert_eq!(coll["id"], "collection-explicit-id");
    assert_eq!(coll["name"], "New Collection");
}

#[test]
fn create_collection_rejects_duplicate_id_without_mutating() {
    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    create_collection_with_timestamp(
        &mut doc,
        CollectionSpec {
            id: "c1",
            name: "Original",
            description: None,
            tags: &[],
            visibility: "public",
        },
    );

    let err = must_err(
        doc.create_collection_at(&seaglass_document::rules::document::NewCollection {
            id: "c1",
            name: "Replacement",
            description: Some("should not replace"),
            tags: &[],
            visibility: "private",
            now_rfc3339: FIXED_COLLECTION_TIMESTAMP,
        }),
        "duplicate collection id should fail closed",
    );
    assert_error_mentions_any(&err, &["rule collection 'c1' already exists"]);

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected duplicate collection",
    );
    let collections = must_object(&val["collections"], "collections after duplicate create");
    assert_eq!(collections.len(), 1);
    assert_eq!(val["collections"]["c1"]["name"], "Original");
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn create_collection_rejects_empty_id_without_mutating() {
    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    let err = must_err(
        doc.create_collection_at(&seaglass_document::rules::document::NewCollection {
            id: "",
            name: "Invalid",
            description: None,
            tags: &[],
            visibility: "public",
            now_rfc3339: FIXED_COLLECTION_TIMESTAMP,
        }),
        "empty collection id should fail closed",
    );
    assert_error_mentions_any(&err, &["rule collection id must not be empty"]);

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected empty collection id",
    );
    assert_eq!(
        must_object(&val["collections"], "collections after rejected create").len(),
        0
    );
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn create_collection_rejects_empty_name_without_mutating() {
    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    let err = must_err(
        doc.create_collection_at(&seaglass_document::rules::document::NewCollection {
            id: "bad",
            name: "",
            description: None,
            tags: &[],
            visibility: "public",
            now_rfc3339: FIXED_COLLECTION_TIMESTAMP,
        }),
        "empty collection name should fail closed",
    );
    assert_error_mentions_any(&err, &["rule collection name must not be empty"]);

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize after rejected empty collection name",
    );
    assert_eq!(
        must_object(&val["collections"], "collections after rejected create").len(),
        0
    );
}
