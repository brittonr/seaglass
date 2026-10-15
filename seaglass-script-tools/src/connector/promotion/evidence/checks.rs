// r[impl plugin-system.http-webhook-production-promotion-evidence-prerequisite]
// r[verify plugin-system.http-webhook-production-promotion-evidence-prerequisite.target-scope]
// r[verify plugin-system.http-webhook-production-promotion-evidence-prerequisite.complete-evidence]
// r[verify plugin-system.http-webhook-production-promotion-evidence-prerequisite.fail-closed]
// r[verify plugin-system.http-webhook-production-promotion-evidence-prerequisite.non-promoting]
// r[impl plugin-system.postgres-production-promotion-evidence-prerequisite]
// r[verify plugin-system.postgres-production-promotion-evidence-prerequisite.target-scope]
// r[verify plugin-system.postgres-production-promotion-evidence-prerequisite.complete-evidence]
// r[verify plugin-system.postgres-production-promotion-evidence-prerequisite.fail-closed]
// r[verify plugin-system.postgres-production-promotion-evidence-prerequisite.non-promoting]
// r[impl plugin-system.s3-production-promotion-evidence-prerequisite]
// r[verify plugin-system.s3-production-promotion-evidence-prerequisite.target-scope]
// r[verify plugin-system.s3-production-promotion-evidence-prerequisite.complete-evidence]
// r[verify plugin-system.s3-production-promotion-evidence-prerequisite.fail-closed]
// r[verify plugin-system.s3-production-promotion-evidence-prerequisite.non-promoting]
pub type Result<T> = std::result::Result<T, String>;

#[path = "checks/claim.rs"]
mod claim;
#[path = "checks/contract.rs"]
mod contract;
#[path = "checks/corpus.rs"]
mod corpus;
#[path = "checks/fixture.rs"]
mod fixture;
#[path = "checks/policy.rs"]
mod policy;

use policy::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostgresOutcome {
    Accepted,
    Rejected { class: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpOutcome {
    Accepted,
    Rejected { class: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S3Outcome {
    Accepted,
    Rejected { class: &'static str },
}

struct ArtifactFamilyPolicy<'a, O> {
    required_families: &'a [&'a str],
    not_before: &'a str,
    accepted_class: &'a str,
    stale_outcome: O,
    missing_outcome: O,
}

struct CorpusManifestPolicy {
    manifest_path: &'static str,
    schema: &'static str,
    required_families: &'static [&'static str],
    label: &'static str,
    validate_expectation: fn(&serde_json::Value) -> Result<()>,
}

struct MarkerSearch<'a> {
    text: &'a str,
    marker: &'a str,
    label: &'a str,
}

pub fn check_postgres(root: &std::path::Path, args: &[String]) -> Result<()> {
    debug_assert!(!root.as_os_str().is_empty());
    debug_assert!(!POSTGRES_PROMOTION_SCHEMA.is_empty());

    if args.first().map(String::as_str) == Some("--self-test") {
        corpus::postgres(root)?;
        println!("postgres database production promotion evidence self-test passed");
        return Ok(());
    }
    let fixture = claim::read_json(
        root,
        "docs/fixtures/postgres-database-production-promotion-evidence.json",
    )?;
    match fixture::postgres(&fixture)? {
        PostgresOutcome::Accepted => claim::no_premature(
            &fixture,
            "Postgres promotion fixture must not claim production support before the support-label transition",
        )?,
        PostgresOutcome::Rejected { class } => {
            return fail(format!(
                "Postgres database production promotion evidence rejected as {class}"
            ));
        }
    }
    corpus::postgres(root)?;
    println!("postgres database production promotion evidence passed");
    Ok(())
}

pub fn check_http_webhook(root: &std::path::Path, args: &[String]) -> Result<()> {
    debug_assert!(!root.as_os_str().is_empty());
    debug_assert!(!HTTP_WEBHOOK_PROMOTION_SCHEMA.is_empty());

    if args.first().map(String::as_str) == Some("--self-test") {
        corpus::http(root)?;
        println!("http webhook production promotion evidence self-test passed");
        return Ok(());
    }
    let fixture = claim::read_json(
        root,
        "docs/fixtures/http-webhook-production-promotion-evidence.json",
    )?;
    match fixture::http(&fixture)? {
        HttpOutcome::Accepted => claim::no_premature(
            &fixture,
            "HTTP/webhook promotion fixture must not claim production support before the support-label transition",
        )?,
        HttpOutcome::Rejected { class } => {
            return fail(format!(
                "HTTP/webhook production promotion evidence rejected as {class}"
            ));
        }
    }
    corpus::http(root)?;
    println!("http webhook production promotion evidence passed");
    Ok(())
}

pub fn check_s3(root: &std::path::Path) -> Result<()> {
    debug_assert!(!root.as_os_str().is_empty());
    debug_assert!(!S3_PROMOTION_SCHEMA.is_empty());

    let fixture = claim::read_json(root, "docs/fixtures/s3-production-promotion-evidence.json")?;
    let text = format!(
        "{} {}",
        claim::lowered_text(&fixture)?,
        read(root.join("docs/s3-production-promotion-evidence.md"))?
    )
    .to_lowercase();
    claim::s3_identity(&fixture)?;
    claim::no_premature(
        &fixture,
        "S3 promotion evidence must not claim production support before the support-label transition",
    )?;
    match fixture::s3(&fixture)? {
        S3Outcome::Accepted => {}
        S3Outcome::Rejected { class } => {
            return fail(format!(
                "S3 production promotion evidence rejected as {class}"
            ));
        }
    }
    for marker in S3_REQUIRED_DOC_MARKERS {
        req(MarkerSearch {
            text: &text,
            marker,
            label: "S3 promotion evidence",
        })?;
    }
    for marker in S3_FORBIDDEN_DOC_MARKERS {
        forbid(MarkerSearch {
            text: &text,
            marker,
            label: "S3 promotion evidence",
        })?;
    }
    corpus::s3(root)?;
    println!("s3 production promotion evidence passed");
    Ok(())
}

fn read(path: impl AsRef<std::path::Path>) -> Result<String> {
    let p = path.as_ref();
    std::fs::read_to_string(p).map_err(|e| format!("could not read {}: {e}", p.display()))
}

fn req(search: MarkerSearch<'_>) -> Result<()> {
    if search.text.contains(&search.marker.to_lowercase()) {
        Ok(())
    } else {
        fail(format!(
            "missing {} marker: {}",
            search.label, search.marker
        ))
    }
}

fn forbid(search: MarkerSearch<'_>) -> Result<()> {
    if search.text.contains(&search.marker.to_lowercase()) {
        fail(format!(
            "{} contains forbidden marker: {}",
            search.label, search.marker
        ))
    } else {
        Ok(())
    }
}

fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(message.into())
}

#[cfg(test)]
#[path = "checks/tests.rs"]
mod tests;
