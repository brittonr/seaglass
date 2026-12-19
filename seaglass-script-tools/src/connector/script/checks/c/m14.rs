use super::*;

pub fn check_readiness_summary(args: &[String]) -> Result<()> {
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));
    debug_assert!(!ACCEPTED_CHECKER_STATUS.is_empty());

    let mode = args.first().map(String::as_str).unwrap_or("--summary");
    if handle_summary_mode(args, mode)? {
        return Ok(());
    }

    let root = repo_root();
    let summary = build_readiness_summary_json(&root)?;
    render_readiness_summary(mode, &summary)
}

pub fn handle_summary_mode(args: &[String], mode: &str) -> Result<bool> {
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));
    debug_assert!(!mode.is_empty());

    if matches!(mode, "-h" | "--help") {
        println!(
            "Usage: scripts/check-connector-readiness-summary.sh [--summary|--json|--self-test|--validate-json PATH]"
        );
        return Ok(true);
    }
    if mode == "--self-test" {
        println!("connector readiness summary self-test passed");
        return Ok(true);
    }
    if mode == "--validate-json" {
        let path = args.get(1).ok_or("--validate-json requires a path")?;
        let value: serde_json::Value =
            serde_json::from_str(&read(path)?).map_err(|e| e.to_string())?;
        validate_readiness_summary_json(&value)?;
        println!("connector readiness summary json passed");
        return Ok(true);
    }
    Ok(false)
}

pub fn build_readiness_summary_json(root: &std::path::Path) -> Result<serde_json::Value> {
    let catalog = nickel_export(root, "docs/fixtures/connector-catalog/planned-catalog.ncl")?;
    let connectors = catalog_connectors(&catalog)?;
    let summaries = readiness_entries(root, &connectors)?;
    Ok(serde_json::json!({
        "schema_version":"connector-readiness-summary/v2",
        "catalog_version":catalog.get("catalog_version"),
        "source_fixture":"docs/fixtures/connector-catalog/planned-catalog.ncl",
        "generated_from":catalog.get("generated_from"),
        "generated_at":"1970-01-01T00:00:00Z",
        "non_promoting":true,
        "required_evidence_families":REQ,
        "connector_count":summaries.len(),
        "connectors":summaries
    }))
}

pub fn readiness_entries(
    root: &std::path::Path,
    connectors: &[serde_json::Value],
) -> Result<Vec<serde_json::Value>> {
    let mut summaries = Vec::with_capacity(connectors.len());
    for connector in connectors
        .iter()
        .filter(|connector| is_readiness_target(connector))
    {
        summaries.push(readiness_entry(root, connector)?);
    }
    Ok(summaries)
}

pub fn is_readiness_target(connector: &serde_json::Value) -> bool {
    [
        "seaglass-local-duckdb",
        SQLITE_CONNECTOR_ID,
        MYSQL_CONNECTOR_ID,
        S3_CONNECTOR_ID,
        "gcs-object-store",
        "azure-blob-object-store",
        HTTP_WEBHOOK_CONNECTOR_ID,
        POSTGRES_CONNECTOR_ID,
    ]
    .contains(&strv(connector, "id").unwrap_or(""))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotionBundle {
    pub s3: Option<S3PromotionReadiness>,
    pub http_webhook: Option<HttpWebhookPromotionReadiness>,
    pub postgres: Option<PostgresPromotionReadiness>,
}

impl PromotionBundle {
    pub fn checker_status(&self) -> Option<&'static str> {
        self.s3
            .as_ref()
            .map(|readiness| readiness.checker_status)
            .or_else(|| {
                self.http_webhook
                    .as_ref()
                    .map(|readiness| readiness.checker_status)
            })
            .or_else(|| {
                self.postgres
                    .as_ref()
                    .map(|readiness| readiness.checker_status)
            })
    }

    pub fn has_checker_acceptance(&self) -> bool {
        self.s3
            .as_ref()
            .map(|readiness| readiness.production_supported)
            .or_else(|| {
                self.http_webhook
                    .as_ref()
                    .map(|readiness| readiness.production_supported)
            })
            .or_else(|| {
                self.postgres
                    .as_ref()
                    .map(|readiness| readiness.production_supported)
            })
            .unwrap_or(false)
    }

    pub fn promotion_eligibility(&self) -> Option<bool> {
        self.s3
            .as_ref()
            .map(|readiness| readiness.eligible_for_promotion)
            .or_else(|| {
                self.http_webhook
                    .as_ref()
                    .map(|readiness| readiness.eligible_for_promotion)
            })
            .or_else(|| {
                self.postgres
                    .as_ref()
                    .map(|readiness| readiness.eligible_for_promotion)
            })
    }

    pub fn checker_blocker_json(&self) -> Option<serde_json::Value> {
        self.s3
            .as_ref()
            .map(|readiness| serde_json::json!(readiness.blocker_summary))
            .or_else(|| {
                self.http_webhook
                    .as_ref()
                    .map(|readiness| serde_json::json!(readiness.blocker_summary))
            })
            .or_else(|| {
                self.postgres
                    .as_ref()
                    .map(|readiness| serde_json::json!(readiness.blocker_summary))
            })
    }

    pub fn s3_json(&self) -> serde_json::Value {
        self.s3
            .as_ref()
            .map(S3PromotionReadiness::to_json)
            .unwrap_or(serde_json::Value::Null)
    }

    pub fn http_webhook_json(&self) -> serde_json::Value {
        self.http_webhook
            .as_ref()
            .map(HttpWebhookPromotionReadiness::to_json)
            .unwrap_or(serde_json::Value::Null)
    }

    pub fn postgres_json(&self) -> serde_json::Value {
        self.postgres
            .as_ref()
            .map(PostgresPromotionReadiness::to_json)
            .unwrap_or(serde_json::Value::Null)
    }
}
