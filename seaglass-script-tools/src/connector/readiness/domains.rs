pub type Result<T> = crate::connector_script_checks::Result<T>;

const SUMMARY_SELF_TEST_ARG_COUNT: usize = 1;
const REQUIRED_DOMAIN_COUNT: usize = 6;
const MAX_DOMAIN_PLAN_ENTRIES: usize = 12;
const SPECIFIC_EVIDENCE_LABEL: &str = "connector-specific promotion evidence";
const SPECIFIC_EVIDENCE_SCRIPT: &str = "scripts/check-{connector}-production-promotion-evidence.sh";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    Catalog,
    SupportArtifacts,
    SpecificEvidence,
    PromotionBoundary,
    Summary,
    Matrix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    pub domain: Domain,
    pub label: &'static str,
    pub script: &'static str,
}

pub fn defaults() -> Vec<Spec> {
    vec![
        Spec {
            domain: Domain::Catalog,
            label: "planned connector catalog fixture",
            script: "scripts/check-production-connector-catalog-fixture.sh",
        },
        Spec {
            domain: Domain::SupportArtifacts,
            label: "connector support artifacts",
            script: "scripts/check-connector-support-artifacts.sh",
        },
        Spec {
            domain: Domain::SpecificEvidence,
            label: SPECIFIC_EVIDENCE_LABEL,
            script: SPECIFIC_EVIDENCE_SCRIPT,
        },
        Spec {
            domain: Domain::PromotionBoundary,
            label: "connector promotion boundary",
            script: "scripts/check-connector-promotion-boundary.sh",
        },
        Spec {
            domain: Domain::Summary,
            label: "connector readiness summary",
            script: "scripts/check-connector-readiness-summary.sh --self-test",
        },
        Spec {
            domain: Domain::Matrix,
            label: "connector readiness matrix",
            script: "scripts/check-connector-readiness-matrix.sh",
        },
    ]
}

pub fn validate(domains: &[Spec]) -> Result<()> {
    debug_assert!(domains.len() <= MAX_DOMAIN_PLAN_ENTRIES);
    debug_assert_eq!(required().len(), REQUIRED_DOMAIN_COUNT);

    for required in required() {
        let matches = domains
            .iter()
            .filter(|domain| domain.domain == *required)
            .count();
        if matches == 0 {
            return Err(format!("missing connector readiness domain: {required:?}"));
        }
        if matches > 1 {
            return Err(format!(
                "duplicate connector readiness domain: {required:?}"
            ));
        }
    }
    for domain in domains {
        if domain.label.trim().is_empty() {
            return Err(format!(
                "connector readiness domain {:?} missing label",
                domain.domain
            ));
        }
        if domain.script.trim().is_empty() {
            return Err(format!(
                "connector readiness domain {:?} missing script",
                domain.domain
            ));
        }
    }
    Ok(())
}

pub fn check() -> Result<()> {
    let domains = defaults();
    validate(&domains)?;
    for domain in domains {
        check_domain(domain.domain)?;
    }
    Ok(())
}

fn required() -> &'static [Domain] {
    &[
        Domain::Catalog,
        Domain::SupportArtifacts,
        Domain::SpecificEvidence,
        Domain::PromotionBoundary,
        Domain::Summary,
        Domain::Matrix,
    ]
}

fn check_domain(domain: Domain) -> Result<()> {
    match domain {
        Domain::Catalog => crate::connector_script_checks::check_production_catalog_fixture(),
        Domain::SupportArtifacts => crate::connector_script_checks::check_support_artifacts(),
        Domain::SpecificEvidence => check_specific_evidence(),
        Domain::PromotionBoundary => crate::connector_script_checks::check_promotion_boundary(),
        Domain::Summary => {
            crate::connector_script_checks::check_readiness_summary(&summary_self_test_args())
        }
        Domain::Matrix => crate::connector_script_checks::check_connector_readiness_matrix(),
    }
}

fn check_specific_evidence() -> Result<()> {
    crate::connector_script_checks::check_s3_promotion_evidence()?;
    crate::connector_script_checks::check_http_webhook_promotion_evidence(&[])?;
    crate::connector_script_checks::check_postgres_promotion_evidence(&[])?;
    Ok(())
}

fn summary_self_test_args() -> Vec<String> {
    let mut args = Vec::with_capacity(SUMMARY_SELF_TEST_ARG_COUNT);
    args.push("--self-test".to_string());
    args
}

#[cfg(test)]
mod tests;
