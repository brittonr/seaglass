use super::*;

pub const ACCEPTED_ACTION_KEY: &str = "accepted";
pub const DENIED_ACTION_KEY: &str = "denied";
pub const MISSING_CAPABILITY_ACTION_KEY: &str = "missing_capability";
pub const UNSUPPORTED_ACTION_KEY: &str = "unsupported";
pub const DEFAULT_OFF_LIVE_SMOKE_ACTION_KEY: &str = "default_off_live_smoke";

const S3_REDACTED_RECEIPT_FIELDS: &[&str] = &[
    "endpoint_hash",
    "region_hash",
    "bucket_hash",
    "prefix_hash",
    "key_hash",
    "credential_ref_hash",
    "policy_version_hash",
    "idempotency_key_hash",
];
const HTTP_WEBHOOK_REDACTED_RECEIPT_FIELDS: &[&str] = &[
    "template_hash",
    "endpoint_hash",
    "url_hash",
    "method_hash",
    "content_type_hash",
    "credential_ref_hash",
    "response_contract_hash",
    "page_handle_hash",
    "idempotency_key_hash",
];
const POSTGRES_REDACTED_RECEIPT_FIELDS: &[&str] = &[
    "endpoint_hash",
    "database_hash",
    "schema_hash",
    "table_hash",
    "query_hash",
    "cursor_hash",
    "bookmark_ref_hash",
    "credential_ref_hash",
    "transaction_hash",
];
const LOCAL_DUCKDB_REDACTED_RECEIPT_FIELDS: &[&str] =
    &["database_hash", "table_hash", "query_hash", "artifact_hash"];

const NETWORK_FORBIDDEN_MATERIAL_LABELS: &[&str] = &[
    "raw credentials",
    "raw endpoints",
    "raw URLs",
    "raw headers",
    "raw bodies",
    "raw DSNs",
    "raw SQL",
    "raw object keys",
    "private endpoints",
    "token material",
];
const LOCAL_FORBIDDEN_MATERIAL_LABELS: &[&str] = &[
    "unrestricted host paths",
    "raw local table data",
    "raw SQL beyond the accepted fixture",
    "credential references",
    "network authority",
];

pub fn promotion_bundle(root: &std::path::Path, id: &str) -> Result<PromotionBundle> {
    Ok(PromotionBundle {
        s3: if id == S3_CONNECTOR_ID {
            Some(load_s3_promotion_readiness(root)?)
        } else {
            None
        },
        http_webhook: if id == HTTP_WEBHOOK_CONNECTOR_ID {
            Some(load_http_webhook_promotion_readiness(root)?)
        } else {
            None
        },
        postgres: if id == POSTGRES_CONNECTOR_ID {
            Some(load_postgres_promotion_readiness(root)?)
        } else {
            None
        },
    })
}

pub fn readiness_entry(
    root: &std::path::Path,
    connector: &serde_json::Value,
) -> Result<serde_json::Value> {
    debug_assert!(!root.as_os_str().is_empty());
    debug_assert!(connector.is_object());

    let auth = obj(connector, "authority")?;
    let id = strv(connector, "id")?;
    let gate = obj(connector, "promotion_gate")?;
    let bundle = promotion_bundle(root, id)?;
    let transition_label = SupportLabel::from_transition(id, gate, bundle.checker_status());
    let has_transition_label = transition_label.is_supported();
    let has_prod_label = bundle.has_checker_acceptance() || has_transition_label;
    let has_promotion_eligibility = bundle
        .promotion_eligibility()
        .unwrap_or_else(|| boolm(gate, "eligible_for_promotion"));
    let readiness_state = readiness_state(
        id,
        ReadinessFlags {
            evidence_eligible: has_promotion_eligibility,
            support_label: has_prod_label,
            public_production_ready: false,
        },
    )?;
    Ok(serde_json::json!({
        "id":id,
        "display_name":strv(connector,"display_name")?,
        "family":strv(connector,"family")?,
        "support_status":strv(connector,"support_status")?,
        "adapter_status":strv(connector,"adapter_status")?,
        "production_supported":has_prod_label,
        "support_artifacts":support_artifacts_json(connector),
        "state_boundaries":readiness_state.state_boundaries_json(),
        "operator_guidance":operator_guidance_json(id),
        "promotion":promotion_json(PromotionJson {
            gate,
            bundle: &bundle,
            has_transition_label,
            eligible_for_promotion: has_promotion_eligibility,
        }),
        "authority":authority_json(auth),
        "default_live_network":default_live_network_json(id),
        "evidence_families":connector.get("evidence").cloned().unwrap_or_else(||serde_json::json!({})),
        "evidence_family_count":REQ.len(),
        "unsupported_boundaries":connector.get("unsupported_boundaries").cloned().unwrap_or_else(||serde_json::json!([])),
        "first_slice_openspec":connector.get("first_slice_openspec").cloned().unwrap_or(serde_json::Value::Null),
        "cursor_pagination":connector.get("cursor_pagination").cloned().unwrap_or(serde_json::Value::Null)
    }))
}

pub fn support_artifacts_json(connector: &serde_json::Value) -> serde_json::Value {
    connector
        .get("support_artifacts")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}))
}

#[derive(Debug, Clone, Copy)]
pub struct PromotionJson<'a> {
    gate: &'a serde_json::Map<String, serde_json::Value>,
    bundle: &'a PromotionBundle,
    has_transition_label: bool,
    eligible_for_promotion: bool,
}

pub fn promotion_json(request: PromotionJson<'_>) -> serde_json::Value {
    let blocked_reason = blocked_reason(request.gate, request.bundle, request.has_transition_label);
    serde_json::json!({
        "eligible_for_promotion":request.eligible_for_promotion,
        "required_openspec":request.gate.get("required_openspec").cloned().unwrap_or(serde_json::Value::Null),
        "blocked_reason":blocked_reason,
        "blockers":request.gate.get("blockers").cloned().unwrap_or_else(||serde_json::json!([])),
        "evidence_artifact_families":REQ,
        "evidence_artifacts":request.gate.get("evidence_artifacts").cloned().unwrap_or_else(||serde_json::json!({})),
        "s3_promotion_gate":request.bundle.s3_json(),
        "http_webhook_promotion_gate":request.bundle.http_webhook_json(),
        "postgres_promotion_gate":request.bundle.postgres_json()
    })
}

pub fn blocked_reason(
    gate: &serde_json::Map<String, serde_json::Value>,
    bundle: &PromotionBundle,
    has_transition_label: bool,
) -> serde_json::Value {
    let gate_blocker = || {
        gate.get("blocker_summary")
            .cloned()
            .unwrap_or(serde_json::Value::Null)
    };
    if has_transition_label {
        gate_blocker()
    } else {
        bundle.checker_blocker_json().unwrap_or_else(gate_blocker)
    }
}

pub fn authority_json(auth: &serde_json::Map<String, serde_json::Value>) -> serde_json::Value {
    serde_json::json!({
        "capabilities":auth.get("capabilities").cloned().unwrap_or_else(||serde_json::json!([])),
        "network_required":boolm(auth,"network_required"),
        "credential_ref_required":boolm(auth,"credential_ref_required"),
        "filesystem_required":boolm(auth,"filesystem_required"),
        "transactional_required":boolm(auth,"transactional_required")
    })
}

pub fn default_live_network_json(id: &str) -> serde_json::Value {
    serde_json::json!({
        "enabled_by_default":false,
        "opt_in_env":opt_in_env(id),
        "mode":"default-off-live-smoke"
    })
}

pub fn opt_in_env(id: &str) -> &'static str {
    match id {
        S3_CONNECTOR_ID => "SEAGLASS_S3_LIVE_SMOKE=1",
        POSTGRES_CONNECTOR_ID => {
            "SEAGLASS_POSTGRES_LIVE_SMOKE=1 or SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1"
        }
        HTTP_WEBHOOK_CONNECTOR_ID => "SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1",
        MYSQL_CONNECTOR_ID => "SEAGLASS_MYSQL_RUST_ADAPTER_LIVE_SMOKE=1",
        _ => "none",
    }
}

include!("m15/guidance.rs");
include!("m15/render.rs");
