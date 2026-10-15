use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S3PromotionFixtureOutcome {
    Accepted,
    Rejected { class: &'static str },
}

pub fn validate_s3_promotion_fixture(
    fixture: &serde_json::Value,
) -> Result<S3PromotionFixtureOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!S3_PROMOTION_SCHEMA.is_empty());

    if fixture["schema_version"] != S3_PROMOTION_SCHEMA {
        return fail("bad S3 promotion evidence schema");
    }
    if fixture["connector_id"] != "s3-object-store" {
        return fail("bad S3 promotion connector id");
    }
    if has_premature_production_field(fixture) {
        return Ok(S3PromotionFixtureOutcome::Rejected {
            class: "premature-support-fields",
        });
    }

    let serialized = serde_json::to_string(fixture).map_err(|e| e.to_string())?;
    let lowered = serialized.to_lowercase();
    if let Some(outcome) = s3_reject_raw_or_adjacent(fixture, &lowered) {
        return Ok(outcome);
    }
    if let Some(outcome) = s3_reject_target_or_artifacts(fixture) {
        return Ok(outcome);
    }
    Ok(S3PromotionFixtureOutcome::Accepted)
}

pub fn s3_reject_raw_or_adjacent(
    fixture: &serde_json::Value,
    lowered: &str,
) -> Option<S3PromotionFixtureOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!lowered.is_empty());

    if contains_any_marker(lowered, S3_PROMOTION_SECRET_MARKERS) {
        return Some(S3PromotionFixtureOutcome::Rejected {
            class: "raw-secret",
        });
    }
    if contains_any_marker(lowered, S3_PROMOTION_NAMESPACE_MARKERS) {
        return Some(S3PromotionFixtureOutcome::Rejected {
            class: "raw-namespace-object",
        });
    }
    let has_adjacent_claim = fixture.get("unsupported_adjacent_capabilities").is_some();
    let has_adjacent_marker = lowered.contains("data_lake_catalog_integration_sentinel")
        || lowered.contains("data_lake_supported=true");
    if has_adjacent_claim || has_adjacent_marker {
        return Some(S3PromotionFixtureOutcome::Rejected {
            class: "unsupported-adjacent-capability",
        });
    }
    None
}

pub fn s3_reject_target_or_artifacts(
    fixture: &serde_json::Value,
) -> Option<S3PromotionFixtureOutcome> {
    debug_assert!(fixture.is_object());

    if fixture["target"]["revision"] != S3_PROMOTION_TARGET_REVISION {
        return Some(S3PromotionFixtureOutcome::Rejected {
            class: "wrong-target",
        });
    }
    if fixture["target"]["environment"] != S3_PROMOTION_TARGET_ENVIRONMENT {
        return Some(S3PromotionFixtureOutcome::Rejected {
            class: "wrong-target",
        });
    }
    let Some(artifacts) = fixture["required_artifacts"].as_object() else {
        return Some(S3PromotionFixtureOutcome::Rejected {
            class: "missing-family",
        });
    };
    s3_reject_artifacts(artifacts)
}

pub fn s3_reject_artifacts(
    artifacts: &serde_json::Map<String, serde_json::Value>,
) -> Option<S3PromotionFixtureOutcome> {
    debug_assert!(!S3_REQUIRED_ARTIFACT_FAMILIES.is_empty());

    for family in S3_REQUIRED_ARTIFACT_FAMILIES {
        let Some(artifact) = artifacts.get(*family) else {
            return Some(S3PromotionFixtureOutcome::Rejected {
                class: "missing-family",
            });
        };
        if artifact["family_id"] != *family {
            return Some(S3PromotionFixtureOutcome::Rejected {
                class: "missing-family",
            });
        }
        let captured_at = artifact["captured_at"].as_str().unwrap_or_default();
        if !captured_at.ends_with('Z') || captured_at < S3_PROMOTION_NOT_BEFORE {
            return Some(S3PromotionFixtureOutcome::Rejected {
                class: "stale-evidence",
            });
        }
        let status = artifact["status"].as_str().unwrap_or_default();
        if status != "complete-synthetic-redacted" {
            return Some(S3PromotionFixtureOutcome::Rejected {
                class: "missing-family",
            });
        }
    }
    None
}

pub fn validate_s3_promotion_fixture_expectation(fixture: &serde_json::Value) -> Result<()> {
    debug_assert!(fixture.is_object());
    debug_assert!(!S3_PROMOTION_ACCEPTED_CLASS.is_empty());

    let expected = &fixture["expected_result"];
    let expected_outcome = expected["outcome"].as_str().unwrap_or_default();
    let expected_class = expected["class"].as_str().unwrap_or_default();
    match validate_s3_promotion_fixture(fixture)? {
        S3PromotionFixtureOutcome::Accepted => {
            if expected_outcome == "accepted" && expected_class == S3_PROMOTION_ACCEPTED_CLASS {
                Ok(())
            } else {
                fail("S3 promotion fixture acceptance did not match expected class")
            }
        }
        S3PromotionFixtureOutcome::Rejected { class } => {
            if expected_outcome == "rejected" && expected_class == class {
                Ok(())
            } else {
                fail(format!(
                    "S3 promotion fixture rejected as {class}, expected {expected_class}"
                ))
            }
        }
    }
}
