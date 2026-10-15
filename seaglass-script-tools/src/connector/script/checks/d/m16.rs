use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostgresPromotionFixtureOutcome {
    Accepted,
    Rejected { class: &'static str },
}

pub fn validate_postgres_promotion_fixture(
    fixture: &serde_json::Value,
) -> Result<PostgresPromotionFixtureOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!POSTGRES_PROMOTION_SCHEMA.is_empty());

    if fixture["schema_version"] != POSTGRES_PROMOTION_SCHEMA {
        return fail("bad Postgres promotion evidence schema");
    }
    if fixture["connector_id"] != "postgres-database" {
        return fail("bad Postgres promotion connector id");
    }
    if has_premature_production_field(fixture) {
        return Ok(PostgresPromotionFixtureOutcome::Rejected {
            class: "premature-support-fields",
        });
    }

    let serialized = serde_json::to_string(fixture).map_err(|e| e.to_string())?;
    let lowered = serialized.to_lowercase();
    if let Some(outcome) = postgres_reject_raw_or_authority(fixture, &lowered) {
        return Ok(outcome);
    }
    if let Some(outcome) = postgres_reject_target_or_artifacts(fixture) {
        return Ok(outcome);
    }
    if let Some(outcome) = postgres_reject_transaction_sla(fixture) {
        return Ok(outcome);
    }
    if let Some(outcome) = postgres_reject_contract_drift(fixture) {
        return Ok(outcome);
    }
    Ok(PostgresPromotionFixtureOutcome::Accepted)
}

pub fn has_premature_production_field(fixture: &serde_json::Value) -> bool {
    boolv(fixture, "production_supported") || boolv(&fixture["state"], "production_supported")
}

pub fn postgres_reject_raw_or_authority(
    fixture: &serde_json::Value,
    lowered: &str,
) -> Option<PostgresPromotionFixtureOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!lowered.is_empty());

    if contains_any_marker(lowered, POSTGRES_PROMOTION_RAW_MARKERS) {
        return Some(PostgresPromotionFixtureOutcome::Rejected {
            class: "raw-authority-material",
        });
    }
    if postgres_has_cdc_surface(fixture, lowered) {
        return Some(PostgresPromotionFixtureOutcome::Rejected {
            class: "unsupported-cdc-logical-replication",
        });
    }
    if postgres_has_arbitrary_sql_surface(fixture, lowered) {
        return Some(PostgresPromotionFixtureOutcome::Rejected {
            class: "arbitrary-sql",
        });
    }
    if postgres_has_broad_catalog_surface(fixture, lowered) {
        return Some(PostgresPromotionFixtureOutcome::Rejected {
            class: "broad-catalog-scan",
        });
    }
    None
}

pub fn postgres_has_cdc_surface(fixture: &serde_json::Value, lowered: &str) -> bool {
    let has_policy = boolv(
        &fixture["authority_policy"],
        "allow_cdc_logical_replication",
    );
    let has_marker = lowered.contains("logical_replication_supported=true")
        || lowered.contains("cdc_supported=true");
    has_policy || has_marker
}

pub fn postgres_has_arbitrary_sql_surface(fixture: &serde_json::Value, lowered: &str) -> bool {
    let has_policy = boolv(&fixture["authority_policy"], "allow_arbitrary_sql")
        || boolv(&fixture["authority_policy"], "allow_ddl_dcl_admin");
    let has_marker =
        lowered.contains("arbitrary_sql_supported=true") || lowered.contains("ddl_supported=true");
    has_policy || has_marker
}

pub fn postgres_has_broad_catalog_surface(fixture: &serde_json::Value, lowered: &str) -> bool {
    let has_policy = boolv(&fixture["authority_policy"], "allow_broad_catalog_scans")
        || boolv(&fixture["authority_policy"], "allow_default_live_network");
    has_policy || lowered.contains("broad_catalog_scan_supported=true")
}

pub fn postgres_reject_target_or_artifacts(
    fixture: &serde_json::Value,
) -> Option<PostgresPromotionFixtureOutcome> {
    debug_assert!(fixture.is_object());

    if fixture["target"]["revision"] != POSTGRES_PROMOTION_TARGET_REVISION {
        return Some(PostgresPromotionFixtureOutcome::Rejected {
            class: "stale-target-scope",
        });
    }
    if fixture["target"]["environment"] != POSTGRES_PROMOTION_TARGET_ENVIRONMENT {
        return Some(PostgresPromotionFixtureOutcome::Rejected {
            class: "stale-target-scope",
        });
    }
    let Some(artifacts) = fixture["required_artifacts"].as_object() else {
        return Some(PostgresPromotionFixtureOutcome::Rejected {
            class: "missing-family",
        });
    };
    postgres_reject_artifacts(artifacts)
}

pub fn postgres_reject_artifacts(
    artifacts: &serde_json::Map<String, serde_json::Value>,
) -> Option<PostgresPromotionFixtureOutcome> {
    debug_assert!(!POSTGRES_REQUIRED_EVIDENCE_FAMILIES.is_empty());

    for family in POSTGRES_REQUIRED_EVIDENCE_FAMILIES {
        let Some(artifact) = artifacts.get(*family) else {
            return Some(PostgresPromotionFixtureOutcome::Rejected {
                class: "missing-family",
            });
        };
        if artifact["family_id"] != *family {
            return Some(PostgresPromotionFixtureOutcome::Rejected {
                class: "missing-family",
            });
        }
        let captured_at = artifact["captured_at"].as_str().unwrap_or_default();
        if !captured_at.ends_with('Z') || captured_at < POSTGRES_PROMOTION_NOT_BEFORE {
            return Some(PostgresPromotionFixtureOutcome::Rejected {
                class: "stale-target-scope",
            });
        }
        if artifact["status"] != POSTGRES_PROMOTION_ACCEPTED_CLASS {
            return Some(PostgresPromotionFixtureOutcome::Rejected {
                class: "missing-family",
            });
        }
    }
    None
}

pub fn postgres_reject_transaction_sla(
    fixture: &serde_json::Value,
) -> Option<PostgresPromotionFixtureOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!POSTGRES_TRANSACTION_SLA_TEXT_FIELDS.is_empty());

    let transaction_sla = &fixture["transaction_sla_envelope"];
    for field in POSTGRES_TRANSACTION_SLA_TEXT_FIELDS {
        if transaction_sla
            .get(field)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .is_empty()
        {
            return Some(PostgresPromotionFixtureOutcome::Rejected {
                class: "missing-transaction-sla",
            });
        }
    }
    if !postgres_write_modes_are_valid(transaction_sla) {
        return Some(PostgresPromotionFixtureOutcome::Rejected {
            class: "missing-transaction-sla",
        });
    }
    for limit in ["max_rows", "max_bytes"] {
        if transaction_sla[limit].as_u64().unwrap_or_default() == 0 {
            return Some(PostgresPromotionFixtureOutcome::Rejected {
                class: "missing-transaction-sla",
            });
        }
    }
    if transaction_sla["captured_at"].as_str().unwrap_or_default() < POSTGRES_PROMOTION_NOT_BEFORE {
        return Some(PostgresPromotionFixtureOutcome::Rejected {
            class: "stale-target-scope",
        });
    }
    None
}

pub const POSTGRES_TRANSACTION_SLA_TEXT_FIELDS: &[&str] = &[
    "owner",
    "captured_at",
    "freshness_policy",
    "transaction_mode",
    "timeout_policy",
    "retry_backoff_policy",
    "idempotency_policy",
    "rollback_policy",
    "slo_sla_metadata_hash",
    "schema_hash_policy",
];

pub fn postgres_write_modes_are_valid(transaction_sla: &serde_json::Value) -> bool {
    let write_modes = transaction_sla["approved_write_modes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let has_modes = !write_modes.is_empty();
    let has_only_allowed_modes = write_modes
        .iter()
        .all(|mode| ["append", "overwrite", "upsert"].contains(&mode.as_str().unwrap_or_default()));
    has_modes && has_only_allowed_modes
}

pub fn postgres_reject_contract_drift(
    fixture: &serde_json::Value,
) -> Option<PostgresPromotionFixtureOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!POSTGRES_PROMOTION_NOT_BEFORE.is_empty());

    for contract_key in [
        "schema_discovery_contract",
        "source_incrementality_contract",
        "sink_write_transaction_contract",
    ] {
        let contract = &fixture[contract_key];
        let expected_hash = contract["expected_hash"].as_str().unwrap_or_default();
        let observed_hash = contract["observed_hash"].as_str().unwrap_or_default();
        let captured_at = contract["captured_at"].as_str().unwrap_or_default();
        if expected_hash.is_empty() || observed_hash.is_empty() {
            return Some(PostgresPromotionFixtureOutcome::Rejected {
                class: "schema-source-sink-drift",
            });
        }
        if expected_hash != observed_hash || captured_at < POSTGRES_PROMOTION_NOT_BEFORE {
            return Some(PostgresPromotionFixtureOutcome::Rejected {
                class: "schema-source-sink-drift",
            });
        }
    }
    None
}
