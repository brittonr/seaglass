use super::*;

pub(super) fn assemble(input: &serde_json::Value) -> Result<serde_json::Value> {
    debug_assert!(input.is_object());
    debug_assert!(!ASSEMBLER_INPUT_SCHEMA.is_empty());

    let connector_id = families::validate_input(input)?;
    let target = obj(input, "target")?;
    let captured_at = target
        .get("captured_at")
        .cloned()
        .unwrap_or_else(|| serde_json::json!(CONNECTOR_PROMOTION_NOT_BEFORE));
    let state = serde_json::json!({
        "production_supported": false,
        "eligible_for_promotion": true,
        "non_promoting": false
    });
    match connector_id {
        S3_CONNECTOR_ID => assemble_s3(input, target, &captured_at, state),
        HTTP_WEBHOOK_CONNECTOR_ID => assemble_http_webhook(input, target, &captured_at, state),
        POSTGRES_CONNECTOR_ID => assemble_postgres(input, &captured_at, state),
        _ => fail("unknown connector adapter"),
    }
}

fn assemble_s3(
    input: &serde_json::Value,
    target: &serde_json::Map<String, serde_json::Value>,
    captured_at: &serde_json::Value,
    state: serde_json::Value,
) -> Result<serde_json::Value> {
    Ok(serde_json::json!({
        "schema_version": families::schema_for(S3_CONNECTOR_ID)?,
        "connector_id": S3_CONNECTOR_ID,
        "required_openspec": "promote-s3-object-store-to-production",
        "target": {
            "revision": families::target_revision(S3_CONNECTOR_ID)?,
            "environment": families::target_environment(S3_CONNECTOR_ID)?,
            "owner": target.get("owner").cloned().unwrap_or_else(|| serde_json::json!(DEFAULT_OWNER)),
            "captured_at": captured_at
        },
        "state": state,
        "production_supported": false,
        "eligible_for_promotion": true,
        "non_promoting": false,
        "expected_result": {"class": S3_PROMOTION_ACCEPTED_CLASS, "outcome": "accepted"},
        "required_artifacts": families::s3_artifacts(input)?,
        "assembler": {"schema_version": ASSEMBLER_INPUT_SCHEMA, "source_class": input["source_class"], "promotion_signal": "checker-result-only"}
    }))
}

fn assemble_http_webhook(
    input: &serde_json::Value,
    target: &serde_json::Map<String, serde_json::Value>,
    captured_at: &serde_json::Value,
    state: serde_json::Value,
) -> Result<serde_json::Value> {
    Ok(serde_json::json!({
        "schema_version": families::schema_for(HTTP_WEBHOOK_CONNECTOR_ID)?,
        "connector_id": HTTP_WEBHOOK_CONNECTOR_ID,
        "fixture_id": "assembled.synthetic-redacted",
        "expected_result": {"class": HTTP_WEBHOOK_PROMOTION_ACCEPTED_CLASS, "outcome": "accepted"},
        "target": {
            "revision": families::target_revision(HTTP_WEBHOOK_CONNECTOR_ID)?,
            "environment": families::target_environment(HTTP_WEBHOOK_CONNECTOR_ID)?,
            "captured_at": captured_at,
            "environment_id_hash": "hash:b3:http-env-redacted",
            "release_policy_id": target.get("release_policy_id").cloned().unwrap_or_else(|| serde_json::json!("http-webhook-release-policy-redacted"))
        },
        "state": state,
        "production_supported": false,
        "eligible_for_promotion": true,
        "non_promoting": false,
        "authority_policy": {
            "allow_arbitrary_url": false,
            "allow_broad_internet_egress": false,
            "allow_public_inbound_webhook_server": false,
            "allow_scraping": false,
            "credential_ref_hash": "hash:b3:credential-redacted",
            "network_policy_hash": "hash:b3:network-redacted",
            "request_template_hash": "hash:b3:template-redacted"
        },
        "receipts": {
            "negative_fail_closed": "hash:b3:negative-redacted",
            "source_read": "hash:b3:source-receipt-redacted",
            "webhook_delivery": "hash:b3:delivery-receipt-redacted"
        },
        "required_artifacts": families::http_artifacts(input)?,
        "response_contracts": [{
            "captured_at": captured_at,
            "content_type": "application/json",
            "contract_id": "customers-contract-v1",
            "drift_policy": "fail_closed_redacted_receipt",
            "endpoint_id": "internal-api",
            "envelope": "json_array",
            "max_rows": HTTP_RESPONSE_MAX_ROWS,
            "max_shaped_bytes": HTTP_RESPONSE_MAX_SHAPED_BYTES,
            "observed_content_type": "application/json",
            "observed_envelope": "json_array",
            "observed_pagination_mode": "none",
            "observed_rows": HTTP_RESPONSE_OBSERVED_ROWS,
            "observed_schema_hash": "hash:b3:customer-schema-redacted",
            "observed_shaped_bytes": HTTP_RESPONSE_OBSERVED_SHAPED_BYTES,
            "observed_status_class": "2xx",
            "owner": DEFAULT_OWNER,
            "pagination_mode": "none",
            "response_shape_id": "customers-json-v1",
            "schema_hash": "hash:b3:customer-schema-redacted",
            "status_policy": "2xx",
            "template_id": "customers-export"
        }],
        "unsupported_boundaries": ["arbitrary-url-denied", "broad-egress-denied", "public-inbound-webhook-server-denied", "exactly-once-denied"],
        "assembler": {"schema_version": ASSEMBLER_INPUT_SCHEMA, "source_class": input["source_class"], "promotion_signal": "checker-result-only"}
    }))
}

fn assemble_postgres(
    input: &serde_json::Value,
    captured_at: &serde_json::Value,
    state: serde_json::Value,
) -> Result<serde_json::Value> {
    Ok(serde_json::json!({
        "schema_version": families::schema_for(POSTGRES_CONNECTOR_ID)?,
        "connector_id": POSTGRES_CONNECTOR_ID,
        "fixture_id": "assembled.synthetic-redacted",
        "expected_result": {"class": POSTGRES_PROMOTION_ACCEPTED_CLASS, "outcome": "accepted"},
        "target": {"revision": families::target_revision(POSTGRES_CONNECTOR_ID)?, "environment": families::target_environment(POSTGRES_CONNECTOR_ID)?},
        "state": state,
        "production_supported": false,
        "eligible_for_promotion": true,
        "non_promoting": false,
        "authority_policy": {
            "allow_arbitrary_sql": false,
            "allow_broad_catalog_scans": false,
            "allow_cdc_logical_replication": false,
            "allow_ddl_dcl_admin": false,
            "allow_default_live_network": false
        },
        "required_artifacts": families::postgres_artifacts(input)?,
        "transaction_sla_envelope": {
            "approved_write_modes": ["append", "overwrite", "upsert"],
            "captured_at": captured_at,
            "conflict_policy": "bounded-conflict-policy-hash",
            "freshness_policy": "current-redacted-synthetic-fixture",
            "idempotency_policy": "idempotency-policy-hash",
            "max_bytes": POSTGRES_MAX_BYTES,
            "max_rows": POSTGRES_MAX_ROWS,
            "owner": DEFAULT_OWNER,
            "retry_backoff_policy": "retry-backoff-policy-hash",
            "rollback_policy": "rollback-policy-hash",
            "schema_hash_policy": "schema-hash-required",
            "slo_sla_metadata_hash": "slo-sla-hash-redacted",
            "timeout_policy": "timeout-policy-hash",
            "transaction_mode": "single_transaction"
        },
        "schema_discovery_contract": {"captured_at": captured_at, "expected_hash": "schema-contract-hash", "observed_hash": "schema-contract-hash"},
        "source_incrementality_contract": {"captured_at": captured_at, "expected_hash": "source-incrementality-hash", "observed_hash": "source-incrementality-hash"},
        "sink_write_transaction_contract": {"captured_at": captured_at, "expected_hash": "sink-transaction-hash", "observed_hash": "sink-transaction-hash"},
        "assembler": {"schema_version": ASSEMBLER_INPUT_SCHEMA, "source_class": input["source_class"], "promotion_signal": "checker-result-only"}
    }))
}
