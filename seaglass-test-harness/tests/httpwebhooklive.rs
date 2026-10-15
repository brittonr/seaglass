#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use std::error::Error;

const LIVE_SMOKE_SCRIPT_PATH: &[&str] = &["scripts", "check-http-webhook-live-smoke.sh"];
const RECEIPT_FILE_NAME: &str = "http-webhook-live-receipt.json";
const SOURCE_MODE: &str = "source";
const ACCEPTED_STATUS_CODE: u64 = 204;
const OBSERVED_BYTES: u64 = 42;

type TestResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

#[test]
fn http_webhook_live_receipt_accepts_redacted_source_fixture() -> TestResult<()> {
    let summary = seaglass_test_harness::live_http_webhook::validate_http_webhook_live_receipt(
        &redacted_receipt(false, SOURCE_MODE)?,
    )?;

    assert_eq!(summary.mode, SOURCE_MODE);
    assert_eq!(summary.status_code_observed, ACCEPTED_STATUS_CODE);
    assert_eq!(summary.response_bytes_observed, OBSERVED_BYTES);
    Ok(())
}

#[test]
fn http_webhook_live_receipt_rejects_support_claim() -> TestResult<()> {
    let error = seaglass_test_harness::live_http_webhook::validate_http_webhook_live_receipt(
        &redacted_receipt(true, SOURCE_MODE)?,
    )
    .expect_err("production support claim should be rejected");

    assert_eq!(error, seaglass_test_harness::live_http_webhook::HttpWebhookLiveReceiptError::ProductionSupportClaim);
    Ok(())
}

#[test]
fn http_webhook_live_receipt_rejects_raw_authority() -> TestResult<()> {
    let receipt = redacted_receipt(false, SOURCE_MODE)?.replace(
        "\"url_hash\": \"0011223344556677001122334455667700112233445566770011223344556677\"",
        "\"url_hash\": \"https://example.invalid/tenant\"",
    );
    let error =
        seaglass_test_harness::live_http_webhook::validate_http_webhook_live_receipt(&receipt)
            .expect_err("raw URL material should be rejected");

    assert_eq!(
        error,
        seaglass_test_harness::live_http_webhook::HttpWebhookLiveReceiptError::RawMaterial(
            "https://"
        )
    );
    Ok(())
}

#[test]
#[ignore = "requires SEAGLASS_HTTP_WEBHOOK_LIVE_SMOKE=1 and host-owned HTTP/webhook policy"]
fn live_http_webhook_smoke_emits_redacted_receipt() -> TestResult<()> {
    require_live_opt_in()?;

    let repo = repo_root()?;
    let temp = tempfile::tempdir()?;
    let receipt_path = temp.path().join(RECEIPT_FILE_NAME);
    let output = run_live_smoke(&repo, &receipt_path)?;

    if !output.status.success() {
        return Err(test_error(
            "HTTP/webhook live smoke command failed; inspect host-owned endpoint policy and redacted receipt settings",
        ));
    }

    let receipt = std::fs::read_to_string(&receipt_path)?;
    seaglass_test_harness::live_http_webhook::validate_http_webhook_live_receipt(&receipt)?;

    let stdout = String::from_utf8(output.stdout)?;
    seaglass_test_harness::live_http_webhook::validate_http_webhook_live_receipt(&stdout)?;
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "the fixture builder returns structured serialization errors and its positive and negative callers assert receipt policy"
    )
)]
fn redacted_receipt(production_support_claim: bool, mode: &str) -> Result<String, std::io::Error> {
    let claim = serde_json::to_string(&production_support_claim)?;
    let mode_json = serde_json::to_string(mode)?;
    Ok(format!(
        r#"{{
  "connector": "http-webhook",
  "support_status": "experimental",
  "live_smoke": "default-off-host-gated",
  "status": "passed",
  "mode": {mode_json},
  "hash_algorithm": "blake3-256",
  "hash_domain": "seaglass.connector-evidence.v1",
  "hash_canonicalization": "seaglass.raw-bytes.v2",
  "template_hash": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
  "endpoint_hash": "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
  "url_hash": "0011223344556677001122334455667700112233445566770011223344556677",
  "method_hash": "8899aabbccddeeff8899aabbccddeeff8899aabbccddeeff8899aabbccddeeff",
  "content_type_hash": "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210",
  "credential_ref_hash": "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef",
  "idempotency_key_hash": "abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890",
  "response_identity_hash": "1111222233334444111122223333444411112222333344441111222233334444",
  "delivery_identity_hash": "5555666677778888555566667777888855556666777788885555666677778888",
  "status_code_observed": {ACCEPTED_STATUS_CODE},
  "response_bytes_observed": {OBSERVED_BYTES},
  "production_support_claim": {claim}
}}"#
    ))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "the ignored live-test shell reads explicit operator opt-in before any webhook effect"
    )
)]
fn require_live_opt_in() -> TestResult<()> {
    if std::env::var(seaglass_test_harness::live_http_webhook::HTTP_WEBHOOK_LIVE_OPT_IN_ENV)
        .unwrap_or_default()
        == "1"
    {
        Ok(())
    } else {
        Err(test_error(format!(
            "set {}=1 plus host-owned HTTP/webhook environment to run live integration",
            seaglass_test_harness::live_http_webhook::HTTP_WEBHOOK_LIVE_OPT_IN_ENV
        )))
    }
}

fn repo_root() -> TestResult<std::path::PathBuf> {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .map(std::path::Path::to_path_buf)
        .ok_or_else(|| test_error("seaglass-test-harness manifest has no repository parent"))
}

fn live_smoke_script(repo: &std::path::Path) -> std::path::PathBuf {
    LIVE_SMOKE_SCRIPT_PATH
        .iter()
        .fold(repo.to_path_buf(), |path, segment| path.join(segment))
}

fn run_live_smoke(
    repo: &std::path::Path,
    receipt_path: &std::path::Path,
) -> Result<std::process::Output, std::io::Error> {
    std::process::Command::new(live_smoke_script(repo))
        .current_dir(repo)
        .env(
            seaglass_test_harness::live_http_webhook::HTTP_WEBHOOK_LIVE_RECEIPT_ENV,
            receipt_path,
        )
        .output()
}

fn test_error(message: impl Into<String>) -> Box<dyn Error + Send + Sync> {
    Box::new(std::io::Error::other(message.into()))
}
