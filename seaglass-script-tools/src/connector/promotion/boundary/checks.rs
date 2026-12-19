pub type Result<T> = std::result::Result<T, String>;
pub type JsonValue = serde_json::Value;
type JsonObject = serde_json::Map<String, JsonValue>;

const PUBLIC_PRODUCTION_UNSUPPORTED_STATUS: &str = "unsupported-fail-closed";
const S3_CONNECTOR_ID: &str = "s3-object-store";
const S3_SUPPORT_TRANSITION_CHANGE: &str = "promote-s3-object-store-to-production";
const HTTP_WEBHOOK_CONNECTOR_ID: &str = "http-webhook";
const HTTP_WEBHOOK_SUPPORT_TRANSITION_CHANGE: &str = "promote-http-webhook-to-production";
const POSTGRES_CONNECTOR_ID: &str = "postgres-database";
const POSTGRES_SUPPORT_TRANSITION_CHANGE: &str = "promote-postgres-database-to-production";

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

pub fn validate_entry(entry: &JsonValue) -> Result<()> {
    debug_assert!(entry.is_object());
    debug_assert!(!REQUIRED_EVIDENCE_FAMILIES.is_empty());

    let id = details::strv(entry, "id")?;
    let gate = details::obj(entry, "promotion_gate")?;
    let required_openspec = gate
        .get("required_openspec")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| "missing string required_openspec".to_string())?;
    let is_eligible = details::boolm(gate, "eligible_for_promotion");
    let required_change = details::support_transition_change(id);
    if is_eligible && required_change.is_none() {
        return details::fail(format!(
            "{id} must remain non-promoting until its connector-specific support-label transition"
        ));
    }
    if details::boolm(gate, "production_supported") {
        let expected_change = required_change.ok_or_else(|| {
            format!(
                "{id} must remain non-promoting until its connector-specific support-label transition"
            )
        })?;
        if !is_eligible {
            return details::fail(format!(
                "{id} support label requires eligible_for_promotion=true"
            ));
        }
        if required_openspec != expected_change {
            return details::fail(format!(
                "{id} support label must reference its support transition"
            ));
        }
    }
    if required_openspec.trim().is_empty() {
        return details::fail(format!("{id} missing required promotion change marker"));
    }
    details::validate_evidence_artifacts(id, gate)
}

pub fn validate_public_separation(
    readiness_json: &JsonValue,
    public_doc_lowercase: &str,
) -> Result<()> {
    debug_assert!(readiness_json.is_object());
    debug_assert!(!public_doc_lowercase.is_empty());

    if readiness_json.get("status").and_then(JsonValue::as_str)
        != Some(PUBLIC_PRODUCTION_UNSUPPORTED_STATUS)
    {
        return details::fail("public-production must remain unsupported-fail-closed");
    }
    if readiness_json
        .get("non_promoting")
        .and_then(JsonValue::as_bool)
        != Some(true)
    {
        return details::fail("public-production must remain non_promoting");
    }
    if readiness_json
        .get("required_evidence_status")
        .and_then(JsonValue::as_str)
        != Some("not-ready")
    {
        return details::fail("public-production must keep required_evidence_status not-ready");
    }
    details::require_marker(details::MarkerCheck {
        text: public_doc_lowercase,
        marker: "connector-production",
        what: "connector evidence public-production separation",
    })?;
    details::require_marker(details::MarkerCheck {
        text: public_doc_lowercase,
        marker: "do not substitute",
        what: "connector evidence non-substitution marker",
    })?;
    Ok(())
}

#[path = "checks/details.rs"]
mod details;

#[cfg(test)]
mod tests;
