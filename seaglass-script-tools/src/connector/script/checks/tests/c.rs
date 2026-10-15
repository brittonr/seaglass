#[test]


fn s3_capture_policy_denies_malformed_policy_before_client_effects() {
    let mut policy = valid_s3_capture_policy();
    policy["policy_version"] = serde_json::json!("wrong-schema");
    policy["authority"] = serde_json::json!(null);
    policy["capture_bounds"]["max_objects"] = serde_json::json!(0);
    policy["capture_bounds"]["allowed_families"] = serde_json::json!([]);

    let reasons = denied_reasons(
        plan_s3_production_evidence_capture(true, Some(&policy))
            .expect("malformed policy should still produce a denied plan"),
    );

    assert!(reasons.contains(&"bad-policy-schema"));
    assert!(reasons.contains(&"malformed-policy"));
    assert!(reasons.contains(&"malformed-capture-bounds"));
    assert!(reasons.contains(&"missing-evidence-family"));
}

#[test]

fn s3_capture_policy_denies_raw_secret_and_namespace_material() {
    let mut policy = valid_s3_capture_policy();
    policy["authority"]["credential_ref_id"] =
        serde_json::json!("secret_access_key=raw-do-not-use");
    policy["namespace_policy"]["prefix_identity_hash"] =
        serde_json::json!("raw_prefix=private-prefix");

    let reasons = denied_reasons(
        plan_s3_production_evidence_capture(true, Some(&policy))
            .expect("raw policy should still produce a denied plan"),
    );

    assert_eq!(reasons, vec!["raw-authority-or-namespace-material"]);
}

#[test]

fn s3_capture_policy_denies_broad_scan_flags() {
    for flag in [
        "allow_root_scan",
        "allow_unrestricted_listing",
        "allow_arbitrary_prefixes",
        "allow_object_payload_capture",
    ] {
        let mut policy = valid_s3_capture_policy();
        policy["namespace_policy"][flag] = serde_json::json!(true);

        let reasons = denied_reasons(
            plan_s3_production_evidence_capture(true, Some(&policy))
                .expect("broad scan policy should still produce a denied plan"),
        );

        assert_eq!(reasons, vec!["unsupported-broad-scan"], "{flag}");
    }
}

#[test]

fn s3_capture_policy_denies_unsupported_evidence_family() {
    let mut policy = valid_s3_capture_policy();
    policy["capture_bounds"]["allowed_families"] =
        serde_json::json!(["schema-discovery", "data-lake-catalog"]);

    let reasons = denied_reasons(
        plan_s3_production_evidence_capture(true, Some(&policy))
            .expect("unsupported family should still produce a denied plan"),
    );

    assert_eq!(reasons, vec!["unsupported-evidence-family"]);
}

#[test]

fn s3_capture_policy_denies_unsupported_adjacent_capabilities() {
    for (field, value) in [
        (
            "adjacent_capabilities",
            serde_json::json!({"data_lake_catalog": true}),
        ),
        ("data_lake_catalog", serde_json::json!({"enabled": true})),
        ("public_production_claim", serde_json::json!(true)),
        ("sla_claim", serde_json::json!({"tier": "unsupported"})),
    ] {
        let mut policy = valid_s3_capture_policy();
        policy[field] = value;

        let reasons = denied_reasons(
            plan_s3_production_evidence_capture(true, Some(&policy))
                .expect("adjacent capability policy should still produce a denied plan"),
        );

        assert_eq!(reasons, vec!["unsupported-adjacent-capability"], "{field}");
    }
}

#[test]

fn s3_capture_receipt_rejects_unsupported_family() {
    let mut receipt = valid_s3_capture_receipt();
    receipt["families"]["data-lake-catalog"] = serde_json::json!({
        "family_id": "data-lake-catalog",
        "redacted_identity_refs": ["run_hash"]
    });

    let error = validate_s3_capture_receipt(&receipt)
        .expect_err("unsupported receipt family should fail closed");

    assert!(error.contains("unsupported family: data-lake-catalog"));
}

#[test]

fn s3_capture_receipt_accepts_redacted_non_promoting_receipt() {
    validate_s3_capture_receipt(&valid_s3_capture_receipt())
        .expect("redacted non-promoting capture receipt should pass");
}

#[test]

fn s3_capture_receipt_rejects_raw_or_promoting_receipt() {
    let mut receipt = valid_s3_capture_receipt();
    receipt["families"]["schema-discovery"]["raw_object_key"] =
        serde_json::json!("raw/object/key.csv");
    receipt["state"]["eligible_for_promotion"] = serde_json::json!(true);

    let error = validate_s3_capture_receipt(&receipt)
        .expect_err("raw or promoting capture receipt should fail closed");

    assert!(error.contains("raw authority or namespace material"));
}

#[test]

fn s3_capture_fixture_output_is_redacted_and_non_promoting() {
    let policy = s3_capture_fixture("policy.synthetic-redacted.json");
    let plan = plan_s3_production_evidence_capture(true, Some(&policy))
        .expect("synthetic fixture policy should plan deterministically");
    let receipt = synthetic_s3_capture_receipt(&plan)
        .expect("approved synthetic fixture plan should produce receipt");
    let fixture_receipt = s3_capture_fixture("receipt.synthetic-redacted.json");

    assert_eq!(receipt, fixture_receipt);
    validate_s3_capture_receipt(&fixture_receipt)
        .expect("synthetic capture receipt should be redacted and non-promoting");
    assert_eq!(fixture_receipt["state"]["production_supported"], false);
    assert_eq!(fixture_receipt["state"]["eligible_for_promotion"], false);
}

fn incomplete_promotion_fixture_from_capture_receipt() -> serde_json::Value {
    let receipt = s3_capture_fixture("receipt.synthetic-redacted.json");
    serde_json::json!({
        "schema_version": S3_PROMOTION_SCHEMA,
        "connector_id": "s3-object-store",
        "target": {
            "revision": S3_PROMOTION_TARGET_REVISION,
            "environment": S3_PROMOTION_TARGET_ENVIRONMENT
        },
        "non_promoting": true,
        "state": {
            "production_supported": false,
            "eligible_for_promotion": false,
            "non_promoting": true
        },
        "required_artifacts": receipt["families"].clone()
    })
}

#[test]

fn s3_promotion_checker_rejects_capture_receipt_as_promotion_evidence() {
    let receipt = s3_capture_fixture("receipt.synthetic-redacted.json");

    validate_s3_capture_receipt(&receipt)
        .expect("capture receipt itself should remain a valid non-promoting receipt");
    let error = validate_s3_promotion_fixture(&receipt)
        .expect_err("capture receipt schema must not be accepted as promotion evidence");

    assert!(error.contains("bad S3 promotion evidence schema"));
}

#[test]

fn s3_promotion_checker_rejects_incomplete_captured_artifacts() {
    let fixture = incomplete_promotion_fixture_from_capture_receipt();

    assert_eq!(
        validate_s3_promotion_fixture(&fixture).expect("promotion checker should run"),
        S3PromotionFixtureOutcome::Rejected {
            class: "missing-family"
        }
    );
}

#[test]

fn s3_readiness_blocks_incomplete_captured_artifacts() {
    let fixture = incomplete_promotion_fixture_from_capture_receipt();
    let readiness = s3_promotion_readiness_from_fixture(&fixture)
        .expect("readiness should derive from incomplete captured evidence");

    assert_eq!(readiness.checker_status, "failed-closed");
    assert_eq!(readiness.evidence_class, "missing-family");
    assert!(!readiness.production_supported);
    assert!(!readiness.eligible_for_promotion);
    assert!(
        readiness
            .blocker_summary
            .contains("complete the S3 promotion evidence gate first")
    );
}

#[test]

fn s3_promotion_checker_rejects_incomplete_captured_artifacts_with_premature_support() {
    let mut fixture = incomplete_promotion_fixture_from_capture_receipt();
    fixture["production_supported"] = serde_json::json!(true);
    fixture["state"]["eligible_for_promotion"] = serde_json::json!(true);

    assert_eq!(
        validate_s3_promotion_fixture(&fixture).expect("promotion checker should run"),
        S3PromotionFixtureOutcome::Rejected {
            class: "premature-support-fields"
        }
    );
}

