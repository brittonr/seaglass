pub type Result<T> = std::result::Result<T, String>;

pub(crate) const SUPPORT_ARTIFACT_NOT_BEFORE: &str = "2026-05-16";
pub(crate) const SUPPORT_ARTIFACT_FRESHNESS_POLICY: &str = "current-non-promoting-fixture";
const FIXTURE_PATH: &str = "docs/fixtures/connector-support-artifacts.json";
const FIXTURE_SET_SCHEMA: &str = "connector-support-bundle/v1-set";
const S3_CONNECTOR_ID: &str = "s3-object-store";
const HTTP_WEBHOOK_CONNECTOR_ID: &str = "http-webhook";
const POSTGRES_CONNECTOR_ID: &str = "postgres-database";
const ISO_DATE_LEN: usize = 10;
const ISO_DATE_YEAR_DASH: usize = 4;
const ISO_DATE_MONTH_DASH: usize = 7;
const ISO_TIMESTAMP_DATE_TIME_SEPARATOR: usize = 10;

const REQUIRED_DIAGNOSTIC_FIELDS: &[&str] = &[
    "message_class",
    "redaction",
    "operator_denial",
    "schema_discovery",
    "next_action",
];

const REQUIRED_CONNECTOR_IDS: &[&str] = &[
    S3_CONNECTOR_ID,
    HTTP_WEBHOOK_CONNECTOR_ID,
    POSTGRES_CONNECTOR_ID,
];

const FORBIDDEN_SUPPORT_FIXTURE_MARKERS: &[&str] = &[
    "access_key=",
    "secret_access_key",
    "session_token=",
    "password=",
    "api_key=",
    "authorization:",
    "set-cookie:",
    "postgres://",
    "connection_string=",
];

pub fn check(repo_root: &std::path::Path) -> Result<()> {
    let text = std::fs::read_to_string(repo_root.join(FIXTURE_PATH))
        .map_err(|error| format!("could not read {FIXTURE_PATH}: {error}"))?;
    let fixture: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| error.to_string())?;
    validate(&fixture)?;
    println!("connector support artifacts passed");
    Ok(())
}

pub fn validate(fixture: &serde_json::Value) -> Result<()> {
    if fixture["schema_version"] != FIXTURE_SET_SCHEMA {
        return fail("unexpected support fixture set schema_version");
    }
    if !boolv(fixture, "non_promoting") {
        return fail("support fixture set must be non_promoting");
    }
    validate_freshness(fixture)?;
    let bundles = arr(fixture, "bundles")?;
    validate_required_bundles(bundles)?;
    for bundle in bundles {
        validate_bundle_non_promoting(bundle)?;
        validate_bundle_diagnostics(bundle)?;
    }
    validate_redaction(fixture)
}

fn validate_required_bundles(bundles: &[serde_json::Value]) -> Result<()> {
    for id in REQUIRED_CONNECTOR_IDS {
        if !bundles.iter().any(|bundle| bundle["connector_id"] == *id) {
            return fail(format!("missing connector support bundles: {id}"));
        }
    }
    Ok(())
}

fn validate_bundle_non_promoting(bundle: &serde_json::Value) -> Result<()> {
    let connector_id = strv(bundle, "connector_id")?;
    let captured_at = strv(bundle, "captured_at")?;
    validate_iso_timestamp_not_before(TimestampCheck {
        value: captured_at,
        not_before: SUPPORT_ARTIFACT_NOT_BEFORE,
        label: &format!("support bundle {connector_id} captured_at"),
    })?;
    if boolv(bundle, "production_supported") {
        return fail(format!(
            "support bundle {connector_id} must remain production_supported=false"
        ));
    }
    Ok(())
}

fn validate_bundle_diagnostics(bundle: &serde_json::Value) -> Result<()> {
    let connector_id = strv(bundle, "connector_id")?;
    let diagnostics = obj(bundle, "diagnostics")?;
    for field in REQUIRED_DIAGNOSTIC_FIELDS {
        diagnostics
            .get(*field)
            .and_then(serde_json::Value::as_str)
            .filter(|text| !text.is_empty())
            .ok_or_else(|| {
                format!("support bundle {connector_id} diagnostics missing string {field}")
            })?;
    }
    Ok(())
}

fn validate_freshness(fixture: &serde_json::Value) -> Result<()> {
    debug_assert!(fixture.is_object());
    debug_assert!(!SUPPORT_ARTIFACT_FRESHNESS_POLICY.is_empty());

    let freshness = fixture
        .get("freshness")
        .ok_or_else(|| "missing object freshness".to_string())?;
    obj(fixture, "freshness")?;
    if strv(freshness, "policy")? != SUPPORT_ARTIFACT_FRESHNESS_POLICY {
        return fail(format!(
            "support fixture freshness.policy must be {SUPPORT_ARTIFACT_FRESHNESS_POLICY}"
        ));
    }
    if strv(freshness, "evidence_not_before")? != SUPPORT_ARTIFACT_NOT_BEFORE {
        return fail(format!(
            "support fixture freshness.evidence_not_before must be {SUPPORT_ARTIFACT_NOT_BEFORE}"
        ));
    }
    if boolv(freshness, "production_promoting") {
        return fail("support fixture freshness must remain non-promoting");
    }
    Ok(())
}

fn validate_redaction(fixture: &serde_json::Value) -> Result<()> {
    let serialized = serde_json::to_string(fixture)
        .map_err(|error| format!("could not serialize support fixture: {error}"))?
        .to_lowercase();
    for marker in FORBIDDEN_SUPPORT_FIXTURE_MARKERS {
        forbid(MarkerSearch {
            text: &serialized,
            marker,
            label: "support fixture",
        })?;
    }
    Ok(())
}

struct TimestampCheck<'a> {
    value: &'a str,
    not_before: &'a str,
    label: &'a str,
}

fn validate_iso_timestamp_not_before(check: TimestampCheck<'_>) -> Result<()> {
    debug_assert!(!check.value.is_empty());
    debug_assert!(!check.not_before.is_empty());
    debug_assert!(!check.label.is_empty());

    let date = check
        .value
        .get(..ISO_DATE_LEN)
        .ok_or_else(|| format!("{} must begin with an ISO yyyy-mm-dd date", check.label))?;
    if !is_iso_date_prefix(date)
        || check
            .value
            .as_bytes()
            .get(ISO_TIMESTAMP_DATE_TIME_SEPARATOR)
            != Some(&b'T')
    {
        return fail(format!("{} must be an ISO-8601 UTC timestamp", check.label));
    }
    if date < check.not_before {
        return fail(format!(
            "{} is stale: {date} is before required {}",
            check.label, check.not_before
        ));
    }
    if !check.value.ends_with('Z') {
        return fail(format!("{} must use UTC Z suffix", check.label));
    }
    Ok(())
}

fn is_iso_date_prefix(date: &str) -> bool {
    let bytes = date.as_bytes();
    bytes.len() == ISO_DATE_LEN
        && bytes[ISO_DATE_YEAR_DASH] == b'-'
        && bytes[ISO_DATE_MONTH_DASH] == b'-'
        && bytes.iter().enumerate().all(|(idx, byte)| {
            idx == ISO_DATE_YEAR_DASH || idx == ISO_DATE_MONTH_DASH || byte.is_ascii_digit()
        })
}

fn arr<'a>(value: &'a serde_json::Value, key: &str) -> Result<&'a Vec<serde_json::Value>> {
    value
        .get(key)
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| format!("missing array {key}"))
}

fn obj<'a>(
    value: &'a serde_json::Value,
    key: &str,
) -> Result<&'a serde_json::Map<String, serde_json::Value>> {
    value
        .get(key)
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| format!("missing object {key}"))
}

fn strv<'a>(value: &'a serde_json::Value, key: &str) -> Result<&'a str> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("missing string {key}"))
}

fn boolv(value: &serde_json::Value, key: &str) -> bool {
    value
        .get(key)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

struct MarkerSearch<'a> {
    text: &'a str,
    marker: &'a str,
    label: &'a str,
}

fn forbid(search: MarkerSearch<'_>) -> Result<()> {
    if search.text.contains(&search.marker.to_lowercase()) {
        fail(format!(
            "{} contains forbidden marker: {}",
            search.label, search.marker
        ))
    } else {
        Ok(())
    }
}

fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(message.into())
}

#[cfg(test)]
mod tests {
    include!("artifacts/tests.rs");
}
