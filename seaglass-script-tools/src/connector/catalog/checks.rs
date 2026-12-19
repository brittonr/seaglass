// r[verify plugin-system.http-webhook-production-support-transition.atomic-labels]
// r[verify plugin-system.http-webhook-production-support-transition.bounded-authority]
// r[verify plugin-system.postgres-production-support-transition.atomic-labels]
// r[verify plugin-system.postgres-production-support-transition.bounded-authority]
// r[verify plugin-system.s3-production-support-transition.atomic-labels]
// r[verify plugin-system.s3-production-support-transition.bounded-authority]
pub type Result<T> = std::result::Result<T, String>;

type JsonValue = serde_json::Value;
type JsonObject = serde_json::Map<String, JsonValue>;

const REQUIRED_EVIDENCE_FAMILY_COUNT: usize = REQUIRED_EVIDENCE_FAMILIES.len();
const LOCAL_DUCKDB_CONNECTOR_ID: &str = "seaglass-local-duckdb";
const LOCAL_SQLITE_CONNECTOR_ID: &str = "sqlite-local";
const MYSQL_CONNECTOR_ID: &str = "mysql-database";
const S3_CONNECTOR_ID: &str = "s3-object-store";
const GCS_CONNECTOR_ID: &str = "gcs-object-store";
const AZURE_BLOB_CONNECTOR_ID: &str = "azure-blob-object-store";
const S3_SUPPORT_TRANSITION_CHANGE: &str = "promote-s3-object-store-to-production";
const HTTP_WEBHOOK_CONNECTOR_ID: &str = "http-webhook";
const HTTP_WEBHOOK_SUPPORT_TRANSITION_CHANGE: &str = "promote-http-webhook-to-production";
const POSTGRES_CONNECTOR_ID: &str = "postgres-database";
const POSTGRES_SUPPORT_TRANSITION_CHANGE: &str = "promote-postgres-database-to-production";

const REQUIRED_CONNECTOR_IDS: &[&str] = &[
    LOCAL_DUCKDB_CONNECTOR_ID,
    LOCAL_SQLITE_CONNECTOR_ID,
    MYSQL_CONNECTOR_ID,
    S3_CONNECTOR_ID,
    GCS_CONNECTOR_ID,
    AZURE_BLOB_CONNECTOR_ID,
    HTTP_WEBHOOK_CONNECTOR_ID,
    POSTGRES_CONNECTOR_ID,
];

const REQUIRED_EVIDENCE_FAMILIES: &[&str] = &[
    "schema-discovery",
    "credential-handling",
    "network-policy",
    "retry-timeout-idempotency",
    "incremental-read-semantics",
    "write-transaction-semantics",
    "receipt-redaction",
    "observability",
    "negative-fail-closed",
];

const REQUIRED_PROMOTION_GATE_FIELDS: &[&str] = &[
    "production_supported",
    "eligible_for_promotion",
    "required_openspec",
    "blocker_summary",
    "blockers",
    "evidence_artifacts",
];

pub fn connectors(catalog: &JsonValue) -> Result<Vec<JsonValue>> {
    let families = required_evidence_family_ids(catalog)?;
    if families.len() != REQUIRED_EVIDENCE_FAMILY_COUNT {
        return fail(format!(
            "expected {REQUIRED_EVIDENCE_FAMILY_COUNT} required evidence families, found {}",
            families.len()
        ));
    }
    let entries = arr(catalog, "connectors")?;
    validate_required_present(entries)?;
    for entry in entries {
        validate_entry(entry)?;
    }
    Ok(entries.clone())
}

fn required_evidence_family_ids(catalog: &JsonValue) -> Result<Vec<String>> {
    Ok(arr(catalog, "required_evidence_families")?
        .iter()
        .filter(|family| boolv(family, "required_for_supported"))
        .map(|family| strv(family, "id").unwrap_or("").to_string())
        .collect())
}

fn validate_required_present(entries: &[JsonValue]) -> Result<()> {
    for id in REQUIRED_CONNECTOR_IDS {
        if !entries
            .iter()
            .any(|entry| entry.get("id").and_then(JsonValue::as_str) == Some(*id))
        {
            return fail(format!("catalog missing connector entry: {id}"));
        }
    }
    Ok(())
}

fn validate_entry(entry: &JsonValue) -> Result<()> {
    let id = strv(entry, "id")?;
    validate_evidence_families(id, entry)?;
    let gate = obj(entry, "promotion_gate")?;
    validate_gate_fields(id, gate)?;
    validate_support_transition(id, entry, gate)?;
    validate_evidence_artifacts(id, gate)
}

fn validate_evidence_families(id: &str, entry: &JsonValue) -> Result<()> {
    let evidence = obj(entry, "evidence")?;
    for family in REQUIRED_EVIDENCE_FAMILIES {
        if !evidence.contains_key(*family) {
            return fail(format!("{id} missing evidence families: {family}"));
        }
    }
    Ok(())
}

fn validate_gate_fields(id: &str, gate: &JsonObject) -> Result<()> {
    for field in REQUIRED_PROMOTION_GATE_FIELDS {
        if !gate.contains_key(*field) {
            return fail(format!("{id} promotion_gate missing field: {field}"));
        }
    }
    Ok(())
}

fn validate_support_transition(id: &str, entry: &JsonValue, gate: &JsonObject) -> Result<()> {
    debug_assert!(!id.is_empty());
    debug_assert!(gate.contains_key("production_supported"));

    let is_eligible = boolm(gate, "eligible_for_promotion");
    let required_change = support_transition_change(id);
    if is_eligible && required_change.is_none() {
        return fail(format!(
            "{id} promotion_gate must not mark eligible_for_promotion before its connector-specific support-label transition"
        ));
    }
    if boolm(gate, "production_supported") {
        let expected_change = required_change.ok_or_else(|| {
            format!(
                "{id} promotion_gate must not mark production_supported before its support-label transition"
            )
        })?;
        if !is_eligible {
            return fail(format!(
                "{id} production_supported requires eligible_for_promotion=true"
            ));
        }
        if strv(entry, "support_status")? != "supported" {
            return fail(format!(
                "{id} support_status must be supported when production_supported=true"
            ));
        }
        if gate.get("required_openspec").and_then(JsonValue::as_str) != Some(expected_change) {
            return fail(format!(
                "{id} production support must name the support transition change"
            ));
        }
    }
    Ok(())
}

fn validate_evidence_artifacts(id: &str, gate: &JsonObject) -> Result<()> {
    let artifacts = gate
        .get("evidence_artifacts")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| format!("{id} promotion_gate missing evidence_artifacts"))?;
    for family in REQUIRED_EVIDENCE_FAMILIES {
        if !artifacts.contains_key(*family) {
            return fail(format!(
                "{id} promotion gate missing evidence artifacts: {family}"
            ));
        }
    }
    Ok(())
}

fn support_transition_change(id: &str) -> Option<&'static str> {
    match id {
        S3_CONNECTOR_ID => Some(S3_SUPPORT_TRANSITION_CHANGE),
        HTTP_WEBHOOK_CONNECTOR_ID => Some(HTTP_WEBHOOK_SUPPORT_TRANSITION_CHANGE),
        POSTGRES_CONNECTOR_ID => Some(POSTGRES_SUPPORT_TRANSITION_CHANGE),
        _ => None,
    }
}

fn arr<'a>(value: &'a JsonValue, key: &str) -> Result<&'a Vec<JsonValue>> {
    value
        .get(key)
        .and_then(JsonValue::as_array)
        .ok_or_else(|| format!("missing array {key}"))
}

fn obj<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonObject> {
    value
        .get(key)
        .and_then(JsonValue::as_object)
        .ok_or_else(|| format!("missing object {key}"))
}

fn strv<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str> {
    value
        .get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("missing string {key}"))
}

fn boolv(value: &JsonValue, key: &str) -> bool {
    value.get(key).and_then(JsonValue::as_bool).unwrap_or(false)
}

fn boolm(value: &JsonObject, key: &str) -> bool {
    value.get(key).and_then(JsonValue::as_bool).unwrap_or(false)
}

fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(message.into())
}

#[cfg(test)]
mod tests;
