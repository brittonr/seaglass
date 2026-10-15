#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "test oracle and raw-fixture helper keep assertions at the complete scenario owner"
    )
)]
fn add_rule_rejects_corrupt_existing_rule_without_mutating() {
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
    let first_rule = raw_rule_object_at(&doc, "c1", 0);
    must_ok(
        seaglass_document::common::schema_helpers::put_string(
            doc.raw_doc_for_corruption_fixture(),
            &first_rule,
            seaglass_document::rules::schema::RULE_JSON,
            Some("{"),
        ),
        "corrupt existing stored rule JSON",
    );

    let err = must_err(
        doc.add_rule("c1", &serde_json::json!({ "id": "r2", "type": "regex" })),
        "add with corrupt existing rule should fail closed",
    );
    assert_error_mentions_any(&err, &["invalid stored rule JSON"]);

    let rules = raw_rules_list(&doc, "c1");
    assert_eq!(doc.doc().length(&rules), 1);
}

#[test]
fn from_value_rejects_invalid_rule_without_materializing_default() {
    let input = serde_json::json!({
        "metadata": {},
        "global_tags": [],
        "collections": {
            "c1": {
                "id": "c1",
                "name": "C1",
                "rules": [{ "id": "" }]
            }
        }
    });

    let err = must_err(
        seaglass_document::rules::document::RuleDocument::try_from_value(&input),
        "invalid imported rule should fail closed",
    );
    assert_error_mentions_any(&err, &["rule collection 'c1' rule id must not be empty"]);
}

#[test]
fn remove_rule_from_collection() {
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
        "add removable rule r1",
    );
    must_ok(
        doc.add_rule("c1", &serde_json::json!({ "id": "r2", "type": "regex" })),
        "add retained rule r2",
    );

    must_ok(doc.remove_rule("c1", "r1"), "remove rule r1 from c1");

    let val = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after removing rule",
    );
    let rules = must_array(&val["collections"]["c1"]["rules"], "rules after removal");
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["id"], "r2");
}

#[test]
fn remove_nonexistent_rule_returns_error() {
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
        doc.remove_rule("c1", "nonexistent"),
        "remove nonexistent rule should fail",
    );
    assert_error_mentions_any(&err, &["nonexistent"]);
}

#[test]
fn remove_rule_rejects_missing_stored_rule_id_without_mutating() {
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
        "add first rule",
    );
    must_ok(
        doc.add_rule("c1", &serde_json::json!({ "id": "r2", "type": "regex" })),
        "add target rule",
    );
    let first_rule = raw_rule_object_at(&doc, "c1", 0);
    must_ok(
        doc.raw_doc_for_corruption_fixture()
            .delete(&first_rule, seaglass_document::rules::schema::ID),
        "delete stored rule id",
    );

    let err = must_err(
        doc.remove_rule("c1", "r2"),
        "remove with corrupt stored id should fail closed",
    );
    assert_error_mentions_any(&err, &["stored id must be a string"]);

    let rules = raw_rules_list(&doc, "c1");
    assert_eq!(doc.doc().length(&rules), 2);
    let second_rule = raw_rule_object_at(&doc, "c1", 1);
    assert_eq!(
        must_ok(
            seaglass_document::common::schema_helpers::get_string(
                doc.doc(),
                &second_rule,
                seaglass_document::rules::schema::ID
            ),
            "read target stored id"
        ),
        Some("r2".to_string())
    );
}

#[test]
fn add_rule_to_nonexistent_collection_returns_error() {
    let mut doc = seaglass_document::rules::document::RuleDocument::new();
    let err = must_err(
        doc.add_rule("nope", &serde_json::json!({ "id": "r1" })),
        "add rule to nonexistent collection should fail",
    );
    assert_error_mentions_any(&err, &["nope", "not found", "Not found"]);
}

// -----------------------------------------------------------------------
// Merge
// -----------------------------------------------------------------------

#[test]
fn merge_two_rule_documents() {
    const LEFT_COLLECTION_ID: &str = "ca";
    const LEFT_COLLECTION_NAME: &str = "From A";
    const RIGHT_COLLECTION_ID: &str = "cb";
    const RIGHT_COLLECTION_NAME: &str = "From B";
    const EXPECTED_MERGED_COLLECTION_COUNT: usize = 2;

    debug_assert!(!LEFT_COLLECTION_ID.is_empty());
    debug_assert!(!LEFT_COLLECTION_NAME.is_empty());
    debug_assert!(!RIGHT_COLLECTION_ID.is_empty());
    debug_assert!(!RIGHT_COLLECTION_NAME.is_empty());

    let mut doc_a = seaglass_document::rules::document::RuleDocument::new();
    create_collection_with_timestamp(
        &mut doc_a,
        CollectionSpec {
            id: LEFT_COLLECTION_ID,
            name: LEFT_COLLECTION_NAME,
            description: None,
            tags: &[],
            visibility: "public",
        },
    );

    let mut doc_b = seaglass_document::rules::document::RuleDocument::new();
    create_collection_with_timestamp(
        &mut doc_b,
        CollectionSpec {
            id: RIGHT_COLLECTION_ID,
            name: RIGHT_COLLECTION_NAME,
            description: None,
            tags: &[],
            visibility: "public",
        },
    );

    must_ok(doc_a.merge(&mut doc_b), "merge two rule documents");

    let val = must_ok(
        doc_a.materialize_fresh(),
        "materialize merged rule document",
    );
    let colls = must_object(&val["collections"], "collections after merge");
    assert_eq!(
        colls.len(),
        EXPECTED_MERGED_COLLECTION_COUNT,
        "independent rule documents should union their collections"
    );
    assert!(
        colls.contains_key(LEFT_COLLECTION_ID),
        "left collection should survive the merge"
    );
    assert!(
        colls.contains_key(RIGHT_COLLECTION_ID),
        "right collection should be admitted by the merge"
    );
    assert_eq!(
        colls[RIGHT_COLLECTION_ID]["name"].as_str(),
        Some(RIGHT_COLLECTION_NAME)
    );
    assert_eq!(
        colls[RIGHT_COLLECTION_ID]["visibility"].as_str(),
        Some("public")
    );
}

#[test]
fn merge_shared_history_preserves_existing_collection_edits() {
    const COLLECTION_ID: &str = "shared";
    const COLLECTION_NAME: &str = "Shared";
    const RULE_ID: &str = "right_rule";

    let mut left = seaglass_document::rules::document::RuleDocument::new();
    create_collection_with_timestamp(
        &mut left,
        CollectionSpec {
            id: COLLECTION_ID,
            name: COLLECTION_NAME,
            description: None,
            tags: &[],
            visibility: "private",
        },
    );
    let heads = left.get_heads();
    let mut right = must_ok(left.fork_at(&heads), "fork shared rule document");
    must_ok(
        right.add_rule(
            COLLECTION_ID,
            &serde_json::json!({ "id": RULE_ID, "type": "not_null" }),
        ),
        "add rule on right fork",
    );

    must_ok(
        left.merge(&mut right),
        "merge shared-history rule documents",
    );

    let value = must_ok(left.materialize_fresh(), "materialize shared-history merge");
    let rules = must_array(
        &value["collections"][COLLECTION_ID]["rules"],
        "shared collection rules",
    );
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["id"].as_str(), Some(RULE_ID));
}
