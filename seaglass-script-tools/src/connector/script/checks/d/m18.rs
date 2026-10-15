use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpWebhookPromotionFixtureOutcome {
    Accepted,
    Rejected { class: &'static str },
}

pub fn validate_http_webhook_promotion_fixture(
    fixture: &serde_json::Value,
) -> Result<HttpWebhookPromotionFixtureOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!HTTP_WEBHOOK_PROMOTION_SCHEMA.is_empty());

    if fixture["schema_version"] != HTTP_WEBHOOK_PROMOTION_SCHEMA {
        return fail("bad HTTP/webhook promotion evidence schema");
    }
    if fixture["connector_id"] != "http-webhook" {
        return fail("bad HTTP/webhook promotion connector id");
    }
    if has_premature_production_field(fixture) {
        return Ok(HttpWebhookPromotionFixtureOutcome::Rejected {
            class: "premature-support-fields",
        });
    }

    let serialized = serde_json::to_string(fixture).map_err(|e| e.to_string())?;
    let lowered = serialized.to_lowercase();
    if let Some(outcome) = http_webhook_reject_raw_or_surface(fixture, &lowered) {
        return Ok(outcome);
    }
    if let Some(outcome) = http_webhook_reject_target_or_artifacts(fixture) {
        return Ok(outcome);
    }
    if let Some(outcome) = http_webhook_reject_response_contracts(fixture) {
        return Ok(outcome);
    }
    Ok(HttpWebhookPromotionFixtureOutcome::Accepted)
}

pub fn http_webhook_reject_raw_or_surface(
    fixture: &serde_json::Value,
    lowered: &str,
) -> Option<HttpWebhookPromotionFixtureOutcome> {
    if contains_any_marker(lowered, HTTP_WEBHOOK_PROMOTION_RAW_MARKERS) {
        return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
            class: "raw-authority-material",
        });
    }
    if http_webhook_has_blocked_surface(fixture, lowered) {
        return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
            class: "unsupported-surface-claim",
        });
    }
    None
}

pub fn http_webhook_has_blocked_surface(fixture: &serde_json::Value, lowered: &str) -> bool {
    let authority = &fixture["authority_policy"];
    let has_blocked_policy = fixture.get("unsupported_surfaces_claimed").is_some()
        || boolv(authority, "allow_arbitrary_url")
        || boolv(authority, "allow_broad_internet_egress")
        || boolv(authority, "allow_scraping")
        || boolv(authority, "allow_public_inbound_webhook_server");
    let has_blocked_marker = lowered.contains("exactly_once_supported=true")
        || lowered.contains("production_streaming_supported=true");
    has_blocked_policy || has_blocked_marker
}

pub fn http_webhook_reject_target_or_artifacts(
    fixture: &serde_json::Value,
) -> Option<HttpWebhookPromotionFixtureOutcome> {
    debug_assert!(fixture.is_object());

    if fixture["target"]["revision"] != HTTP_WEBHOOK_PROMOTION_TARGET_REVISION {
        return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
            class: "wrong-target",
        });
    }
    if fixture["target"]["environment"] != HTTP_WEBHOOK_PROMOTION_TARGET_ENVIRONMENT {
        return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
            class: "wrong-target",
        });
    }
    let Some(artifacts) = fixture["required_artifacts"].as_object() else {
        return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
            class: "missing-family",
        });
    };
    http_webhook_reject_artifacts(artifacts)
}

pub fn http_webhook_reject_artifacts(
    artifacts: &serde_json::Map<String, serde_json::Value>,
) -> Option<HttpWebhookPromotionFixtureOutcome> {
    debug_assert!(!HTTP_WEBHOOK_REQUIRED_EVIDENCE_FAMILIES.is_empty());

    for family in HTTP_WEBHOOK_REQUIRED_EVIDENCE_FAMILIES {
        let Some(artifact) = artifacts.get(*family) else {
            return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
                class: "missing-family",
            });
        };
        if artifact["family_id"] != *family {
            return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
                class: "missing-family",
            });
        }
        let captured_at = artifact["captured_at"].as_str().unwrap_or_default();
        if !captured_at.ends_with('Z') || captured_at < HTTP_WEBHOOK_PROMOTION_NOT_BEFORE {
            return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
                class: "stale-evidence",
            });
        }
        if artifact["status"] != HTTP_WEBHOOK_PROMOTION_ACCEPTED_CLASS {
            return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
                class: "missing-family",
            });
        }
    }
    None
}

pub const HTTP_WEBHOOK_CONTRACT_TEXT_FIELDS: &[&str] = &[
    "contract_id",
    "template_id",
    "endpoint_id",
    "response_shape_id",
    "envelope",
    "schema_hash",
    "status_policy",
    "content_type",
    "pagination_mode",
    "drift_policy",
    "owner",
    "captured_at",
];

pub fn http_webhook_reject_response_contracts(
    fixture: &serde_json::Value,
) -> Option<HttpWebhookPromotionFixtureOutcome> {
    debug_assert!(fixture.is_object());

    let Some(contracts) = fixture["response_contracts"].as_array() else {
        return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
            class: "missing-response-contract",
        });
    };
    if contracts.is_empty() {
        return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
            class: "missing-response-contract",
        });
    }
    for contract in contracts {
        if let Some(outcome) = http_webhook_reject_contract(contract) {
            return Some(outcome);
        }
    }
    None
}

pub fn http_webhook_reject_contract(
    contract: &serde_json::Value,
) -> Option<HttpWebhookPromotionFixtureOutcome> {
    debug_assert!(contract.is_object());
    debug_assert!(!HTTP_WEBHOOK_CONTRACT_TEXT_FIELDS.is_empty());

    for field in HTTP_WEBHOOK_CONTRACT_TEXT_FIELDS {
        if contract
            .get(field)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .is_empty()
        {
            return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
                class: "missing-response-contract",
            });
        }
    }
    if http_webhook_contract_drifted(contract) {
        return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
            class: "response-contract-drift",
        });
    }
    let captured_at = contract["captured_at"].as_str().unwrap_or_default();
    if !captured_at.ends_with('Z') || captured_at < HTTP_WEBHOOK_PROMOTION_NOT_BEFORE {
        return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
            class: "stale-evidence",
        });
    }
    if !["none", "page_token", "cursor"]
        .contains(&contract["pagination_mode"].as_str().unwrap_or_default())
    {
        return Some(HttpWebhookPromotionFixtureOutcome::Rejected {
            class: "unsupported-pagination-or-streaming",
        });
    }
    None
}

pub fn http_webhook_contract_drifted(contract: &serde_json::Value) -> bool {
    debug_assert!(contract.is_object());

    let has_hash_drift = contract["schema_hash"].as_str().unwrap_or_default()
        != contract["observed_schema_hash"]
            .as_str()
            .unwrap_or_default();
    let has_shape_drift = contract["envelope"].as_str().unwrap_or_default()
        != contract["observed_envelope"].as_str().unwrap_or_default()
        || contract["content_type"].as_str().unwrap_or_default()
            != contract["observed_content_type"]
                .as_str()
                .unwrap_or_default()
        || contract["pagination_mode"].as_str().unwrap_or_default()
            != contract["observed_pagination_mode"]
                .as_str()
                .unwrap_or_default();
    let max_rows = contract["max_rows"].as_u64().unwrap_or_default();
    let observed_rows = contract["observed_rows"].as_u64().unwrap_or_default();
    let max_bytes = contract["max_shaped_bytes"].as_u64().unwrap_or_default();
    let observed_bytes = contract["observed_shaped_bytes"]
        .as_u64()
        .unwrap_or_default();
    let has_boundary_drift =
        max_rows == 0 || max_bytes == 0 || observed_rows > max_rows || observed_bytes > max_bytes;
    has_hash_drift || has_shape_drift || has_boundary_drift
}
