use super::*;

pub(super) fn validate_evidence_artifacts(id: &str, gate: &JsonObject) -> Result<()> {
    let evidence_artifacts = gate
        .get("evidence_artifacts")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| "missing object evidence_artifacts".to_string())?;
    for family in REQUIRED_EVIDENCE_FAMILIES {
        let has_family = evidence_artifacts
            .get(*family)
            .and_then(JsonValue::as_array)
            .is_some_and(|artifacts| !artifacts.is_empty());
        if !has_family {
            return fail(format!(
                "{id} missing promotion evidence artifact family: {family}"
            ));
        }
    }
    Ok(())
}

pub(super) fn support_transition_change(id: &str) -> Option<&'static str> {
    match id {
        S3_CONNECTOR_ID => Some(S3_SUPPORT_TRANSITION_CHANGE),
        HTTP_WEBHOOK_CONNECTOR_ID => Some(HTTP_WEBHOOK_SUPPORT_TRANSITION_CHANGE),
        POSTGRES_CONNECTOR_ID => Some(POSTGRES_SUPPORT_TRANSITION_CHANGE),
        _ => None,
    }
}

pub(super) fn obj<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonObject> {
    value
        .get(key)
        .and_then(JsonValue::as_object)
        .ok_or_else(|| format!("missing object {key}"))
}

pub(super) fn strv<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str> {
    value
        .get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("missing string {key}"))
}

pub(super) fn boolm(value: &JsonObject, key: &str) -> bool {
    value.get(key).and_then(JsonValue::as_bool).unwrap_or(false)
}

#[derive(Debug, Clone, Copy)]
pub(super) struct MarkerCheck<'a> {
    pub(super) text: &'a str,
    pub(super) marker: &'a str,
    pub(super) what: &'a str,
}

pub(super) fn require_marker(check: MarkerCheck<'_>) -> Result<()> {
    if check.text.contains(&check.marker.to_lowercase()) {
        Ok(())
    } else {
        fail(format!("missing {} marker: {}", check.what, check.marker))
    }
}

pub(super) fn forbid_marker(check: MarkerCheck<'_>) -> Result<()> {
    if check.text.contains(&check.marker.to_lowercase()) {
        fail(format!(
            "{} contains forbidden marker: {}",
            check.what, check.marker
        ))
    } else {
        Ok(())
    }
}

pub(super) fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(message.into())
}
