#[test]

fn s3_promotion_checker_accepts_complete_redacted_fixture() {
    let fixture = s3_fixture("complete-synthetic-redacted.json");

    assert_eq!(
        validate_s3_promotion_fixture(&fixture).expect("fixture validation should run"),
        S3PromotionFixtureOutcome::Accepted
    );
    validate_s3_promotion_fixture_expectation(&fixture)
        .expect("complete fixture should match expectation");
}

#[test]

fn s3_promotion_checker_rejects_negative_fixture_classes() {
    for (path, class) in [
        ("negative-missing-family.json", "missing-family"),
        (
            "negative-premature-support-fields.json",
            "premature-support-fields",
        ),
        (
            "negative-raw-namespace-object-sentinel.json",
            "raw-namespace-object",
        ),
        ("negative-raw-secret-sentinel.json", "raw-secret"),
        ("negative-stale-evidence.json", "stale-evidence"),
        (
            "negative-unsupported-adjacent-capability.json",
            "unsupported-adjacent-capability",
        ),
        ("negative-wrong-target.json", "wrong-target"),
    ] {
        let fixture = s3_fixture(path);

        assert_eq!(
            validate_s3_promotion_fixture(&fixture).expect("fixture validation should run"),
            S3PromotionFixtureOutcome::Rejected { class },
            "{path} should reject as {class}"
        );
        validate_s3_promotion_fixture_expectation(&fixture)
            .expect("negative fixture should match expectation");
    }
}

#[test]

fn s3_readiness_derives_eligible_state_from_accepted_gate() {
    let fixture = s3_fixture("production-evidence-skeleton.json");

    let readiness = s3_promotion_readiness_from_fixture(&fixture)
        .expect("readiness should derive from fixture");

    assert_eq!(readiness.checker_status, "accepted");
    assert_eq!(readiness.evidence_class, "complete-synthetic-redacted");
    assert!(!readiness.production_supported);
    assert!(readiness.eligible_for_promotion);
    assert!(readiness.blocker_summary.contains("gate passed"));
}

#[test]

fn readiness_summary_json_rejects_s3_support_without_gate() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let summary = serde_json::json!({
        "schema_version": "connector-readiness-summary/v2",
        "connectors": [{
            "id": "s3-object-store",
            "production_supported": true,
            "promotion": {
                "eligible_for_promotion": true,
                "s3_promotion_gate": {
                    "checker_status": "failed-closed",
                    "evidence_class": "missing-family",
                    "source_fixture": "docs/fixtures/s3-production-promotion-evidence.json"
                }
            }
        }]
    });

    let error = validate_readiness_summary_json(&summary)
        .expect_err("S3 support still requires accepted promotion evidence");

    assert!(error.contains("before production_supported can be true"));
}

#[test]

fn readiness_summary_json_accepts_s3_support_after_gate() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let summary = serde_json::json!({
        "schema_version": "connector-readiness-summary/v2",
        "connectors": [{
            "id": "s3-object-store",
            "production_supported": true,
            "promotion": {
                "eligible_for_promotion": true,
                "s3_promotion_gate": {
                    "checker_status": "accepted",
                    "evidence_class": "complete-synthetic-redacted",
                    "source_fixture": "docs/fixtures/s3-production-promotion-evidence.json"
                }
            }
        }, {
            "id": "http-webhook",
            "production_supported": false,
            "promotion": {
                "eligible_for_promotion": false,
                "http_webhook_promotion_gate": {
                    "checker_status": "accepted",
                    "evidence_class": "complete-synthetic-redacted",
                    "source_fixture": "docs/fixtures/http-webhook-production-promotion-evidence.json"
                }
            }
        }, {
            "id": "postgres-database",
            "production_supported": true,
            "promotion": {
                "eligible_for_promotion": true,
                "postgres_promotion_gate": {
                    "checker_status": "accepted",
                    "evidence_class": "complete-synthetic-redacted",
                    "source_fixture": "docs/fixtures/postgres-database-production-promotion-evidence.json"
                }
            }
        }]
    });

    validate_readiness_summary_json(&summary)
        .expect("S3 support transition may claim support after checker acceptance");
}

#[test]

fn readiness_summary_json_rejects_capture_receipt_gate_source() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let summary = serde_json::json!({
        "schema_version": "connector-readiness-summary/v2",
        "connectors": [{
            "id": "s3-object-store",
            "production_supported": false,
            "promotion": {
                "eligible_for_promotion": false,
                "s3_promotion_gate": {
                    "checker_status": "accepted",
                    "evidence_class": "s3-production-evidence-capture-receipt/v1",
                    "source_fixture": "docs/fixtures/s3-production-evidence-capture/receipt.synthetic-redacted.json"
                }
            }
        }]
    });

    let error = validate_readiness_summary_json(&summary)
        .expect_err("readiness must not use capture receipts as promotion gate source");

    assert!(error.contains("missing S3 promotion gate source fixture"));
}

#[test]

fn readiness_summary_json_requires_s3_gate_source() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let summary = serde_json::json!({
        "schema_version": "connector-readiness-summary/v2",
        "connectors": [{
            "id": "s3-object-store",
            "production_supported": false,
            "promotion": {
                "eligible_for_promotion": false,
                "s3_promotion_gate": {
                    "checker_status": "failed-closed",
                    "evidence_class": "missing-family",
                    "source_fixture": "docs/fixtures/s3-production-promotion-evidence.json"
                }
            }
        }, {
            "id": "http-webhook",
            "production_supported": false,
            "promotion": {
                "eligible_for_promotion": false,
                "http_webhook_promotion_gate": {
                    "checker_status": "accepted",
                    "evidence_class": "complete-synthetic-redacted",
                    "source_fixture": "docs/fixtures/http-webhook-production-promotion-evidence.json"
                }
            }
        }, {
            "id": "postgres-database",
            "production_supported": false,
            "promotion": {
                "eligible_for_promotion": false,
                "postgres_promotion_gate": {
                    "checker_status": "accepted",
                    "evidence_class": "complete-synthetic-redacted",
                    "source_fixture": "docs/fixtures/postgres-database-production-promotion-evidence.json"
                }
            }
        }]
    });

    validate_readiness_summary_json(&summary)
        .expect("summary with derived S3 gate source should pass");
}

fn postgres_promotion_fixture(name: &str) -> serde_json::Value {
    serde_json::from_str(match name {
            "complete.synthetic-redacted.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/postgres-database-production-promotion-corpus/complete.synthetic-redacted.json")),
            "missing-transaction-sla.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/postgres-database-production-promotion-corpus/missing-transaction-sla.json")),
            "stale-target-scope.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/postgres-database-production-promotion-corpus/stale-target-scope.json")),
            "schema-source-sink-drift.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/postgres-database-production-promotion-corpus/schema-source-sink-drift.json")),
            "raw-authority-material.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/postgres-database-production-promotion-corpus/raw-authority-material.json")),
            "unsupported-cdc-logical-replication.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/postgres-database-production-promotion-corpus/unsupported-cdc-logical-replication.json")),
            "arbitrary-sql.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/postgres-database-production-promotion-corpus/arbitrary-sql.json")),
            "broad-catalog-scan.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/postgres-database-production-promotion-corpus/broad-catalog-scan.json")),
            "premature-support-fields.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/postgres-database-production-promotion-corpus/premature-support-fields.json")),
            _ => panic!("unknown Postgres promotion fixture {name}"),
        })
        .expect("Postgres promotion fixture should parse")
}
