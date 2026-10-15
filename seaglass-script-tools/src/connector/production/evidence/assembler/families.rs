use super::*;

pub(super) fn required_set(connector_id: &str) -> Result<&'static [&'static str]> {
    match connector_id {
        S3_CONNECTOR_ID => Ok(S3_REQUIRED_ARTIFACT_FAMILIES),
        HTTP_WEBHOOK_CONNECTOR_ID => Ok(REQUIRED_EVIDENCE_FAMILIES),
        POSTGRES_CONNECTOR_ID => Ok(POSTGRES_REQUIRED_EVIDENCE_FAMILIES),
        _ => fail("unknown connector adapter"),
    }
}

pub(super) fn schema_for(connector_id: &str) -> Result<&'static str> {
    match connector_id {
        S3_CONNECTOR_ID => Ok(S3_PROMOTION_SCHEMA),
        HTTP_WEBHOOK_CONNECTOR_ID => Ok(HTTP_WEBHOOK_PROMOTION_SCHEMA),
        POSTGRES_CONNECTOR_ID => Ok(POSTGRES_PROMOTION_SCHEMA),
        _ => fail("unknown connector adapter"),
    }
}

pub(super) fn target_revision(connector_id: &str) -> Result<&'static str> {
    match connector_id {
        S3_CONNECTOR_ID => Ok(S3_PROMOTION_TARGET_REVISION),
        HTTP_WEBHOOK_CONNECTOR_ID => Ok(HTTP_WEBHOOK_PROMOTION_TARGET_REVISION),
        POSTGRES_CONNECTOR_ID => Ok(POSTGRES_PROMOTION_TARGET_REVISION),
        _ => fail("unknown connector adapter"),
    }
}

pub(super) fn target_environment(connector_id: &str) -> Result<&'static str> {
    match connector_id {
        S3_CONNECTOR_ID | HTTP_WEBHOOK_CONNECTOR_ID | POSTGRES_CONNECTOR_ID => {
            Ok(PROMOTION_TARGET_ENVIRONMENT)
        }
        _ => fail("unknown connector adapter"),
    }
}

pub(super) fn not_before(connector_id: &str) -> Result<&'static str> {
    match connector_id {
        S3_CONNECTOR_ID => Ok(S3_PROMOTION_NOT_BEFORE),
        HTTP_WEBHOOK_CONNECTOR_ID | POSTGRES_CONNECTOR_ID => Ok(CONNECTOR_PROMOTION_NOT_BEFORE),
        _ => fail("unknown connector adapter"),
    }
}

pub(super) fn validate_input(input: &serde_json::Value) -> Result<&str> {
    debug_assert!(input.is_object());
    debug_assert!(!ASSEMBLER_INPUT_SCHEMA.is_empty());

    if input["schema_version"] != ASSEMBLER_INPUT_SCHEMA {
        return fail("bad connector production evidence assembler input schema");
    }
    let connector_id = strv(input, "connector_id")?;
    let families = required_set(connector_id)?;
    let target = obj(input, "target")?;
    for field in [
        "revision",
        "environment",
        "owner",
        "captured_at",
        "release_policy_id",
    ] {
        if !target.contains_key(field) {
            return fail(format!("missing target metadata: {field}"));
        }
    }
    if target.get("revision").and_then(serde_json::Value::as_str)
        != Some(target_revision(connector_id)?)
        || target
            .get("environment")
            .and_then(serde_json::Value::as_str)
            != Some(target_environment(connector_id)?)
    {
        return fail("stale target metadata");
    }
    let captured_at = target
        .get("captured_at")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if !captured_at.ends_with('Z') || captured_at < not_before(connector_id)? {
        return fail("stale target metadata");
    }
    validate_redacted_input(input)?;
    if boolv(input, "production_scope") && strv(input, "source_class")? == "synthetic-redacted" {
        return fail("synthetic-as-live source");
    }
    if !obj(input, "source_artifact_refs")?.contains_key("manifest_hash") {
        return fail("missing source artifact references");
    }
    for family in families {
        validate_artifact(ArtifactCheck {
            input,
            family,
            connector_id,
        })?;
    }
    Ok(connector_id)
}

fn validate_redacted_input(input: &serde_json::Value) -> Result<()> {
    debug_assert!(input.is_object());
    debug_assert!(!MISSING_ARTIFACT_REF.is_empty());

    let serialized = serde_json::to_string(input).map_err(|e| e.to_string())?;
    let lowered = serialized.to_lowercase();
    for marker in [
        "raw_secret_sentinel_do_not_use",
        "raw_authority_material_sentinel_do_not_use",
        "password=",
        "secret=",
        "token=",
        "authorization:",
        "bearer ",
        "set-cookie:",
        "postgres://",
        "postgresql://",
        "connection_string=",
        "raw_dsn",
        "raw_endpoint",
        "raw_credential",
        "raw_sql",
        "raw_cursor",
        "raw_bookmark",
        "raw_bucket",
        "raw_object_key",
        "raw_url",
        "http://",
        "https://",
    ] {
        if lowered.contains(marker) {
            return fail("raw authority material");
        }
    }
    Ok(())
}

struct ArtifactCheck<'a> {
    input: &'a serde_json::Value,
    family: &'a str,
    connector_id: &'a str,
}

fn validate_artifact(check: ArtifactCheck<'_>) -> Result<()> {
    let artifact = source_artifact(check.input, check.family)?;
    if artifact["family_id"] != check.family {
        return fail(format!("missing evidence family: {}", check.family));
    }
    let captured_at = artifact["captured_at"].as_str().unwrap_or_default();
    if !captured_at.ends_with('Z') || captured_at < not_before(check.connector_id)? {
        return fail("stale target metadata");
    }
    if artifact.get("artifact_ref_hash").is_none() && artifact.get("artifact_ref").is_none() {
        return fail(format!(
            "missing artifact ref for evidence family: {}",
            check.family
        ));
    }
    Ok(())
}

fn source_artifact<'a>(
    input: &'a serde_json::Value,
    family: &str,
) -> Result<&'a serde_json::Value> {
    input
        .get("required_artifacts")
        .and_then(serde_json::Value::as_object)
        .and_then(|artifacts| artifacts.get(family))
        .ok_or_else(|| format!("missing evidence family: {family}"))
}

fn artifact_ref(artifact: &serde_json::Value) -> serde_json::Value {
    artifact
        .get("artifact_ref_hash")
        .or_else(|| artifact.get("artifact_ref"))
        .cloned()
        .unwrap_or_else(|| serde_json::json!(MISSING_ARTIFACT_REF))
}

pub(super) fn s3_artifacts(input: &serde_json::Value) -> Result<serde_json::Value> {
    debug_assert!(input.is_object());
    debug_assert!(!S3_REQUIRED_ARTIFACT_FAMILIES.is_empty());

    let mut artifacts = serde_json::Map::new();
    let target = obj(input, "target")?;
    for family in S3_REQUIRED_ARTIFACT_FAMILIES {
        let artifact = source_artifact(input, family)?;
        artifacts.insert(
            (*family).to_string(),
            serde_json::json!({
                "family_id": family,
                "status": artifact["status"].as_str().unwrap_or(S3_PROMOTION_ACCEPTED_CLASS),
                "receipt_paths": [artifact_ref(artifact)],
                "blockers": [],
                "owner": target.get("owner").cloned().unwrap_or_else(|| serde_json::json!(DEFAULT_OWNER)),
                "captured_at": artifact["captured_at"],
                "redacted_identity_refs": ["run_hash"]
            }),
        );
    }
    Ok(serde_json::Value::Object(artifacts))
}

pub(super) fn http_artifacts(input: &serde_json::Value) -> Result<serde_json::Value> {
    let mut artifacts = serde_json::Map::new();
    for family in REQUIRED_EVIDENCE_FAMILIES {
        let artifact = source_artifact(input, family)?;
        artifacts.insert(
            (*family).to_string(),
            serde_json::json!({
                "family_id": family,
                "status": artifact["status"].as_str().unwrap_or(HTTP_WEBHOOK_PROMOTION_ACCEPTED_CLASS),
                "artifact_ref": artifact_ref(artifact),
                "captured_at": artifact["captured_at"]
            }),
        );
    }
    Ok(serde_json::Value::Object(artifacts))
}

pub(super) fn postgres_artifacts(input: &serde_json::Value) -> Result<serde_json::Value> {
    let mut artifacts = serde_json::Map::new();
    for family in POSTGRES_REQUIRED_EVIDENCE_FAMILIES {
        let artifact = source_artifact(input, family)?;
        artifacts.insert(
            (*family).to_string(),
            serde_json::json!({
                "family_id": family,
                "status": artifact["status"].as_str().unwrap_or(POSTGRES_PROMOTION_ACCEPTED_CLASS),
                "artifact_ref_hash": artifact_ref(artifact),
                "captured_at": artifact["captured_at"]
            }),
        );
    }
    Ok(serde_json::Value::Object(artifacts))
}
