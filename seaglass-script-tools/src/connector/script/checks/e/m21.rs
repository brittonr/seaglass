use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S3PromotionReadiness {
    pub checker_status: &'static str,
    pub evidence_class: String,
    pub source_fixture: &'static str,
    pub production_supported: bool,
    pub eligible_for_promotion: bool,
    pub blocker_summary: String,
}

impl S3PromotionReadiness {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "checker_status": self.checker_status,
            "evidence_class": self.evidence_class,
            "source_fixture": self.source_fixture,
            "production_supported": self.production_supported,
            "eligible_for_promotion": self.eligible_for_promotion,
            "blocker_summary": self.blocker_summary,
        })
    }
}

pub fn s3_promotion_readiness_from_fixture(
    fixture: &serde_json::Value,
) -> Result<S3PromotionReadiness> {
    debug_assert!(fixture.is_object());
    debug_assert!(!S3_PROMOTION_ACCEPTED_CLASS.is_empty());

    let source_fixture = "docs/fixtures/s3-production-promotion-evidence.json";
    let is_non_promoting =
        boolv(fixture, "non_promoting") || boolv(&fixture["state"], "non_promoting");
    match validate_s3_promotion_fixture(fixture)? {
        S3PromotionFixtureOutcome::Accepted => {
            let has_production_label = boolv(fixture, "production_supported") && !is_non_promoting;
            let is_eligible_for_promotion =
                boolv(fixture, "eligible_for_promotion") && !is_non_promoting;
            let blocker_summary = if has_production_label || is_eligible_for_promotion {
                "S3 promotion evidence gate passed for the target revision and environment"
                    .to_owned()
            } else {
                "S3 promotion evidence checker accepted repo-owned redacted evidence; production support remains pending a support-label transition".to_owned()
            };
            Ok(S3PromotionReadiness {
                checker_status: "accepted",
                evidence_class: S3_PROMOTION_ACCEPTED_CLASS.to_owned(),
                source_fixture,
                production_supported: has_production_label,
                eligible_for_promotion: is_eligible_for_promotion,
                blocker_summary,
            })
        }
        S3PromotionFixtureOutcome::Rejected { class } => Ok(S3PromotionReadiness {
            checker_status: "failed-closed",
            evidence_class: class.to_owned(),
            source_fixture,
            production_supported: false,
            eligible_for_promotion: false,
            blocker_summary: format!(
                "S3 promotion evidence rejected as {class}; complete the S3 promotion evidence gate first"
            ),
        }),
    }
}

pub fn load_s3_promotion_readiness(root: &std::path::Path) -> Result<S3PromotionReadiness> {
    let fixture: serde_json::Value = serde_json::from_str(&read(
        root.join("docs/fixtures/s3-production-promotion-evidence.json"),
    )?)
    .map_err(|e| e.to_string())?;
    s3_promotion_readiness_from_fixture(&fixture)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpWebhookPromotionReadiness {
    pub checker_status: &'static str,
    pub evidence_class: String,
    pub source_fixture: &'static str,
    pub production_supported: bool,
    pub eligible_for_promotion: bool,
    pub blocker_summary: String,
}

impl HttpWebhookPromotionReadiness {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "checker_status": self.checker_status,
            "evidence_class": self.evidence_class,
            "source_fixture": self.source_fixture,
            "production_supported": self.production_supported,
            "eligible_for_promotion": self.eligible_for_promotion,
            "blocker_summary": self.blocker_summary,
        })
    }
}

pub fn http_webhook_promotion_readiness_from_fixture(
    fixture: &serde_json::Value,
) -> Result<HttpWebhookPromotionReadiness> {
    debug_assert!(fixture.is_object());
    debug_assert!(!HTTP_WEBHOOK_PROMOTION_ACCEPTED_CLASS.is_empty());

    let source_fixture = "docs/fixtures/http-webhook-production-promotion-evidence.json";
    let is_non_promoting =
        boolv(fixture, "non_promoting") || boolv(&fixture["state"], "non_promoting");
    match validate_http_webhook_promotion_fixture(fixture)? {
        HttpWebhookPromotionFixtureOutcome::Accepted => {
            let has_production_label = boolv(fixture, "production_supported") && !is_non_promoting;
            let is_eligible_for_promotion =
                boolv(fixture, "eligible_for_promotion") && !is_non_promoting;
            let blocker_summary = if has_production_label || is_eligible_for_promotion {
                "HTTP/webhook promotion evidence gate passed for the target revision and environment"
                    .to_owned()
            } else {
                "HTTP/webhook promotion evidence checker accepted repo-owned redacted evidence; production support remains pending a support-label transition".to_owned()
            };
            Ok(HttpWebhookPromotionReadiness {
                checker_status: "accepted",
                evidence_class: HTTP_WEBHOOK_PROMOTION_ACCEPTED_CLASS.to_owned(),
                source_fixture,
                production_supported: has_production_label,
                eligible_for_promotion: is_eligible_for_promotion,
                blocker_summary,
            })
        }
        HttpWebhookPromotionFixtureOutcome::Rejected { class } => {
            Ok(HttpWebhookPromotionReadiness {
                checker_status: "failed-closed",
                evidence_class: class.to_owned(),
                source_fixture,
                production_supported: false,
                eligible_for_promotion: false,
                blocker_summary: format!(
                    "HTTP/webhook promotion evidence rejected as {class}; complete the HTTP/webhook promotion evidence gate first"
                ),
            })
        }
    }
}

pub fn load_http_webhook_promotion_readiness(
    root: &std::path::Path,
) -> Result<HttpWebhookPromotionReadiness> {
    let fixture: serde_json::Value = serde_json::from_str(&read(
        root.join("docs/fixtures/http-webhook-production-promotion-evidence.json"),
    )?)
    .map_err(|e| e.to_string())?;
    http_webhook_promotion_readiness_from_fixture(&fixture)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostgresPromotionReadiness {
    pub checker_status: &'static str,
    pub evidence_class: String,
    pub source_fixture: &'static str,
    pub production_supported: bool,
    pub eligible_for_promotion: bool,
    pub blocker_summary: String,
}

impl PostgresPromotionReadiness {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "checker_status": self.checker_status,
            "evidence_class": self.evidence_class,
            "source_fixture": self.source_fixture,
            "production_supported": self.production_supported,
            "eligible_for_promotion": self.eligible_for_promotion,
            "blocker_summary": self.blocker_summary,
        })
    }
}

pub fn postgres_promotion_readiness_from_fixture(
    fixture: &serde_json::Value,
) -> Result<PostgresPromotionReadiness> {
    debug_assert!(fixture.is_object());
    debug_assert!(!POSTGRES_PROMOTION_ACCEPTED_CLASS.is_empty());

    let source_fixture = "docs/fixtures/postgres-database-production-promotion-evidence.json";
    let is_non_promoting =
        boolv(fixture, "non_promoting") || boolv(&fixture["state"], "non_promoting");
    match validate_postgres_promotion_fixture(fixture)? {
        PostgresPromotionFixtureOutcome::Accepted => {
            let has_production_label = boolv(fixture, "production_supported") && !is_non_promoting;
            let is_eligible_for_promotion =
                boolv(fixture, "eligible_for_promotion") && !is_non_promoting;
            let blocker_summary = if has_production_label || is_eligible_for_promotion {
                "Postgres promotion evidence gate passed for the target revision and environment"
                    .to_owned()
            } else {
                "Postgres promotion evidence checker accepted repo-owned redacted evidence; production support remains pending a support-label transition".to_owned()
            };
            Ok(PostgresPromotionReadiness {
                checker_status: "accepted",
                evidence_class: POSTGRES_PROMOTION_ACCEPTED_CLASS.to_owned(),
                source_fixture,
                production_supported: has_production_label,
                eligible_for_promotion: is_eligible_for_promotion,
                blocker_summary,
            })
        }
        PostgresPromotionFixtureOutcome::Rejected { class } => Ok(PostgresPromotionReadiness {
            checker_status: "failed-closed",
            evidence_class: class.to_owned(),
            source_fixture,
            production_supported: false,
            eligible_for_promotion: false,
            blocker_summary: format!(
                "Postgres promotion evidence rejected as {class}; complete the Postgres promotion evidence gate first"
            ),
        }),
    }
}

pub fn load_postgres_promotion_readiness(
    root: &std::path::Path,
) -> Result<PostgresPromotionReadiness> {
    let fixture: serde_json::Value = serde_json::from_str(&read(
        root.join("docs/fixtures/postgres-database-production-promotion-evidence.json"),
    )?)
    .map_err(|e| e.to_string())?;
    postgres_promotion_readiness_from_fixture(&fixture)
}

pub fn validate_readiness_summary_json(v: &serde_json::Value) -> Result<()> {
    crate::connector_readiness_summary_checks::validate_json(v)
}
