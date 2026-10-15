#[test]

fn readiness_summary_json_rejects_http_webhook_support_without_gate() {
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
                    "checker_status": "failed-closed",
                    "evidence_class": "missing-response-contract",
                    "source_fixture": "docs/fixtures/http-webhook-production-promotion-evidence.json"
                }
            }
        }]
    });

    let error = validate_readiness_summary_json(&summary)
        .expect_err("HTTP/webhook support still requires accepted promotion evidence");

    assert!(error.contains("before production_supported can be true"));
}

#[test]

fn postgres_promotion_readiness_marks_checker_accepted_fixture_eligible() {
    let readiness = postgres_promotion_readiness_from_fixture(&postgres_promotion_fixture(
        "complete.synthetic-redacted.json",
    ))
    .expect("readiness should derive from checker");

    assert_eq!(readiness.checker_status, "accepted");
    assert!(!readiness.production_supported);
    assert!(readiness.eligible_for_promotion);
    assert!(readiness.blocker_summary.contains("gate passed"));
}

#[test]

fn readiness_summary_json_requires_postgres_gate_source() {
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
        .expect("summary with derived Postgres gate source should pass");
}

#[test]

fn readiness_summary_json_accepts_postgres_support_after_gate() {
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
        .expect("Postgres support transition may claim support after checker acceptance");
}

#[test]

fn readiness_summary_json_rejects_postgres_support_without_gate() {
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
            "production_supported": true,
            "promotion": {
                "eligible_for_promotion": true,
                "postgres_promotion_gate": {
                    "checker_status": "failed-closed",
                    "evidence_class": "missing-transaction-sla",
                    "source_fixture": "docs/fixtures/postgres-database-production-promotion-evidence.json"
                }
            }
        }]
    });

    let error = validate_readiness_summary_json(&summary)
        .expect_err("Postgres support still requires accepted promotion evidence");

    assert!(error.contains("before production_supported can be true"));
}

#[test]

fn support_artifacts_accept_current_non_promoting_fixture() {
    crate::connector_support_artifacts::validate(&valid_support_fixture())
        .expect("current non-promoting fixture should pass");
}

#[test]

fn support_artifacts_reject_missing_freshness_policy() {
    let mut fixture = valid_support_fixture();
    fixture.as_object_mut().unwrap().remove("freshness");

    let error = crate::connector_support_artifacts::validate(&fixture)
        .expect_err("freshness metadata is required");

    assert!(error.contains("missing object freshness"));
}

#[test]

fn support_artifacts_reject_stale_bundle_timestamp() {
    let mut fixture = valid_support_fixture();
    fixture["bundles"][0]["captured_at"] = serde_json::json!("2026-05-15T23:59:59Z");

    let error = crate::connector_support_artifacts::validate(&fixture)
        .expect_err("stale support evidence should be rejected");

    assert!(error.contains("is stale"));
    assert!(error.contains(crate::connector_support_artifacts::SUPPORT_ARTIFACT_NOT_BEFORE));
}

#[test]

fn support_artifacts_reject_non_utc_timestamps() {
    let mut fixture = valid_support_fixture();
    fixture["bundles"][0]["captured_at"] = serde_json::json!("2026-05-16T00:00:00+01:00");

    let error = crate::connector_support_artifacts::validate(&fixture)
        .expect_err("non-UTC support evidence should be rejected");

    assert!(error.contains("UTC Z suffix"));
}
