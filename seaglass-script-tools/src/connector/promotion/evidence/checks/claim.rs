use super::*;

pub(super) fn postgres_identity(fixture: &serde_json::Value) -> Result<()> {
    debug_assert!(fixture.is_object());
    debug_assert!(!POSTGRES_CONNECTOR_ID.is_empty());

    if fixture["schema_version"] != POSTGRES_PROMOTION_SCHEMA {
        return fail("bad Postgres promotion evidence schema");
    }
    if fixture["connector_id"] != POSTGRES_CONNECTOR_ID {
        return fail("bad Postgres promotion connector id");
    }
    Ok(())
}

pub(super) fn http_identity(fixture: &serde_json::Value) -> Result<()> {
    debug_assert!(fixture.is_object());
    debug_assert!(!HTTP_WEBHOOK_CONNECTOR_ID.is_empty());

    if fixture["schema_version"] != HTTP_WEBHOOK_PROMOTION_SCHEMA {
        return fail("bad HTTP/webhook promotion evidence schema");
    }
    if fixture["connector_id"] != HTTP_WEBHOOK_CONNECTOR_ID {
        return fail("bad HTTP/webhook promotion connector id");
    }
    Ok(())
}

pub(super) fn s3_identity(fixture: &serde_json::Value) -> Result<()> {
    debug_assert!(fixture.is_object());
    debug_assert!(!S3_CONNECTOR_ID.is_empty());

    if fixture["schema_version"] != S3_PROMOTION_SCHEMA {
        return fail("bad S3 promotion evidence schema");
    }
    if fixture["connector_id"] != S3_CONNECTOR_ID {
        return fail("bad S3 promotion connector id");
    }
    Ok(())
}

pub(super) fn postgres_rejection(
    fixture: &serde_json::Value,
    lowered: &str,
) -> Option<PostgresOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!lowered.is_empty());

    if production_present(fixture) {
        return Some(rejected_postgres("premature-support-fields"));
    }
    if contains_any(lowered, POSTGRES_RAW_AUTHORITY_MARKERS) {
        return Some(rejected_postgres("raw-authority-material"));
    }
    if postgres_claims_cdc(fixture, lowered) {
        return Some(rejected_postgres("unsupported-cdc-logical-replication"));
    }
    if postgres_claims_arbitrary_sql(fixture, lowered) {
        return Some(rejected_postgres("arbitrary-sql"));
    }
    if postgres_claims_broad_catalog(fixture, lowered) {
        return Some(rejected_postgres("broad-catalog-scan"));
    }
    if !target_matches(fixture, POSTGRES_PROMOTION_TARGET_REVISION) {
        return Some(rejected_postgres("stale-target-scope"));
    }
    None
}

pub(super) fn http_rejection(fixture: &serde_json::Value, lowered: &str) -> Option<HttpOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!lowered.is_empty());

    if production_present(fixture) {
        return Some(rejected_http("premature-support-fields"));
    }
    if contains_any(lowered, HTTP_WEBHOOK_RAW_AUTHORITY_MARKERS) {
        return Some(rejected_http("raw-authority-material"));
    }
    if http_claims_unsupported_surface(fixture, lowered) {
        return Some(rejected_http("unsupported-surface-claim"));
    }
    if !target_matches(fixture, HTTP_WEBHOOK_PROMOTION_TARGET_REVISION) {
        return Some(rejected_http("wrong-target"));
    }
    None
}

pub(super) fn s3_rejection(fixture: &serde_json::Value, lowered: &str) -> Option<S3Outcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!lowered.is_empty());

    if production_present(fixture) {
        return Some(S3Outcome::Rejected {
            class: "premature-support-fields",
        });
    }
    if contains_any(lowered, S3_RAW_SECRET_MARKERS) {
        return Some(S3Outcome::Rejected {
            class: "raw-secret",
        });
    }
    if contains_any(lowered, S3_RAW_NAMESPACE_MARKERS) {
        return Some(S3Outcome::Rejected {
            class: "raw-namespace-object",
        });
    }
    if s3_claims_unsupported_adjacent(fixture, lowered) {
        return Some(S3Outcome::Rejected {
            class: "unsupported-adjacent-capability",
        });
    }
    if !target_matches(fixture, S3_PROMOTION_TARGET_REVISION) {
        return Some(S3Outcome::Rejected {
            class: "wrong-target",
        });
    }
    None
}

fn postgres_claims_cdc(fixture: &serde_json::Value, lowered: &str) -> bool {
    let policy = &fixture["authority_policy"];
    let has_allowed_cdc = boolv(policy, "allow_cdc_logical_replication");
    let has_logical_marker = lowered.contains("logical_replication_supported=true");
    let has_cdc_marker = lowered.contains("cdc_supported=true");
    has_allowed_cdc || has_logical_marker || has_cdc_marker
}

fn postgres_claims_arbitrary_sql(fixture: &serde_json::Value, lowered: &str) -> bool {
    let policy = &fixture["authority_policy"];
    let has_arbitrary_allowed = boolv(policy, "allow_arbitrary_sql");
    let has_admin_allowed = boolv(policy, "allow_ddl_dcl_admin");
    let has_arbitrary_marker = lowered.contains("arbitrary_sql_supported=true");
    let has_ddl_marker = lowered.contains("ddl_supported=true");
    has_arbitrary_allowed || has_admin_allowed || has_arbitrary_marker || has_ddl_marker
}

fn postgres_claims_broad_catalog(fixture: &serde_json::Value, lowered: &str) -> bool {
    let policy = &fixture["authority_policy"];
    let has_broad_allowed = boolv(policy, "allow_broad_catalog_scans");
    let has_network_allowed = boolv(policy, "allow_default_live_network");
    let has_broad_marker = lowered.contains("broad_catalog_scan_supported=true");
    has_broad_allowed || has_network_allowed || has_broad_marker
}

fn http_claims_unsupported_surface(fixture: &serde_json::Value, lowered: &str) -> bool {
    let policy = &fixture["authority_policy"];
    let has_listed_surface = fixture.get("unsupported_surfaces_claimed").is_some();
    let has_arbitrary_url = boolv(policy, "allow_arbitrary_url");
    let has_broad_egress = boolv(policy, "allow_broad_internet_egress");
    let has_scraping = boolv(policy, "allow_scraping");
    let has_inbound_server = boolv(policy, "allow_public_inbound_webhook_server");
    let has_exactly_once = lowered.contains("exactly_once_supported=true");
    let has_streaming = lowered.contains("production_streaming_supported=true");
    has_listed_surface
        || has_arbitrary_url
        || has_broad_egress
        || has_scraping
        || has_inbound_server
        || has_exactly_once
        || has_streaming
}

fn s3_claims_unsupported_adjacent(fixture: &serde_json::Value, lowered: &str) -> bool {
    let has_listed_capability = fixture.get("unsupported_adjacent_capabilities").is_some();
    let has_catalog_marker = lowered.contains("data_lake_catalog_integration_sentinel");
    let has_data_lake_marker = lowered.contains("data_lake_supported=true");
    has_listed_capability || has_catalog_marker || has_data_lake_marker
}

fn target_matches(fixture: &serde_json::Value, revision: &str) -> bool {
    let has_revision = fixture["target"]["revision"] == revision;
    let has_environment = fixture["target"]["environment"] == TARGET_ENVIRONMENT;
    has_revision && has_environment
}

fn production_present(fixture: &serde_json::Value) -> bool {
    let has_top_claim = boolv(fixture, "production_supported");
    let has_state_claim = boolv(&fixture["state"], "production_supported");
    has_top_claim || has_state_claim
}

pub(super) fn no_premature(fixture: &serde_json::Value, message: &str) -> Result<()> {
    debug_assert!(fixture.is_object());
    debug_assert!(!message.is_empty());

    if production_present(fixture) {
        return fail(message);
    }
    Ok(())
}

pub(super) fn lowered_text(fixture: &serde_json::Value) -> Result<String> {
    debug_assert!(fixture.is_object());
    debug_assert!(fixture.get("schema_version").is_some());

    serde_json::to_string(fixture)
        .map_err(|e| e.to_string())
        .map(|text| text.to_lowercase())
}

pub(super) fn read_json(root: &std::path::Path, fixture_path: &str) -> Result<serde_json::Value> {
    let path = root.join(fixture_path);
    serde_json::from_str(&read(&path)?).map_err(|e| e.to_string())
}
pub(super) fn rejected_postgres(class: &'static str) -> PostgresOutcome {
    PostgresOutcome::Rejected { class }
}

pub(super) fn rejected_http(class: &'static str) -> HttpOutcome {
    HttpOutcome::Rejected { class }
}

fn contains_any(text: &str, markers: &[&str]) -> bool {
    markers.iter().any(|marker| text.contains(marker))
}

fn read(path: impl AsRef<std::path::Path>) -> Result<String> {
    let p = path.as_ref();
    std::fs::read_to_string(p).map_err(|e| format!("could not read {}: {e}", p.display()))
}

pub(super) fn boolv(value: &serde_json::Value, key: &str) -> bool {
    value
        .get(key)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}
