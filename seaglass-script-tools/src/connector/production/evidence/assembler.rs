pub type Result<T> = std::result::Result<T, String>;

const ASSEMBLER_INPUT_SCHEMA: &str = "connector-production-evidence-assembler-input/v1";
const S3_CONNECTOR_ID: &str = "s3-object-store";
const HTTP_WEBHOOK_CONNECTOR_ID: &str = "http-webhook";
const POSTGRES_CONNECTOR_ID: &str = "postgres-database";
const S3_PROMOTION_SCHEMA: &str = "s3-production-promotion-evidence/v1";
const HTTP_WEBHOOK_PROMOTION_SCHEMA: &str = "http-webhook-production-promotion-evidence/v1";
const POSTGRES_PROMOTION_SCHEMA: &str = "postgres-database-production-promotion-evidence/v1";
const S3_PROMOTION_TARGET_REVISION: &str = "s3-promotion-fixture-revision-redacted";
const HTTP_WEBHOOK_PROMOTION_TARGET_REVISION: &str =
    "http-webhook-promotion-fixture-revision-redacted";
const POSTGRES_PROMOTION_TARGET_REVISION: &str = "postgres-promotion-fixture-revision-redacted";
const PROMOTION_TARGET_ENVIRONMENT: &str = "synthetic-non-production-fixture";
const S3_PROMOTION_NOT_BEFORE: &str = "2026-05-16T00:00:00Z";
const CONNECTOR_PROMOTION_NOT_BEFORE: &str = "2026-05-18T00:00:00Z";
const S3_PROMOTION_ACCEPTED_CLASS: &str = "complete-synthetic-redacted";
const HTTP_WEBHOOK_PROMOTION_ACCEPTED_CLASS: &str = "complete-synthetic-redacted";
const POSTGRES_PROMOTION_ACCEPTED_CLASS: &str = "complete-synthetic-redacted";
const DEFAULT_OWNER: &str = "seaglass-connectors";
const MISSING_ARTIFACT_REF: &str = "hash:b3:missing-redacted";
const HTTP_RESPONSE_MAX_ROWS: u64 = 8;
const HTTP_RESPONSE_MAX_SHAPED_BYTES: u64 = 1024;
const HTTP_RESPONSE_OBSERVED_ROWS: u64 = 2;
const HTTP_RESPONSE_OBSERVED_SHAPED_BYTES: u64 = 256;
const POSTGRES_MAX_BYTES: u64 = 1_048_576;
const POSTGRES_MAX_ROWS: u64 = 1000;

const REQUIRED_EVIDENCE_FAMILIES: &[&str] = &[
    "schema-discovery",
    "credential-handling",
    "network-policy",
    "retry-timeout-idempotency",
    "incremental-read-semantics",
    "write-transaction-semantics",
    "receipt-redaction",
    "observability",
    "negative-fail-closed",
];

const S3_REQUIRED_ARTIFACT_FAMILIES: &[&str] = &[
    "schema-discovery",
    "credential-handling",
    "network-policy",
    "retry-timeout-idempotency",
    "incremental-read-semantics",
    "write-transaction-semantics",
    "receipt-redaction",
    "observability",
    "negative-fail-closed",
    "live-evidence",
    "release-policy",
    "rollback-plan",
    "support-owner",
];

const POSTGRES_REQUIRED_EVIDENCE_FAMILIES: &[&str] = &[
    "target-revision-environment",
    "release-policy",
    "support-owner-freshness",
    "transaction-sla-envelope",
    "schema-discovery-contract",
    "source-incrementality-contract",
    "sink-write-transaction-contract",
    "credential-reference-policy",
    "network-policy",
    "timeout-retry-idempotency-policy",
    "observability-artifacts",
    "rollback-runbook-artifacts",
    "negative-fail-closed-receipts",
];

pub fn assemble(input: &serde_json::Value) -> Result<serde_json::Value> {
    make::assemble(input)
}

pub fn check(root: &std::path::Path, args: &[String]) -> Result<()> {
    debug_assert!(!root.as_os_str().is_empty());
    debug_assert!(!ASSEMBLER_INPUT_SCHEMA.is_empty());

    if args.first().map(String::as_str) == Some("--self-test") {
        return self_test(root);
    }
    let input_path = args
        .windows(2)
        .find(|pair| pair[0] == "--input")
        .map(|pair| pair[1].clone())
        .ok_or_else(|| {
            "usage: assemble-connector-production-evidence --input <path> [--output <path>]"
                .to_string()
        })?;
    let output_path = args
        .windows(2)
        .find(|pair| pair[0] == "--output")
        .map(|pair| pair[1].clone());
    let input: serde_json::Value = serde_json::from_str(&read(&input_path)?)
        .map_err(|e| format!("parse {input_path}: {e}"))?;
    let connector_id = strv(&input, "connector_id")?.to_string();
    let output = assemble(&input)?;
    validate_output(&connector_id, &output)?;
    let body = serde_json::to_string_pretty(&output).map_err(|e| e.to_string())?;
    if let Some(path) = output_path {
        std::fs::write(&path, format!("{body}\n")).map_err(|e| format!("write {path}: {e}"))?;
    } else {
        println!("{body}");
    }
    Ok(())
}

fn self_test(root: &std::path::Path) -> Result<()> {
    debug_assert!(!root.as_os_str().is_empty());
    debug_assert!(!REQUIRED_EVIDENCE_FAMILIES.is_empty());

    for (input_path, output_path, connector_id) in [
        (
            "docs/fixtures/connector-production-evidence-assembler/s3-input.synthetic-redacted.json",
            "docs/fixtures/connector-production-evidence-assembler/outputs/s3-output.synthetic-redacted.json",
            S3_CONNECTOR_ID,
        ),
        (
            "docs/fixtures/connector-production-evidence-assembler/http-webhook-input.synthetic-redacted.json",
            "docs/fixtures/connector-production-evidence-assembler/outputs/http-webhook-output.synthetic-redacted.json",
            HTTP_WEBHOOK_CONNECTOR_ID,
        ),
        (
            "docs/fixtures/connector-production-evidence-assembler/postgres-input.synthetic-redacted.json",
            "docs/fixtures/connector-production-evidence-assembler/outputs/postgres-output.synthetic-redacted.json",
            POSTGRES_CONNECTOR_ID,
        ),
    ] {
        let input: serde_json::Value = serde_json::from_str(&read(root.join(input_path))?)
            .map_err(|e| format!("parse {input_path}: {e}"))?;
        let output = assemble(&input)?;
        let expected_output: serde_json::Value =
            serde_json::from_str(&read(root.join(output_path))?)
                .map_err(|e| format!("parse {output_path}: {e}"))?;
        if output != expected_output {
            return fail(format!("assembled output drifted for {connector_id}"));
        }
        validate_output(connector_id, &output)?;
    }
    for name in [
        "negative-missing-family.json",
        "negative-stale-target.json",
        "negative-synthetic-as-live.json",
        "negative-raw-authority.json",
    ] {
        check_negative_fixture(
            &root
                .join("docs/fixtures/connector-production-evidence-assembler")
                .join(name),
        )?;
    }
    println!("connector production evidence assembler self-test passed");
    Ok(())
}

pub(crate) fn validate_output(connector_id: &str, output: &serde_json::Value) -> Result<()> {
    match connector_id {
        S3_CONNECTOR_ID => {
            match crate::connector_script_checks::validate_s3_promotion_fixture(output)? {
                crate::connector_script_checks::S3PromotionFixtureOutcome::Accepted => Ok(()),
                crate::connector_script_checks::S3PromotionFixtureOutcome::Rejected { class } => {
                    fail(format!("assembled S3 evidence rejected: {class}"))
                }
            }
        }
        HTTP_WEBHOOK_CONNECTOR_ID => {
            match crate::connector_script_checks::validate_http_webhook_promotion_fixture(output)? {
                crate::connector_script_checks::HttpWebhookPromotionFixtureOutcome::Accepted => {
                    Ok(())
                }
                crate::connector_script_checks::HttpWebhookPromotionFixtureOutcome::Rejected {
                    class,
                } => fail(format!("assembled HTTP/webhook evidence rejected: {class}")),
            }
        }
        POSTGRES_CONNECTOR_ID => {
            match crate::connector_script_checks::validate_postgres_promotion_fixture(output)? {
                crate::connector_script_checks::PostgresPromotionFixtureOutcome::Accepted => Ok(()),
                crate::connector_script_checks::PostgresPromotionFixtureOutcome::Rejected {
                    class,
                } => fail(format!("assembled Postgres evidence rejected: {class}")),
            }
        }
        _ => fail("unknown connector adapter"),
    }
}

fn check_negative_fixture(path: &std::path::Path) -> Result<()> {
    let fixture: serde_json::Value =
        serde_json::from_str(&read(path)?).map_err(|e| format!("parse {}: {e}", path.display()))?;
    let expected = fixture["expected_error"].as_str().unwrap_or_default();
    match assemble(&fixture) {
        Ok(_) => fail(format!(
            "negative assembler fixture unexpectedly passed: {}",
            path.display()
        )),
        Err(error) if !expected.is_empty() && error.contains(expected) => Ok(()),
        Err(_) if expected.is_empty() => Ok(()),
        Err(error) => fail(format!(
            "negative assembler fixture {} rejected with unexpected class: {error}",
            path.display()
        )),
    }
}

fn read(path: impl AsRef<std::path::Path>) -> Result<String> {
    let p = path.as_ref();
    std::fs::read_to_string(p).map_err(|e| format!("could not read {}: {e}", p.display()))
}

fn obj<'a>(
    value: &'a serde_json::Value,
    key: &str,
) -> Result<&'a serde_json::Map<String, serde_json::Value>> {
    value
        .get(key)
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| format!("missing object {key}"))
}

fn strv<'a>(value: &'a serde_json::Value, key: &str) -> Result<&'a str> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("missing string {key}"))
}

fn boolv(value: &serde_json::Value, key: &str) -> bool {
    value
        .get(key)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(message.into())
}

#[path = "assembler/families.rs"]
mod families;
#[path = "assembler/make.rs"]
mod make;

#[cfg(test)]
#[path = "assembler/tests.rs"]
mod tests;
