// r[impl plugin-system.http-webhook-production-support-transition]
// r[verify plugin-system.http-webhook-production-support-transition.prerequisite-block]
// r[verify plugin-system.http-webhook-production-support-transition.eligibility]
// r[verify plugin-system.http-webhook-production-support-transition.fail-closed]
// r[impl plugin-system.postgres-production-support-transition]
// r[verify plugin-system.postgres-production-support-transition.prerequisite-block]
// r[verify plugin-system.postgres-production-support-transition.eligibility]
// r[verify plugin-system.postgres-production-support-transition.fail-closed]
// r[impl plugin-system.s3-production-support-transition]
// r[verify plugin-system.s3-production-support-transition.prerequisite-block]
// r[verify plugin-system.s3-production-support-transition.eligibility]
// r[verify plugin-system.s3-production-support-transition.fail-closed]
type JsonValue = serde_json::Value;

pub type Result<T> = std::result::Result<T, String>;

const SUMMARY_SCHEMA_VERSION: &str = "connector-readiness-summary/v2";
const ACCEPTED_CHECKER_STATUS: &str = "accepted";
const PUBLIC_PRODUCTION_UNSUPPORTED_STATUS: &str = "unsupported-fail-closed";
const S3_CONNECTOR_ID: &str = "s3-object-store";
const S3_SUPPORT_TRANSITION_CHANGE: &str = "promote-s3-object-store-to-production";
const HTTP_WEBHOOK_CONNECTOR_ID: &str = "http-webhook";
const HTTP_WEBHOOK_SUPPORT_TRANSITION_CHANGE: &str = "promote-http-webhook-to-production";
const POSTGRES_CONNECTOR_ID: &str = "postgres-database";
const POSTGRES_SUPPORT_TRANSITION_CHANGE: &str = "promote-postgres-database-to-production";
const OPERATOR_GUIDANCE_FIELD: &str = "operator_guidance";
const STATUS_NEXT_ACTIONS_FIELD: &str = "status_next_actions";
const SCHEMA_DISCOVERY_FIELD: &str = "schema_discovery";
const DENIAL_BOUNDARY_FIELD: &str = "denial_boundary";
const REDACTED_RECEIPT_FIELDS_FIELD: &str = "redacted_receipt_fields";
const FORBIDDEN_RAW_MATERIAL_FIELD: &str = "forbidden_raw_material";
const FAIL_BEFORE_EXTERNAL_STATE_FIELD: &str = "fail_before_external_state";
const PRE_EXTERNAL_STATE_FIELD: &str = "pre_external_state";

const REQUIRED_OPERATOR_ACTION_FIELDS: &[&str] = &[
    "accepted",
    "denied",
    "missing_capability",
    "unsupported",
    "default_off_live_smoke",
];
const REQUIRED_SCHEMA_GUIDANCE_FIELDS: &[&str] =
    &["accepted_shape", "unsupported_boundary", "drift_denial"];
const REQUIRED_DENIAL_GUIDANCE_FIELDS: &[&str] =
    &["policy_denied", "missing_authority", "payload_bounds"];
const FORBIDDEN_OPERATOR_RAW_MARKERS: &[&str] = &[
    "http://",
    "https://",
    "postgres://",
    "postgresql://",
    "s3://",
    "password=",
    "secret=",
    "token=",
    "authorization:",
    "set-cookie:",
    "connection_string=",
];

struct Gate {
    connector_id: &'static str,
    field: &'static str,
    name: &'static str,
    source_fixture: &'static str,
}

const GATES: &[Gate] = &[
    Gate {
        connector_id: S3_CONNECTOR_ID,
        field: "s3_promotion_gate",
        name: "S3",
        source_fixture: "docs/fixtures/s3-production-promotion-evidence.json",
    },
    Gate {
        connector_id: HTTP_WEBHOOK_CONNECTOR_ID,
        field: "http_webhook_promotion_gate",
        name: "HTTP/webhook",
        source_fixture: "docs/fixtures/http-webhook-production-promotion-evidence.json",
    },
    Gate {
        connector_id: POSTGRES_CONNECTOR_ID,
        field: "postgres_promotion_gate",
        name: "Postgres",
        source_fixture: "docs/fixtures/postgres-database-production-promotion-evidence.json",
    },
];

pub fn validate_json(summary: &JsonValue) -> Result<()> {
    debug_assert!(summary.is_object());
    debug_assert!(!SUMMARY_SCHEMA_VERSION.is_empty());

    if summary.get("schema_version").and_then(JsonValue::as_str) != Some(SUMMARY_SCHEMA_VERSION) {
        return fail("unexpected connector readiness summary schema_version");
    }
    let connectors = arr(summary, "connectors")?;
    for gate in GATES {
        validate_gate(connectors, gate)?;
    }
    Ok(())
}

fn validate_gate(connectors: &[JsonValue], gate_info: &Gate) -> Result<()> {
    debug_assert!(!connectors.is_empty());
    debug_assert!(!gate_info.connector_id.is_empty());

    let connector_id = gate_info.connector_id;
    let connector = connectors
        .iter()
        .find(|candidate| candidate.get("id").and_then(JsonValue::as_str) == Some(connector_id))
        .ok_or_else(|| format!("connector readiness summary missing {connector_id}"))?;
    let gate = &connector["promotion"][gate_info.field];
    let is_checker_accepted =
        gate.get("checker_status").and_then(JsonValue::as_str) == Some(ACCEPTED_CHECKER_STATUS);
    if boolv(connector, "production_supported") {
        if support_transition_change(connector_id).is_none() {
            return fail(format!(
                "{connector_id} summary must not claim production_supported before its support-label transition"
            ));
        }
        if !is_checker_accepted || !boolv(&connector["promotion"], "eligible_for_promotion") {
            return fail(format!(
                "{connector_id} summary must complete the {} promotion evidence gate before production_supported can be true",
                gate_info.name
            ));
        }
    }
    if boolv(&connector["promotion"], "eligible_for_promotion") && !is_checker_accepted {
        return fail(format!(
            "{connector_id} summary must complete the {} promotion evidence gate before eligible_for_promotion can be true",
            gate_info.name
        ));
    }
    validate_state_boundaries(connector_id, connector)?;
    validate_operator_guidance_if_full_entry(connector_id, connector)?;
    if gate.get("source_fixture").and_then(JsonValue::as_str) != Some(gate_info.source_fixture) {
        return fail(format!(
            "{connector_id} summary missing {} promotion gate source fixture",
            gate_info.name
        ));
    }
    if gate
        .get("checker_status")
        .and_then(JsonValue::as_str)
        .is_none()
        || gate
            .get("evidence_class")
            .and_then(JsonValue::as_str)
            .is_none()
    {
        return fail(format!(
            "{connector_id} summary missing {} promotion gate status/class",
            gate_info.name
        ));
    }
    Ok(())
}

fn validate_state_boundaries(connector_id: &str, connector: &JsonValue) -> Result<()> {
    debug_assert!(!connector_id.is_empty());
    debug_assert!(connector.is_object());

    let is_public_production_ready = connector
        .get("state_boundaries")
        .and_then(|state| state.get("public_production_ready"))
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);
    if is_public_production_ready {
        return fail(format!(
            "{connector_id} connector state must not mark public-production ready"
        ));
    }
    if boolv(connector, "production_supported")
        && !boolv(&connector["promotion"], "eligible_for_promotion")
    {
        return fail(format!(
            "{connector_id} connector support label requires evidence eligibility"
        ));
    }
    if connector
        .get("state_boundaries")
        .and_then(|state| state.get("public_production_status"))
        .and_then(JsonValue::as_str)
        .is_some_and(|status| status != PUBLIC_PRODUCTION_UNSUPPORTED_STATUS)
    {
        return fail(format!(
            "{connector_id} summary must keep public-production unsupported-fail-closed"
        ));
    }
    Ok(())
}

fn validate_operator_guidance_if_full_entry(
    connector_id: &str,
    connector: &JsonValue,
) -> Result<()> {
    debug_assert!(!connector_id.is_empty());
    debug_assert!(connector.is_object());

    if connector.get("state_boundaries").is_none() {
        return Ok(());
    }
    let guidance = obj(connector, OPERATOR_GUIDANCE_FIELD)?;
    validate_status_next_actions(connector_id, guidance)?;
    validate_schema_guidance(connector_id, guidance)?;
    validate_denial_guidance(connector_id, guidance)?;
    validate_guidance_string_array(connector_id, guidance, REDACTED_RECEIPT_FIELDS_FIELD)?;
    validate_guidance_string_array(connector_id, guidance, FORBIDDEN_RAW_MATERIAL_FIELD)?;
    reject_raw_operator_guidance(connector_id, guidance)
}

fn validate_status_next_actions(
    connector_id: &str,
    guidance: &serde_json::Map<String, JsonValue>,
) -> Result<()> {
    let actions = obj_map(guidance, STATUS_NEXT_ACTIONS_FIELD)?;
    for field in REQUIRED_OPERATOR_ACTION_FIELDS {
        non_empty_map_str(actions, field).map_err(|error| format!("{connector_id} {error}"))?;
    }
    Ok(())
}

fn validate_schema_guidance(
    connector_id: &str,
    guidance: &serde_json::Map<String, JsonValue>,
) -> Result<()> {
    let schema = obj_map(guidance, SCHEMA_DISCOVERY_FIELD)?;
    for field in REQUIRED_SCHEMA_GUIDANCE_FIELDS {
        non_empty_map_str(schema, field).map_err(|error| format!("{connector_id} {error}"))?;
    }
    if !boolm(schema, PRE_EXTERNAL_STATE_FIELD) {
        return fail(format!(
            "{connector_id} operator schema guidance must state pre_external_state=true"
        ));
    }
    Ok(())
}

fn validate_denial_guidance(
    connector_id: &str,
    guidance: &serde_json::Map<String, JsonValue>,
) -> Result<()> {
    let denial = obj_map(guidance, DENIAL_BOUNDARY_FIELD)?;
    for field in REQUIRED_DENIAL_GUIDANCE_FIELDS {
        non_empty_map_str(denial, field).map_err(|error| format!("{connector_id} {error}"))?;
    }
    if !boolm(denial, FAIL_BEFORE_EXTERNAL_STATE_FIELD) {
        return fail(format!(
            "{connector_id} operator denial guidance must state fail_before_external_state=true"
        ));
    }
    Ok(())
}

fn validate_guidance_string_array(
    connector_id: &str,
    guidance: &serde_json::Map<String, JsonValue>,
    key: &str,
) -> Result<()> {
    debug_assert!(!connector_id.is_empty());
    debug_assert!(!key.is_empty());
    debug_assert!(guidance.keys().all(|field| !field.is_empty()));

    let values = guidance
        .get(key)
        .and_then(JsonValue::as_array)
        .ok_or_else(|| format!("{connector_id} operator guidance missing array {key}"))?;
    if values.is_empty() {
        return fail(format!(
            "{connector_id} operator guidance array {key} must not be empty"
        ));
    }
    for value in values {
        value
            .as_str()
            .filter(|text| !text.is_empty())
            .ok_or_else(|| {
                format!("{connector_id} operator guidance {key} entries must be strings")
            })?;
    }
    Ok(())
}

fn reject_raw_operator_guidance(
    connector_id: &str,
    guidance: &serde_json::Map<String, JsonValue>,
) -> Result<()> {
    let serialized = serde_json::to_string(guidance)
        .map_err(|error| format!("could not serialize {connector_id} operator guidance: {error}"))?
        .to_lowercase();
    for marker in FORBIDDEN_OPERATOR_RAW_MARKERS {
        if serialized.contains(marker) {
            return fail(format!(
                "{connector_id} operator guidance contains raw authority marker: {marker}"
            ));
        }
    }
    Ok(())
}

include!("checks/support.rs");

#[cfg(test)]
mod tests {
    include!("checks/tests.rs");
}
