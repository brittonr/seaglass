const CONNECTOR_DIGEST_INPUT: &str = "connector-evidence-known-input";
const STALE_CONNECTOR_DIGEST_INPUT: &str = "connector-evidence-stale-input";
const FULL_WIDTH_BLAKE3_HEX_LENGTH: usize = 64;
const TRUNCATED_DIGEST_HEX_LENGTH: usize = 16;

// r[verify common-infrastructure.connector-evidence-blake3.scenario.inventory]
// r[verify common-infrastructure.connector-evidence-blake3.scenario.canonical-digest]
// r[verify common-infrastructure.connector-evidence-blake3.scenario.algorithm-label]
// r[verify common-infrastructure.connector-evidence-blake3.scenario.validation]
#[test]
fn connector_evidence_digest_is_full_width_deterministic_blake3() {
    let first = connector_evidence_digest(CONNECTOR_DIGEST_INPUT);
    let second = connector_evidence_digest(CONNECTOR_DIGEST_INPUT);

    assert_eq!(first, second);
    assert_eq!(first.algorithm, CONNECTOR_EVIDENCE_HASH_ALGORITHM);
    assert_eq!(first.domain, CONNECTOR_EVIDENCE_HASH_DOMAIN);
    assert_eq!(
        first.canonicalization,
        CONNECTOR_EVIDENCE_HASH_CANONICALIZATION
    );
    assert_eq!(first.digest.len(), FULL_WIDTH_BLAKE3_HEX_LENGTH);
    assert_eq!(
        verify_connector_evidence_digest(CONNECTOR_DIGEST_INPUT, &first),
        Ok(())
    );
}

// r[verify common-infrastructure.connector-evidence-blake3.scenario.validation]
#[test]
fn connector_evidence_digest_rejects_malformed_and_mismatched_facts() {
    let valid = connector_evidence_digest(CONNECTOR_DIGEST_INPUT);

    let mut wrong_algorithm = valid.clone();
    wrong_algorithm.algorithm = "sha256".to_string();
    assert!(matches!(
        verify_connector_evidence_digest(CONNECTOR_DIGEST_INPUT, &wrong_algorithm),
        Err(
            seaglass_content_identity::FingerprintVerificationError::InvalidMetadata(
                seaglass_content_identity::FingerprintMetadataError::UnsupportedAlgorithm { .. }
            )
        )
    ));

    let mut invalid_hex = valid.clone();
    assert!(invalid_hex.digest.pop().is_some());
    invalid_hex.digest.push('g');
    assert!(matches!(
        verify_connector_evidence_digest(CONNECTOR_DIGEST_INPUT, &invalid_hex),
        Err(
            seaglass_content_identity::FingerprintVerificationError::InvalidMetadata(
                seaglass_content_identity::FingerprintMetadataError::InvalidDigestHex { .. }
            )
        )
    ));

    let mut wrong_width = valid.clone();
    wrong_width.digest.push('0');
    assert!(matches!(
        verify_connector_evidence_digest(CONNECTOR_DIGEST_INPUT, &wrong_width),
        Err(
            seaglass_content_identity::FingerprintVerificationError::InvalidMetadata(
                seaglass_content_identity::FingerprintMetadataError::InvalidDigestLength { .. }
            )
        )
    ));

    let mut truncated = valid;
    truncated.digest.truncate(TRUNCATED_DIGEST_HEX_LENGTH);
    assert!(matches!(
        verify_connector_evidence_digest(CONNECTOR_DIGEST_INPUT, &truncated),
        Err(
            seaglass_content_identity::FingerprintVerificationError::InvalidMetadata(
                seaglass_content_identity::FingerprintMetadataError::InvalidDigestLength { .. }
            )
        )
    ));

    let stale = connector_evidence_digest(STALE_CONNECTOR_DIGEST_INPUT);
    assert_eq!(
        verify_connector_evidence_digest(CONNECTOR_DIGEST_INPUT, &stale),
        Err(seaglass_content_identity::FingerprintVerificationError::ContentMismatch)
    );

    let mut mismatched = connector_evidence_digest(CONNECTOR_DIGEST_INPUT);
    let replacement = if mismatched.digest.starts_with('0') {
        "1"
    } else {
        "0"
    };
    mismatched.digest.replace_range(..1, replacement);
    assert_eq!(
        verify_connector_evidence_digest(CONNECTOR_DIGEST_INPUT, &mismatched),
        Err(seaglass_content_identity::FingerprintVerificationError::ContentMismatch)
    );
}

// r[verify common-infrastructure.connector-evidence-blake3.scenario.no-process]
// r[verify common-infrastructure.connector-evidence-blake3.scenario.history]
#[test]
fn connector_evidence_hash_source_has_no_checksum_process() {
    let source = include_str!("../a/m00.rs");
    let digest_owner = source
        .split_once("pub fn connector_evidence_digest")
        .and_then(|(_, suffix)| suffix.split_once("pub fn connector_evidence_digest_hex"))
        .map(|(owner, _)| owner)
        .expect("connector digest owner must remain directly auditable");

    assert!(!source.contains("Command::new(\"sha256sum\")"));
    assert!(source.contains("fingerprint_canonical_bytes"));
    assert!(!digest_owner.contains("std::fs"));
    assert!(!digest_owner.contains("Command::"));
}

#[test]

fn http_url_secret_check_allows_plain_approved_http_url() {
    assert!(!has_http_url_secret_material(
        "http://127.0.0.1:18080/source.json"
    ));
    assert!(!has_http_url_secret_material(
        "https://example.invalid/source.json"
    ));
}

#[test]

fn http_url_secret_check_rejects_userinfo_and_secret_query() {
    assert!(has_http_url_secret_material(
        "https://user@example.invalid/source.json"
    ));
    assert!(has_http_url_secret_material(
        "https://example.invalid/source.json?token=redacted"
    ));
}

#[test]

fn readiness_state_accepts_separated_supported_state() {
    let state = readiness_state(
        S3_CONNECTOR_ID,
        ReadinessFlags {
            evidence_eligible: true,
            support_label: true,
            public_production_ready: false,
        },
    )
    .expect("separated supported connector state");

    assert!(state.evidence_eligible());
    assert!(state.support_label());
    assert!(!state.public_production_ready());
    assert_eq!(
        state.public_production_status(),
        PUBLIC_PRODUCTION_UNSUPPORTED_STATUS
    );
}

#[test]

fn readiness_state_rejects_public_production_collapse() {
    let error = readiness_state(
        S3_CONNECTOR_ID,
        ReadinessFlags {
            evidence_eligible: true,
            support_label: true,
            public_production_ready: true,
        },
    )
    .expect_err("collapsed public-production state");

    assert!(error.contains("must not mark public-production ready"));
}

#[test]

fn readiness_state_rejects_support_without_eligibility() {
    let error = readiness_state(
        S3_CONNECTOR_ID,
        ReadinessFlags {
            evidence_eligible: false,
            support_label: true,
            public_production_ready: false,
        },
    )
    .expect_err("support label without evidence eligibility");

    assert!(error.contains("requires evidence eligibility"));
}

#[test]

fn support_label_requires_transition_and_checker_acceptance() {
    let mut gate = serde_json::Map::new();
    gate.insert(
        "production_supported".to_string(),
        serde_json::Value::Bool(true),
    );
    gate.insert(
        "required_openspec".to_string(),
        serde_json::Value::String(S3_SUPPORT_TRANSITION_CHANGE.to_string()),
    );

    let accepted =
        SupportLabel::from_transition(S3_CONNECTOR_ID, &gate, Some(ACCEPTED_CHECKER_STATUS));
    let missing_checker = SupportLabel::from_transition(S3_CONNECTOR_ID, &gate, None);
    gate.insert(
        "required_openspec".to_string(),
        serde_json::Value::String("wrong-change".to_string()),
    );
    let wrong_transition =
        SupportLabel::from_transition(S3_CONNECTOR_ID, &gate, Some(ACCEPTED_CHECKER_STATUS));

    assert!(accepted.is_supported());
    assert!(!missing_checker.is_supported());
    assert!(!wrong_transition.is_supported());
}

#[test]

fn operator_guidance_names_all_state_next_actions() {
    let guidance = operator_guidance_json(HTTP_WEBHOOK_CONNECTOR_ID);
    let actions = guidance["status_next_actions"]
        .as_object()
        .expect("actions object");

    for field in [
        ACCEPTED_ACTION_KEY,
        DENIED_ACTION_KEY,
        MISSING_CAPABILITY_ACTION_KEY,
        UNSUPPORTED_ACTION_KEY,
        DEFAULT_OFF_LIVE_SMOKE_ACTION_KEY,
    ] {
        assert!(
            actions[field]
                .as_str()
                .is_some_and(|value| !value.is_empty()),
            "missing operator action {field}"
        );
    }
    assert!(guidance["schema_discovery"]["pre_external_state"]
        .as_bool()
        .unwrap_or(false));
    assert!(guidance["denial_boundary"]["fail_before_external_state"]
        .as_bool()
        .unwrap_or(false));
}

#[test]

fn operator_guidance_uses_hash_only_receipt_fields() {
    let guidance = operator_guidance_json(POSTGRES_CONNECTOR_ID);
    let fields = guidance["redacted_receipt_fields"]
        .as_array()
        .expect("receipt fields array");

    assert!(fields.iter().any(|field| field == "query_hash"));
    assert!(!fields.iter().any(|field| field == "raw_sql"));
}

fn valid_support_fixture() -> serde_json::Value {
    serde_json::json!({
        "schema_version": "connector-support-bundle/v1-set",
        "non_promoting": true,
        "freshness": {
            "policy": crate::connector_support_artifacts::SUPPORT_ARTIFACT_FRESHNESS_POLICY,
            "evidence_not_before": crate::connector_support_artifacts::SUPPORT_ARTIFACT_NOT_BEFORE,
            "production_promoting": false
        },
        "bundles": [
            support_bundle("s3-object-store", "inventory"),
            support_bundle("http-webhook", "source"),
            support_bundle("postgres-database", "sink")
        ]
    })
}

fn support_bundle(connector_id: &str, endpoint_mode: impl AsRef<str>) -> serde_json::Value {
    serde_json::json!({
        "schema_version": "connector-support-bundle/v1",
        "connector_id": connector_id,
        "provider_id": connector_id,
        "endpoint_mode": endpoint_mode.as_ref(),
        "run_class": "focused_provider_test",
        "error_class": "none",
        "captured_at": "2026-05-16T00:00:00Z",
        "retry": {
            "attempts": 1,
            "max_attempts": 1,
            "backoff_policy": "none",
            "timeout_ms": 1000
        },
        "counts": {
            "objects": 0,
            "rows": 0,
            "bytes": 0
        },
        "authority_hashes": {
            "endpoint_hash": "fixture"
        },
        "artifact_refs": ["docs/connector-support-artifacts.md"],
        "diagnostics": {
            "message_class": "fixture",
            "redaction": "hash_only",
            "operator_denial": "deny before external state access",
            "schema_discovery": "bounded schema guidance",
            "next_action": "inspect redacted hashes before retrying"
        },
        "production_supported": false
    })
}

fn valid_hardening_boundary_doc() -> String {
    "hardened external connectors remain non-promoting\n\
         hardening evidence does not change production support labels\n\
         support-label transition rules\n\
         eligible_for_promotion=true\n\
         connector-specific promotion checker acceptance\n\
         production_supported=true\n\
         separate reviewed support-label transition\n\
         s3, http/webhook, and postgres require separate promotion acceptance\n"
        .to_string()
}

#[test]

fn hardening_boundary_doc_accepts_nonpromotion_contract() {
    crate::connector_promotion_boundary_checks::validate_hardening_doc(
        &valid_hardening_boundary_doc(),
    )
    .expect("valid hardening non-promotion contract should pass");
}

#[test]

fn hardening_boundary_doc_rejects_premature_support_wording() {
    let doc = format!(
        "{}\nhardening evidence promotes support\n",
        valid_hardening_boundary_doc()
    );

    let error = crate::connector_promotion_boundary_checks::validate_hardening_doc(&doc)
        .expect_err("premature support wording should fail");

    assert!(error.contains("forbidden marker"));
}
