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

const REQUIRED_BOUNDARY_DOC_MARKERS: &[(&str, &str)] = &[
    ("connector_id", "connector promotion required field"),
    ("supported_operations", "connector promotion required field"),
    (
        "data_authority_boundary",
        "connector promotion required field",
    ),
    (
        "credential_handling_boundary",
        "connector promotion required field",
    ),
    ("error_retry_behavior", "connector promotion required field"),
    ("target_revision", "connector promotion required field"),
    ("owner", "connector promotion required field"),
    ("evidence_artifacts", "connector promotion required field"),
    (
        "rollback_disable_plan",
        "connector promotion required field",
    ),
    ("captured_at", "connector promotion required field"),
    ("experimental", "experimental connector boundary"),
    ("dogfood-only", "dogfood-only connector boundary"),
    (
        "production_supported=false",
        "non-promoting production support marker",
    ),
    (
        "eligible_for_promotion=false",
        "non-promoting eligibility marker",
    ),
    (
        "public-production remains unsupported-fail-closed",
        "public-production separation",
    ),
    (
        "separate reviewed promotion change",
        "future promotion linkage",
    ),
    (
        "hardened external connectors remain non-promoting",
        "hardening non-promotion boundary",
    ),
    (
        "hardening evidence does not change production support labels",
        "hardening non-promotion boundary",
    ),
    (
        "support-label transition rules",
        "hardening non-promotion boundary",
    ),
    (
        "eligible_for_promotion=true",
        "hardening non-promotion boundary",
    ),
    (
        "connector-specific promotion checker acceptance",
        "hardening non-promotion boundary",
    ),
    (
        "production_supported=true",
        "hardening non-promotion boundary",
    ),
    (
        "separate reviewed support-label transition",
        "hardening non-promotion boundary",
    ),
    (
        "s3, http/webhook, and postgres require separate promotion acceptance",
        "hardening non-promotion boundary",
    ),
];

const REQUIRED_HARDENING_BOUNDARY_MARKERS: &[&str] = &[
    "hardened external connectors remain non-promoting",
    "hardening evidence does not change production support labels",
    "support-label transition rules",
    "eligible_for_promotion=true",
    "connector-specific promotion checker acceptance",
    "production_supported=true",
    "separate reviewed support-label transition",
    "s3, http/webhook, and postgres require separate promotion acceptance",
];

const FORBIDDEN_BOUNDARY_DOC_MARKERS: &[&str] = &[
    "all connectors are production supported",
    "dogfood evidence is production readiness",
    "public production is ready",
    "sla supported",
    "hardened connectors are production supported",
    "hardening evidence promotes support",
    "default-off smoke proves production support",
    "support bundle accepted as production support",
];

pub fn validate_doc(lowercase_doc: &str) -> Result<()> {
    for (marker, what) in REQUIRED_BOUNDARY_DOC_MARKERS {
        details::require_marker(details::MarkerCheck {
            text: lowercase_doc,
            marker,
            what,
        })?;
    }
    validate_hardening_doc(lowercase_doc)
}

pub fn validate_hardening_doc(lowercase_doc: &str) -> Result<()> {
    for marker in REQUIRED_HARDENING_BOUNDARY_MARKERS {
        details::require_marker(details::MarkerCheck {
            text: lowercase_doc,
            marker,
            what: "hardening non-promotion boundary",
        })?;
    }
    for forbidden in FORBIDDEN_BOUNDARY_DOC_MARKERS {
        details::forbid_marker(details::MarkerCheck {
            text: lowercase_doc,
            marker: forbidden,
            what: "connector promotion boundary doc",
        })?;
    }
    Ok(())
}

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
