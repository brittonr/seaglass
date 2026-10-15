use super::*;

pub(super) fn postgres_sla(
    fixture: &serde_json::Value,
) -> std::result::Result<(), PostgresOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!POSTGRES_TRANSACTION_SLA_TEXT_FIELDS.is_empty());

    let transaction_sla = &fixture["transaction_sla_envelope"];
    if !postgres_sla_text_fields_present(transaction_sla) {
        return Err(claim::rejected_postgres("missing-transaction-sla"));
    }
    if !postgres_sla_write_modes_valid(transaction_sla) {
        return Err(claim::rejected_postgres("missing-transaction-sla"));
    }
    if !postgres_sla_limits_present(transaction_sla) {
        return Err(claim::rejected_postgres("missing-transaction-sla"));
    }
    if !postgres_sla_captured_at_fresh(transaction_sla) {
        return Err(claim::rejected_postgres("stale-target-scope"));
    }
    Ok(())
}

fn postgres_sla_text_fields_present(transaction_sla: &serde_json::Value) -> bool {
    POSTGRES_TRANSACTION_SLA_TEXT_FIELDS.iter().all(|field| {
        !transaction_sla
            .get(*field)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .is_empty()
    })
}

fn postgres_sla_write_modes_valid(transaction_sla: &serde_json::Value) -> bool {
    let write_modes = transaction_sla["approved_write_modes"].as_array();
    write_modes.is_some_and(|modes| {
        !modes.is_empty()
            && modes.iter().all(|mode| {
                POSTGRES_APPROVED_WRITE_MODES.contains(&mode.as_str().unwrap_or_default())
            })
    })
}

fn postgres_sla_limits_present(transaction_sla: &serde_json::Value) -> bool {
    POSTGRES_TRANSACTION_SLA_LIMIT_FIELDS
        .iter()
        .all(|limit| transaction_sla[*limit].as_u64().unwrap_or_default() != 0)
}

fn postgres_sla_captured_at_fresh(transaction_sla: &serde_json::Value) -> bool {
    transaction_sla["captured_at"].as_str().unwrap_or_default() >= POSTGRES_PROMOTION_NOT_BEFORE
}

pub(super) fn postgres_hashes(
    fixture: &serde_json::Value,
) -> std::result::Result<(), PostgresOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!POSTGRES_HASH_CONTRACT_KEYS.is_empty());

    for contract_key in POSTGRES_HASH_CONTRACT_KEYS {
        let contract = &fixture[*contract_key];
        if postgres_hash_drifted(contract) {
            return Err(claim::rejected_postgres("schema-source-sink-drift"));
        }
    }
    Ok(())
}

fn postgres_hash_drifted(contract: &serde_json::Value) -> bool {
    let expected_hash = contract["expected_hash"].as_str().unwrap_or_default();
    let observed_hash = contract["observed_hash"].as_str().unwrap_or_default();
    let captured_at = contract["captured_at"].as_str().unwrap_or_default();
    let has_missing_hash = expected_hash.is_empty() || observed_hash.is_empty();
    let has_hash_changed = expected_hash != observed_hash;
    let is_stale = captured_at < POSTGRES_PROMOTION_NOT_BEFORE;
    has_missing_hash || has_hash_changed || is_stale
}

pub(super) fn http_responses(fixture: &serde_json::Value) -> std::result::Result<(), HttpOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!HTTP_RESPONSE_REQUIRED_TEXT_FIELDS.is_empty());

    let contracts = fixture["response_contracts"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if contracts.is_empty() {
        return Err(claim::rejected_http("missing-response-contract"));
    }
    for contract in &contracts {
        validate_http_response(contract)?;
    }
    Ok(())
}

fn validate_http_response(contract: &serde_json::Value) -> std::result::Result<(), HttpOutcome> {
    debug_assert!(contract.is_object());
    debug_assert!(!HTTP_ALLOWED_PAGINATION_MODES.is_empty());

    validate_http_response_fields(contract)?;
    if http_response_drifted(contract) {
        return Err(claim::rejected_http("response-contract-drift"));
    }
    if http_response_stale(contract) {
        return Err(claim::rejected_http("stale-evidence"));
    }
    if !http_response_pagination_allowed(contract) {
        return Err(claim::rejected_http("unsupported-pagination-or-streaming"));
    }
    Ok(())
}

fn http_response_drifted(contract: &serde_json::Value) -> bool {
    let has_schema_drift = contract["schema_hash"].as_str().unwrap_or_default()
        != contract["observed_schema_hash"]
            .as_str()
            .unwrap_or_default();
    let has_metadata_drift = http_response_metadata_drifted(contract);
    has_schema_drift || has_metadata_drift || http_response_limits_drifted(contract)
}

fn http_response_metadata_drifted(contract: &serde_json::Value) -> bool {
    let has_envelope_drift = contract["envelope"].as_str().unwrap_or_default()
        != contract["observed_envelope"].as_str().unwrap_or_default();
    let has_content_type_drift = contract["content_type"].as_str().unwrap_or_default()
        != contract["observed_content_type"]
            .as_str()
            .unwrap_or_default();
    let has_pagination_drift = contract["pagination_mode"].as_str().unwrap_or_default()
        != contract["observed_pagination_mode"]
            .as_str()
            .unwrap_or_default();
    has_envelope_drift || has_content_type_drift || has_pagination_drift
}

fn http_response_limits_drifted(contract: &serde_json::Value) -> bool {
    let max_rows = contract["max_rows"].as_u64().unwrap_or_default();
    let observed_rows = contract["observed_rows"].as_u64().unwrap_or_default();
    let max_bytes = contract["max_shaped_bytes"].as_u64().unwrap_or_default();
    let observed_bytes = contract["observed_shaped_bytes"]
        .as_u64()
        .unwrap_or_default();
    if max_rows == 0 {
        return true;
    }
    if max_bytes == 0 {
        return true;
    }
    let has_rows_exceeded = observed_rows > max_rows;
    let has_bytes_exceeded = observed_bytes > max_bytes;
    has_rows_exceeded || has_bytes_exceeded
}

fn http_response_stale(contract: &serde_json::Value) -> bool {
    let captured_at = contract["captured_at"].as_str().unwrap_or_default();
    !captured_at.ends_with('Z') || captured_at < HTTP_WEBHOOK_PROMOTION_NOT_BEFORE
}

fn http_response_pagination_allowed(contract: &serde_json::Value) -> bool {
    HTTP_ALLOWED_PAGINATION_MODES
        .contains(&contract["pagination_mode"].as_str().unwrap_or_default())
}

fn validate_http_response_fields(
    contract: &serde_json::Value,
) -> std::result::Result<(), HttpOutcome> {
    debug_assert!(contract.is_object());
    debug_assert!(!HTTP_RESPONSE_REQUIRED_TEXT_FIELDS.is_empty());

    for field in HTTP_RESPONSE_REQUIRED_TEXT_FIELDS {
        if missing_text_field(contract, field) {
            return Err(claim::rejected_http("missing-response-contract"));
        }
    }
    Ok(())
}

fn missing_text_field(value: &serde_json::Value, field: &str) -> bool {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .is_empty()
}

pub(super) fn families<O: Clone>(
    fixture: &serde_json::Value,
    policy: ArtifactFamilyPolicy<'_, O>,
) -> std::result::Result<(), O> {
    let ArtifactFamilyPolicy {
        required_families,
        not_before,
        accepted_class,
        stale_outcome,
        missing_outcome,
    } = policy;
    debug_assert!(!required_families.is_empty());
    debug_assert!(!accepted_class.is_empty());

    let Some(artifacts) = fixture["required_artifacts"].as_object() else {
        return Err(missing_outcome);
    };
    for family in required_families {
        let Some(artifact) = artifacts.get(*family) else {
            return Err(missing_outcome.clone());
        };
        if artifact["family_id"] != *family {
            return Err(missing_outcome.clone());
        }
        let captured_at = artifact["captured_at"].as_str().unwrap_or_default();
        if !captured_at.ends_with('Z') || captured_at < not_before {
            return Err(stale_outcome.clone());
        }
        if artifact["status"] != accepted_class {
            return Err(missing_outcome.clone());
        }
    }
    Ok(())
}
