#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"))]
fn merge_rejects_corrupt_other_document_without_mutating() {
    let mut left = seaglass_document::rules::document::RuleDocument::new();
    create_collection_with_timestamp(
        &mut left,
        CollectionSpec {
            id: "left",
            name: "Left",
            description: None,
            tags: &[],
            visibility: "public",
        },
    );
    let before = must_ok(
        left.materialize_fresh(),
        "materialize left before rejected merge",
    );

    let mut right = seaglass_document::rules::document::RuleDocument::new();
    create_collection_with_timestamp(
        &mut right,
        CollectionSpec {
            id: "right",
            name: "Right",
            description: None,
            tags: &[],
            visibility: "public",
        },
    );
    must_ok(
        right.add_rule(
            "right",
            &serde_json::json!({ "id": "r1", "type": "not_null" }),
        ),
        "add right rule before corruption",
    );
    let right_rule = raw_rule_object_at(&right, "right", 0);
    must_ok(
        seaglass_document::common::schema_helpers::put_string(
            right.raw_doc_for_corruption_fixture(),
            &right_rule,
            seaglass_document::rules::schema::RULE_JSON,
            Some("{"),
        ),
        "corrupt right stored rule JSON",
    );

    let err = must_err(
        left.merge(&mut right),
        "merge with corrupt right document should fail closed",
    );
    assert_error_mentions_any(&err, &["invalid stored rule JSON"]);

    let after = must_ok(
        left.materialize_fresh(),
        "materialize left after rejected merge",
    );
    assert_eq!(after, before);
}

// -----------------------------------------------------------------------
// Undo via fork_at
// -----------------------------------------------------------------------

#[test]
fn fork_at_restores_before_mutation() {
    const ADDED_COLLECTION_ID: &str = "added";
    const ADDED_COLLECTION_NAME: &str = "Added";

    debug_assert!(!ADDED_COLLECTION_ID.is_empty());
    debug_assert!(!ADDED_COLLECTION_NAME.is_empty());

    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    let heads_before = doc.get_heads();

    create_collection_with_timestamp(
        &mut doc,
        CollectionSpec {
            id: ADDED_COLLECTION_ID,
            name: ADDED_COLLECTION_NAME,
            description: None,
            tags: &[],
            visibility: "public",
        },
    );

    let mut restored = must_ok(
        doc.fork_at(&heads_before),
        "fork rule document at saved heads",
    );
    let val = materialize_cached(&mut restored);
    let colls = must_object(&val["collections"], "collections after fork restore");
    assert_eq!(colls.len(), 0);
}

// -----------------------------------------------------------------------
// Cache invalidation
// -----------------------------------------------------------------------

#[test]
fn mutations_invalidate_materialized_cache() {
    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    let _ = materialize_cached(&mut doc);

    create_collection_with_timestamp(
        &mut doc,
        CollectionSpec {
            id: "new",
            name: "New",
            description: None,
            tags: &[],
            visibility: "public",
        },
    );

    let val = materialize_cached(&mut doc);
    assert!(
        must_object(&val["collections"], "collections after cache invalidation")
            .contains_key("new")
    );
}

// -----------------------------------------------------------------------
// Edge cases
// -----------------------------------------------------------------------

#[test]
fn empty_collections_round_trip() {
    let input = serde_json::json!({
        "metadata": {},
        "global_tags": [],
        "collections": {}
    });
    let mut doc = must_ok(
        seaglass_document::rules::document::RuleDocument::from_value(&input),
        "valid rule document",
    );
    let output = materialize_cached(&mut doc);
    assert_eq!(
        must_object(&output["collections"], "empty collections after round trip").len(),
        0
    );
    assert_eq!(
        must_array(&output["global_tags"], "empty global tags after round trip").len(),
        0
    );
}

#[test]
fn rule_with_nested_json_preserved() {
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

    let complex_rule = serde_json::json!({
        "id": "complex",
        "type": "custom",
        "config": {
            "nested": { "deep": true },
            "list": [1, 2, 3]
        }
    });
    must_ok(doc.add_rule("c1", &complex_rule), "add nested JSON rule");

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after nested JSON rule",
    );
    let rules = must_array(
        &val["collections"]["c1"]["rules"],
        "rules after nested JSON round trip",
    );
    let rule = &rules[0];
    assert_eq!(rule["config"]["nested"]["deep"], true);
    assert_eq!(
        must_array(&rule["config"]["list"], "nested JSON list after round trip").len(),
        3
    );
}
