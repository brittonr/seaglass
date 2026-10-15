#[test]

fn hardening_boundary_doc_rejects_missing_transition_marker() {
    let doc = valid_hardening_boundary_doc().replace("support-label transition rules", "");

    let error = crate::connector_promotion_boundary_checks::validate_hardening_doc(&doc)
        .expect_err("missing transition marker should fail");

    assert!(error.contains("missing hardening non-promotion boundary marker"));
}

fn s3_fixture(path: &str) -> serde_json::Value {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let body = match path {
        "production-evidence-skeleton.json" => {
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../docs/fixtures/s3-production-promotion-evidence.json"
            ))
        }
        "complete-synthetic-redacted.json" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/fixtures/s3-production-promotion-corpus/complete-synthetic-redacted.json"
        )),
        "negative-missing-family.json" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/fixtures/s3-production-promotion-corpus/negative-missing-family.json"
        )),
        "negative-premature-support-fields.json" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/fixtures/s3-production-promotion-corpus/negative-premature-support-fields.json"
        )),
        "negative-raw-namespace-object-sentinel.json" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/fixtures/s3-production-promotion-corpus/negative-raw-namespace-object-sentinel.json"
        )),
        "negative-raw-secret-sentinel.json" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/fixtures/s3-production-promotion-corpus/negative-raw-secret-sentinel.json"
        )),
        "negative-stale-evidence.json" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/fixtures/s3-production-promotion-corpus/negative-stale-evidence.json"
        )),
        "negative-unsupported-adjacent-capability.json" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/fixtures/s3-production-promotion-corpus/negative-unsupported-adjacent-capability.json"
        )),
        "negative-wrong-target.json" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/fixtures/s3-production-promotion-corpus/negative-wrong-target.json"
        )),
        _ => panic!("unknown S3 fixture {path}"),
    };
    serde_json::from_str(body).expect("fixture JSON should parse")
}

fn s3_capture_fixture(path: &str) -> serde_json::Value {
    let body = match path {
        "policy.synthetic-redacted.json" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/fixtures/s3-production-evidence-capture/policy.synthetic-redacted.json"
        )),
        "receipt.synthetic-redacted.json" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/fixtures/s3-production-evidence-capture/receipt.synthetic-redacted.json"
        )),
        _ => panic!("unknown S3 capture fixture {path}"),
    };
    serde_json::from_str(body).expect("capture fixture JSON should parse")
}

fn valid_s3_capture_policy() -> serde_json::Value {
    serde_json::json!({
        "policy_version": S3_CAPTURE_POLICY_SCHEMA,
        "connector_id": "s3-object-store",
        "target": {
            "revision": "s3-promotion-fixture-revision-redacted",
            "environment": "synthetic-non-production-fixture",
            "owner": "connector-readiness"
        },
        "authority": {
            "credential_ref_id": "credential-ref-redacted",
            "endpoint_class": "s3-compatible-fixture",
            "region_label": "region-redacted"
        },
        "namespace_policy": {
            "bucket_identity_hash": "hash:b3:bucket-redacted",
            "prefix_identity_hash": "hash:b3:prefix-redacted",
            "approved_prefix_scope": "bounded-fixture-prefix",
            "allow_root_scan": false,
            "allow_unrestricted_listing": false,
            "allow_arbitrary_prefixes": false,
            "allow_object_payload_capture": false
        },
        "capture_bounds": {
            "max_objects": 8,
            "max_bytes": 4096,
            "timeout_seconds": 30,
            "retry_attempts": 1,
            "allowed_families": ["schema-discovery", "receipt-redaction"]
        },
        "redaction_policy": {
            "hash_algorithm": "blake3",
            "forbidden_raw_field_classes": ["credential", "endpoint", "bucket", "prefix", "object-key", "payload"]
        },
        "approvals": {
            "host_approval_id": "approval-redacted",
            "approver": "operator-redacted",
            "approved_at": "2026-05-17T00:00:00Z"
        }
    })
}

fn valid_s3_capture_receipt() -> serde_json::Value {
    serde_json::json!({
        "schema_version": S3_CAPTURE_RECEIPT_SCHEMA,
        "connector_id": "s3-object-store",
        "capture_id": "capture-redacted-fixture",
        "target": {
            "revision": "s3-promotion-fixture-revision-redacted",
            "environment": "synthetic-non-production-fixture",
            "owner": "connector-readiness",
            "captured_at": "2026-05-17T00:00:00Z"
        },
        "policy": {
            "policy_id": "policy-redacted",
            "approval_id": "approval-redacted",
            "policy_hash": "hash:b3:policy-redacted",
            "approved_prefix_scope": "bounded-fixture-prefix",
            "max_objects": 8,
            "max_bytes": 4096
        },
        "families": {
            "schema-discovery": {
                "family_id": "schema-discovery",
                "status": "captured-redacted",
                "receipt_paths": ["docs/fixtures/s3-production-capture/schema-discovery-redacted.json"],
                "blockers": ["requires-promotion-checker-assembly"],
                "owner": "connector-readiness",
                "captured_at": "2026-05-17T00:00:00Z",
                "counts": {"objects": 2, "bytes": 1024},
                "redacted_identity_refs": ["bucket_hash", "prefix_hash", "schema_hash"]
            }
        },
        "redacted_identities": {
            "bucket_hash": "hash:b3:bucket-redacted",
            "prefix_hash": "hash:b3:prefix-redacted",
            "schema_hash": "hash:b3:schema-redacted",
            "credential_ref_hash": "hash:b3:credential-redacted"
        },
        "diagnostics": {
            "reason_codes": ["synthetic-fixture"],
            "redaction": "hash-only"
        },
        "state": {
            "production_supported": false,
            "eligible_for_promotion": false,
            "non_promoting": true
        }
    })
}

fn denied_reasons(plan: S3CapturePlan) -> Vec<&'static str> {
    let S3CapturePlan::Denied {
        client_effects_allowed,
        reasons,
    } = plan
    else {
        panic!("expected denied S3 capture plan");
    };
    assert!(!client_effects_allowed);
    reasons
}

#[test]

fn s3_capture_policy_denies_missing_opt_in_before_client_effects() {
    let plan = plan_s3_production_evidence_capture(false, Some(&valid_s3_capture_policy()))
        .expect("planning should be deterministic");

    assert_eq!(
        plan,
        S3CapturePlan::Denied {
            client_effects_allowed: false,
            reasons: vec!["missing-explicit-opt-in"]
        }
    );
}

#[test]

fn s3_capture_policy_approves_bounded_redacted_policy() {
    let plan = plan_s3_production_evidence_capture(true, Some(&valid_s3_capture_policy()))
        .expect("planning should be deterministic");

    assert_eq!(
        plan,
        S3CapturePlan::Approved {
            client_effects_allowed: true,
            allowed_families: vec![
                "schema-discovery".to_owned(),
                "receipt-redaction".to_owned()
            ],
            max_objects: 8,
            max_bytes: 4096
        }
    );
}

#[test]

fn s3_capture_policy_denies_raw_or_broad_policy() {
    let mut policy = valid_s3_capture_policy();
    policy["namespace_policy"]["allow_root_scan"] = serde_json::json!(true);
    policy["namespace_policy"]["bucket_identity_hash"] =
        serde_json::json!("s3://raw-bucket-do-not-use");

    let plan = plan_s3_production_evidence_capture(true, Some(&policy))
        .expect("planning should be deterministic");

    let S3CapturePlan::Denied {
        reasons,
        client_effects_allowed,
    } = plan
    else {
        panic!("raw broad policy should be denied");
    };
    assert!(!client_effects_allowed);
    assert!(reasons.contains(&"raw-authority-or-namespace-material"));
    assert!(reasons.contains(&"unsupported-broad-scan"));
}
