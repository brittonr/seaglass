#[test]

fn postgres_promotion_checker_accepts_complete_redacted_fixture() {
    assert_eq!(
        validate_postgres_promotion_fixture(&postgres_promotion_fixture(
            "complete.synthetic-redacted.json"
        ))
        .expect("checker should run"),
        PostgresPromotionFixtureOutcome::Accepted
    );
    validate_postgres_promotion_fixture_expectation(&postgres_promotion_fixture(
        "complete.synthetic-redacted.json",
    ))
    .expect("complete fixture should match expectation");
}

#[test]

fn postgres_promotion_checker_rejects_negative_fixture_classes() {
    for (name, class) in [
        ("missing-transaction-sla.json", "missing-transaction-sla"),
        ("stale-target-scope.json", "stale-target-scope"),
        ("schema-source-sink-drift.json", "schema-source-sink-drift"),
        ("raw-authority-material.json", "raw-authority-material"),
        (
            "unsupported-cdc-logical-replication.json",
            "unsupported-cdc-logical-replication",
        ),
        ("arbitrary-sql.json", "arbitrary-sql"),
        ("broad-catalog-scan.json", "broad-catalog-scan"),
        ("premature-support-fields.json", "premature-support-fields"),
    ] {
        assert_eq!(
            validate_postgres_promotion_fixture(&postgres_promotion_fixture(name))
                .expect("checker should run"),
            PostgresPromotionFixtureOutcome::Rejected { class },
            "{name}"
        );
        validate_postgres_promotion_fixture_expectation(&postgres_promotion_fixture(name))
            .expect("negative fixture should match expectation");
    }
}

fn http_webhook_promotion_fixture(name: &str) -> serde_json::Value {
    serde_json::from_str(match name {
            "complete.synthetic-redacted.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/http-webhook-production-promotion-corpus/complete.synthetic-redacted.json")),
            "missing-response-contract.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/http-webhook-production-promotion-corpus/missing-response-contract.json")),
            "response-contract-drift.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/http-webhook-production-promotion-corpus/response-contract-drift.json")),
            "raw-authority-material.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/http-webhook-production-promotion-corpus/raw-authority-material.json")),
            "unsupported-surface-claim.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/http-webhook-production-promotion-corpus/unsupported-surface-claim.json")),
            "unsupported-pagination-or-streaming.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/http-webhook-production-promotion-corpus/unsupported-pagination-or-streaming.json")),
            "premature-support-fields.json" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/fixtures/http-webhook-production-promotion-corpus/premature-support-fields.json")),
            _ => panic!("unknown HTTP/webhook promotion fixture {name}"),
        })
        .expect("HTTP/webhook promotion fixture should parse")
}

#[test]

fn http_webhook_promotion_checker_accepts_complete_redacted_fixture() {
    assert_eq!(
        validate_http_webhook_promotion_fixture(&http_webhook_promotion_fixture(
            "complete.synthetic-redacted.json"
        ))
        .expect("checker should run"),
        HttpWebhookPromotionFixtureOutcome::Accepted
    );
}

#[test]

fn http_webhook_promotion_checker_rejects_negative_fixture_classes() {
    for (name, class) in [
        (
            "missing-response-contract.json",
            "missing-response-contract",
        ),
        ("response-contract-drift.json", "response-contract-drift"),
        ("raw-authority-material.json", "raw-authority-material"),
        (
            "unsupported-surface-claim.json",
            "unsupported-surface-claim",
        ),
        (
            "unsupported-pagination-or-streaming.json",
            "unsupported-pagination-or-streaming",
        ),
        ("premature-support-fields.json", "premature-support-fields"),
    ] {
        assert_eq!(
            validate_http_webhook_promotion_fixture(&http_webhook_promotion_fixture(name))
                .expect("checker should run"),
            HttpWebhookPromotionFixtureOutcome::Rejected { class },
            "{name}"
        );
    }
}

#[test]

fn http_webhook_promotion_readiness_marks_checker_accepted_fixture_eligible() {
    let readiness = http_webhook_promotion_readiness_from_fixture(&http_webhook_promotion_fixture(
        "complete.synthetic-redacted.json",
    ))
    .expect("readiness should derive from checker");

    assert_eq!(readiness.checker_status, "accepted");
    assert!(!readiness.production_supported);
    assert!(readiness.eligible_for_promotion);
    assert!(readiness.blocker_summary.contains("gate passed"));
}

#[test]

fn readiness_summary_json_requires_http_webhook_gate_source() {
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
        .expect("summary with derived HTTP/webhook gate source should pass");
}

#[test]

fn readiness_summary_json_accepts_http_webhook_support_after_gate() {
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
            "production_supported": true,
            "promotion": {
                "eligible_for_promotion": true,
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
        .expect("HTTP/webhook support transition may claim support after checker acceptance");
}
