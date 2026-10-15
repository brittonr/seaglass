use super::*;

pub fn validate_s3_capture_receipt(receipt: &serde_json::Value) -> Result<()> {
    debug_assert!(receipt.is_object());
    debug_assert!(!S3_CAPTURE_RECEIPT_SCHEMA.is_empty());

    if receipt["schema_version"] != S3_CAPTURE_RECEIPT_SCHEMA {
        return fail("bad S3 capture receipt schema");
    }
    if receipt["connector_id"] != "s3-object-store" {
        return fail("bad S3 capture receipt connector id");
    }
    if !s3_safe_serialized(receipt) {
        return fail("S3 capture receipt contains raw authority or namespace material");
    }
    for key in [
        "capture_id",
        "target",
        "policy",
        "families",
        "redacted_identities",
        "diagnostics",
        "state",
    ] {
        if receipt.get(key).is_none() {
            return fail(format!("S3 capture receipt missing field: {key}"));
        }
    }
    let state = require_object(receipt, "state")?;
    if optional_false(state, "production_supported")
        || optional_false(state, "eligible_for_promotion")
        || !state
            .get("non_promoting")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
    {
        return fail("S3 capture receipt must remain non-promoting");
    }
    let families = require_object(receipt, "families")?;
    if families.is_empty() {
        return fail("S3 capture receipt must include at least one evidence family");
    }
    for (family_id, family) in families {
        if !S3_REQUIRED_ARTIFACT_FAMILIES.contains(&family_id.as_str()) {
            return fail(format!(
                "S3 capture receipt unsupported family: {family_id}"
            ));
        }
        if family["family_id"] != *family_id {
            return fail(format!(
                "S3 capture receipt family id mismatch: {family_id}"
            ));
        }
        if family.get("redacted_identity_refs").is_none() {
            return fail(format!(
                "S3 capture receipt family missing redacted identity refs: {family_id}"
            ));
        }
    }
    Ok(())
}

pub fn s3_capture_plan_json(plan: &S3CapturePlan) -> serde_json::Value {
    match plan {
        S3CapturePlan::Denied {
            client_effects_allowed,
            reasons,
        } => serde_json::json!({
            "schema_version": "s3-production-evidence-capture-plan/v1",
            "connector_id": "s3-object-store",
            "status": "denied",
            "client_effects_allowed": client_effects_allowed,
            "reasons": reasons,
            "receipt_written": false
        }),
        S3CapturePlan::Approved {
            client_effects_allowed,
            allowed_families,
            max_objects,
            max_bytes,
        } => serde_json::json!({
            "schema_version": "s3-production-evidence-capture-plan/v1",
            "connector_id": "s3-object-store",
            "status": "approved",
            "client_effects_allowed": client_effects_allowed,
            "allowed_families": allowed_families,
            "max_objects": max_objects,
            "max_bytes": max_bytes,
            "receipt_written": false,
            "receipt_emitted": true,
            "capture_execution": "synthetic-fixture-output"
        }),
    }
}

pub fn synthetic_s3_capture_receipt(plan: &S3CapturePlan) -> Result<serde_json::Value> {
    debug_assert!(!S3_CAPTURE_RECEIPT_SCHEMA.is_empty());
    debug_assert!(!S3_REQUIRED_ARTIFACT_FAMILIES.is_empty());

    let S3CapturePlan::Approved {
        allowed_families,
        max_objects,
        max_bytes,
        ..
    } = plan
    else {
        return fail("synthetic S3 capture output requires an approved plan");
    };

    let mut families = serde_json::Map::new();
    for family_id in allowed_families {
        families.insert(
            family_id.clone(),
            serde_json::json!({
                "family_id": family_id,
                "status": "captured-redacted-synthetic",
                "receipt_paths": [format!("docs/fixtures/s3-production-evidence-capture/{family_id}.synthetic-redacted.json")],
                "blockers": ["requires-production-promotion-checker-assembly"],
                "owner": "connector-readiness",
                "captured_at": "2026-05-17T00:00:00Z",
                "counts": {"objects": 2, "bytes": 1024},
                "redacted_identity_refs": ["bucket_hash", "prefix_hash", "run_hash"]
            }),
        );
    }

    Ok(serde_json::json!({
        "schema_version": S3_CAPTURE_RECEIPT_SCHEMA,
        "connector_id": "s3-object-store",
        "capture_id": "capture-redacted-synthetic-fixture",
        "target": {
            "revision": "s3-promotion-fixture-revision-redacted",
            "environment": "synthetic-non-production-fixture",
            "owner": "connector-readiness",
            "captured_at": "2026-05-17T00:00:00Z"
        },
        "policy": {
            "policy_id": "policy-redacted-synthetic-fixture",
            "approval_id": "approval-redacted-synthetic-fixture",
            "policy_hash": "hash:b3:policy-redacted-synthetic-fixture",
            "approved_prefix_scope": "bounded-fixture-prefix",
            "max_objects": max_objects,
            "max_bytes": max_bytes
        },
        "families": serde_json::Value::Object(families),
        "redacted_identities": {
            "endpoint_hash": "hash:b3:endpoint-redacted-synthetic-fixture",
            "bucket_hash": "hash:b3:bucket-redacted-synthetic-fixture",
            "prefix_hash": "hash:b3:prefix-redacted-synthetic-fixture",
            "credential_ref_hash": "hash:b3:credential-ref-redacted-synthetic-fixture",
            "schema_hash": "hash:b3:schema-redacted-synthetic-fixture",
            "run_hash": "hash:b3:run-redacted-synthetic-fixture"
        },
        "diagnostics": {
            "reason_codes": ["synthetic-fixture-output", "non-promoting-capture-only"],
            "redaction": "hash-only",
            "client_effects": "none"
        },
        "state": {
            "production_supported": false,
            "eligible_for_promotion": false,
            "non_promoting": true,
            "reason": "capture receipt is not production-promotion evidence until the S3 promotion checker accepts a complete assembled receipt"
        }
    }))
}

pub fn read_s3_capture_policy_from_env() -> Result<Option<serde_json::Value>> {
    let Ok(path) = std::env::var("SEAGLASS_S3_PRODUCTION_EVIDENCE_CAPTURE_POLICY") else {
        return Ok(None);
    };
    if path.is_empty() {
        return Ok(None);
    }
    let body = read(path)?;
    serde_json::from_str(&body).map(Some).map_err(|error| {
        format!("SEAGLASS_S3_PRODUCTION_EVIDENCE_CAPTURE_POLICY is not valid JSON: {error}")
    })
}

pub fn check_s3_production_evidence_capture(args: &[String]) -> Result<()> {
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));
    debug_assert!(!S3_CAPTURE_POLICY_SCHEMA.is_empty());

    if args.first().map(String::as_str) == Some("--self-test") {
        return run_s3_capture_self_test();
    }

    let (explicit_opt_in, policy) = s3_capture_request_from_args(args)?;
    let plan = plan_s3_production_evidence_capture(explicit_opt_in, policy.as_ref())?;
    let output = s3_capture_output_json(&plan)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&output).map_err(|e| e.to_string())?
    );
    Ok(())
}

pub fn run_s3_capture_self_test() -> Result<()> {
    debug_assert!(!S3_CAPTURE_RECEIPT_SCHEMA.is_empty());

    let plan = plan_s3_production_evidence_capture(false, None)?;
    if !matches!(
        plan,
        S3CapturePlan::Denied {
            client_effects_allowed: false,
            ..
        }
    ) {
        return fail("S3 capture self-test expected denied default-off plan");
    }
    validate_s3_capture_receipt(&serde_json::json!({
        "schema_version": S3_CAPTURE_RECEIPT_SCHEMA,
        "connector_id": "s3-object-store",
        "capture_id": "self-test-capture-redacted",
        "target": {"revision": "self-test-redacted"},
        "policy": {"policy_hash": "hash:b3:self-test-policy"},
        "families": {
            "receipt-redaction": {
                "family_id": "receipt-redaction",
                "redacted_identity_refs": ["run_hash"]
            }
        },
        "redacted_identities": {"run_hash": "hash:b3:self-test-run"},
        "diagnostics": {"redaction": "hash-only"},
        "state": {
            "production_supported": false,
            "eligible_for_promotion": false,
            "non_promoting": true
        }
    }))?;
    println!("s3 production evidence capture self-test passed");
    Ok(())
}

pub fn s3_capture_request_from_args(args: &[String]) -> Result<(bool, Option<serde_json::Value>)> {
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));

    let should_emit_synthetic_fixture_output =
        args.first().map(String::as_str) == Some("--synthetic-fixture-output");
    if should_emit_synthetic_fixture_output {
        let body =
            read(repo_root().join(
                "docs/fixtures/s3-production-evidence-capture/policy.synthetic-redacted.json",
            ))?;
        let policy: serde_json::Value = serde_json::from_str(&body).map_err(|error| {
            format!("synthetic S3 capture policy fixture is not valid JSON: {error}")
        })?;
        return Ok((true, Some(policy)));
    }
    Ok((
        std::env::var("SEAGLASS_S3_PRODUCTION_EVIDENCE_CAPTURE")
            .map(|value| value == "1")
            .unwrap_or(false),
        read_s3_capture_policy_from_env()?,
    ))
}

pub fn s3_capture_output_json(plan: &S3CapturePlan) -> Result<serde_json::Value> {
    match plan {
        S3CapturePlan::Denied { .. } => Ok(s3_capture_plan_json(plan)),
        S3CapturePlan::Approved { .. } => {
            let receipt = synthetic_s3_capture_receipt(plan)?;
            validate_s3_capture_receipt(&receipt)?;
            Ok(serde_json::json!({
                "plan": s3_capture_plan_json(plan),
                "receipt": receipt
            }))
        }
    }
}
