fn support_transition_change(connector_id: &str) -> Option<&'static str> {
    match connector_id {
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

fn obj<'a>(value: &'a JsonValue, key: &str) -> Result<&'a serde_json::Map<String, JsonValue>> {
    value
        .get(key)
        .and_then(JsonValue::as_object)
        .ok_or_else(|| format!("missing object {key}"))
}

fn obj_map<'a>(
    value: &'a serde_json::Map<String, JsonValue>,
    key: &str,
) -> Result<&'a serde_json::Map<String, JsonValue>> {
    value
        .get(key)
        .and_then(JsonValue::as_object)
        .ok_or_else(|| format!("operator guidance missing object {key}"))
}

fn non_empty_map_str<'a>(
    value: &'a serde_json::Map<String, JsonValue>,
    key: &str,
) -> Result<&'a str> {
    value
        .get(key)
        .and_then(JsonValue::as_str)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| format!("operator guidance missing string {key}"))
}

fn boolm(value: &serde_json::Map<String, JsonValue>, key: &str) -> bool {
    value.get(key).and_then(JsonValue::as_bool).unwrap_or(false)
}

fn boolv(value: &JsonValue, key: &str) -> bool {
    value.get(key).and_then(JsonValue::as_bool).unwrap_or(false)
}

fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(message.into())
}
