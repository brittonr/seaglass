use super::*;

pub fn validate_http_webhook_promotion_fixture_expectation(
    fixture: &serde_json::Value,
) -> Result<()> {
    debug_assert!(fixture.is_object());
    debug_assert!(!HTTP_WEBHOOK_PROMOTION_ACCEPTED_CLASS.is_empty());

    let expected = &fixture["expected_result"];
    let expected_outcome = expected["outcome"].as_str().unwrap_or_default();
    let expected_class = expected["class"].as_str().unwrap_or_default();
    match validate_http_webhook_promotion_fixture(fixture)? {
        HttpWebhookPromotionFixtureOutcome::Accepted => {
            if expected_outcome == "accepted"
                && expected_class == HTTP_WEBHOOK_PROMOTION_ACCEPTED_CLASS
            {
                Ok(())
            } else {
                fail("HTTP/webhook promotion fixture acceptance did not match expected class")
            }
        }
        HttpWebhookPromotionFixtureOutcome::Rejected { class } => {
            if expected_outcome == "rejected" && expected_class == class {
                Ok(())
            } else {
                fail(format!(
                    "HTTP/webhook promotion fixture rejected as {class}, expected {expected_class}"
                ))
            }
        }
    }
}

#[cfg(test)]
#[cfg(test)]
pub fn validate_http_webhook_promotion_corpus_manifest(root: &std::path::Path) -> Result<()> {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let manifest_path =
        root.join("docs/fixtures/http-webhook-production-promotion-corpus/manifest.json");
    let manifest: serde_json::Value =
        serde_json::from_str(&read(&manifest_path)?).map_err(|e| e.to_string())?;
    if manifest["schema_version"] != HTTP_WEBHOOK_PROMOTION_CORPUS_SCHEMA {
        return fail("bad HTTP/webhook promotion fixture corpus schema");
    }
    for family in HTTP_WEBHOOK_REQUIRED_EVIDENCE_FAMILIES {
        let is_listed = manifest["required_artifact_families"]
            .as_array()
            .map(|families| families.iter().any(|value| value == *family))
            .unwrap_or(false);
        if !is_listed {
            return fail(format!(
                "missing HTTP/webhook promotion corpus family: {family}"
            ));
        }
    }
    let fixtures = manifest["fixtures"]
        .as_array()
        .ok_or_else(|| "HTTP/webhook promotion corpus manifest missing fixtures".to_string())?;
    for fixture_ref in fixtures {
        let path = fixture_ref["path"]
            .as_str()
            .ok_or_else(|| "HTTP/webhook promotion corpus fixture missing path".to_string())?;
        let fixture: serde_json::Value =
            serde_json::from_str(&read(root.join(path))?).map_err(|e| e.to_string())?;
        if fixture["fixture_id"] != fixture_ref["fixture_id"] {
            return fail(format!(
                "HTTP/webhook promotion corpus fixture id mismatch: {path}"
            ));
        }
        validate_http_webhook_promotion_fixture_expectation(&fixture)?;
        let expected_class = fixture_ref["expected_class"].as_str().unwrap_or_default();
        if fixture["expected_result"]["class"] != expected_class {
            return fail(format!(
                "HTTP/webhook promotion corpus expected class mismatch: {path}"
            ));
        }
    }
    Ok(())
}

pub fn check_http_webhook_promotion_evidence(args: &[String]) -> Result<()> {
    crate::connector_promotion_evidence_checks::check_http_webhook(&repo_root(), args)
}
