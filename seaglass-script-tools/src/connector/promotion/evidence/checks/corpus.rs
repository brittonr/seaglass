use super::*;

pub(super) fn postgres_expectation(fixture: &serde_json::Value) -> Result<()> {
    debug_assert!(fixture.is_object());
    debug_assert!(!ACCEPTED_CLASS.is_empty());

    validate_expected_result(
        fixture,
        ACCEPTED_CLASS,
        fixture::postgres,
        |outcome| match outcome {
            PostgresOutcome::Accepted => Ok(None),
            PostgresOutcome::Rejected { class } => Ok(Some(class)),
        },
        "Postgres promotion fixture",
    )
}

pub(super) fn http_expectation(fixture: &serde_json::Value) -> Result<()> {
    debug_assert!(fixture.is_object());
    debug_assert!(!ACCEPTED_CLASS.is_empty());

    validate_expected_result(
        fixture,
        ACCEPTED_CLASS,
        fixture::http,
        |outcome| match outcome {
            HttpOutcome::Accepted => Ok(None),
            HttpOutcome::Rejected { class } => Ok(Some(class)),
        },
        "HTTP/webhook promotion fixture",
    )
}

pub(super) fn s3_expectation(fixture: &serde_json::Value) -> Result<()> {
    debug_assert!(fixture.is_object());
    debug_assert!(!ACCEPTED_CLASS.is_empty());

    validate_expected_result(
        fixture,
        ACCEPTED_CLASS,
        fixture::s3,
        |outcome| match outcome {
            S3Outcome::Accepted => Ok(None),
            S3Outcome::Rejected { class } => Ok(Some(class)),
        },
        "S3 promotion fixture",
    )
}
pub(super) fn postgres(root: &std::path::Path) -> Result<()> {
    validate_manifest(
        root,
        CorpusManifestPolicy {
            manifest_path:
                "docs/fixtures/postgres-database-production-promotion-corpus/manifest.json",
            schema: POSTGRES_PROMOTION_CORPUS_SCHEMA,
            required_families: POSTGRES_REQUIRED_EVIDENCE_FAMILIES,
            label: "Postgres promotion",
            validate_expectation: postgres_expectation,
        },
    )
}

pub(super) fn http(root: &std::path::Path) -> Result<()> {
    validate_manifest(
        root,
        CorpusManifestPolicy {
            manifest_path: "docs/fixtures/http-webhook-production-promotion-corpus/manifest.json",
            schema: HTTP_WEBHOOK_PROMOTION_CORPUS_SCHEMA,
            required_families: HTTP_WEBHOOK_REQUIRED_EVIDENCE_FAMILIES,
            label: "HTTP/webhook promotion",
            validate_expectation: http_expectation,
        },
    )
}

pub(super) fn s3(root: &std::path::Path) -> Result<()> {
    validate_manifest(
        root,
        CorpusManifestPolicy {
            manifest_path: "docs/fixtures/s3-production-promotion-corpus/manifest.json",
            schema: S3_PROMOTION_CORPUS_SCHEMA,
            required_families: S3_REQUIRED_ARTIFACT_FAMILIES,
            label: "S3 promotion",
            validate_expectation: s3_expectation,
        },
    )
}

fn validate_manifest(root: &std::path::Path, policy: CorpusManifestPolicy) -> Result<()> {
    debug_assert!(!root.as_os_str().is_empty());
    debug_assert!(!policy.required_families.is_empty());

    let manifest: serde_json::Value =
        serde_json::from_str(&read(root.join(policy.manifest_path))?).map_err(|e| e.to_string())?;
    if manifest["schema_version"] != policy.schema {
        return fail(format!("bad {} fixture corpus schema", policy.label));
    }
    for family in policy.required_families {
        let has_family = manifest["required_artifact_families"]
            .as_array()
            .is_some_and(|families| families.iter().any(|value| value == *family));
        if !has_family {
            return fail(format!("missing {} corpus family: {family}", policy.label));
        }
    }
    let fixtures = manifest["fixtures"]
        .as_array()
        .ok_or_else(|| format!("{} corpus manifest missing fixtures", policy.label))?;
    for fixture_ref in fixtures {
        let path = fixture_ref["path"]
            .as_str()
            .ok_or_else(|| format!("{} corpus fixture missing path", policy.label))?;
        let fixture: serde_json::Value =
            serde_json::from_str(&read(root.join(path))?).map_err(|e| e.to_string())?;
        if fixture["fixture_id"] != fixture_ref["fixture_id"] {
            return fail(format!(
                "{} corpus fixture id mismatch: {path}",
                policy.label
            ));
        }
        (policy.validate_expectation)(&fixture)?;
        let expected_class = fixture_ref["expected_class"].as_str().unwrap_or_default();
        if fixture["expected_result"]["class"] != expected_class {
            return fail(format!(
                "{} corpus expected class mismatch: {path}",
                policy.label
            ));
        }
    }
    Ok(())
}

fn validate_expected_result<O>(
    fixture: &serde_json::Value,
    accepted_class: &str,
    validate: fn(&serde_json::Value) -> Result<O>,
    rejected_class: fn(O) -> Result<Option<&'static str>>,
    label: &str,
) -> Result<()> {
    debug_assert!(fixture.is_object());
    debug_assert!(!label.is_empty());

    let expected = &fixture["expected_result"];
    let expected_outcome = expected["outcome"].as_str().unwrap_or_default();
    let expected_class = expected["class"].as_str().unwrap_or_default();
    match rejected_class(validate(fixture)?)? {
        None if expected_outcome == "accepted" && expected_class == accepted_class => Ok(()),
        None => fail(format!("{label} acceptance did not match expected class")),
        Some(class) if expected_outcome == "rejected" && expected_class == class => Ok(()),
        Some(class) => fail(format!(
            "{label} rejected as {class}, expected {expected_class}"
        )),
    }
}
