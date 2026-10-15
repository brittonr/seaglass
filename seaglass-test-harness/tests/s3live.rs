#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use std::error::Error;

const LIVE_SMOKE_SCRIPT_PATH: &[&str] = &["scripts", "check-s3-live-smoke.sh"];
const RECEIPT_FILE_NAME: &str = "s3-live-receipt.json";
const OBSERVED_BYTES: i64 = 42;

type TestResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

#[test]
fn s3_live_receipt_accepts_redacted_fixture() -> TestResult<()> {
    let summary =
        seaglass_test_harness::live_s3::validate_s3_live_receipt(&redacted_receipt(false)?)?;

    assert_eq!(summary.object_bytes_observed, OBSERVED_BYTES);
    Ok(())
}

#[test]
fn s3_live_receipt_rejects_support_claim() -> TestResult<()> {
    let error = seaglass_test_harness::live_s3::validate_s3_live_receipt(&redacted_receipt(true)?)
        .expect_err("production support claim should be rejected");

    assert_eq!(
        error,
        seaglass_test_harness::live_s3::S3LiveReceiptError::ProductionSupportClaim
    );
    Ok(())
}

#[test]
fn s3_live_receipt_rejects_raw_authority() -> TestResult<()> {
    let receipt = redacted_receipt(false)?.replace(
        "\"endpoint_hash\": \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"",
        "\"endpoint_hash\": \"https://s3.example.invalid\"",
    );
    let error = seaglass_test_harness::live_s3::validate_s3_live_receipt(&receipt)
        .expect_err("raw endpoint material should be rejected");

    assert_eq!(
        error,
        seaglass_test_harness::live_s3::S3LiveReceiptError::RawMaterial("https://")
    );
    Ok(())
}

#[test]
fn s3_live_receipt_rejects_negative_object_bytes() -> TestResult<()> {
    let receipt = redacted_receipt(false)?.replace(
        &format!("\"object_bytes_observed\": {OBSERVED_BYTES}"),
        "\"object_bytes_observed\": -1",
    );
    let error = seaglass_test_harness::live_s3::validate_s3_live_receipt(&receipt)
        .expect_err("negative object bytes should be rejected");

    assert_eq!(
        error,
        seaglass_test_harness::live_s3::S3LiveReceiptError::InvalidField("object_bytes_observed")
    );
    Ok(())
}

#[test]
#[ignore = "requires SEAGLASS_S3_LIVE_SMOKE=1 and host-owned S3 policy"]
fn live_s3_smoke_emits_redacted_receipt() -> TestResult<()> {
    require_live_opt_in()?;

    let repo = repo_root()?;
    let temp = tempfile::tempdir()?;
    let receipt_path = temp.path().join(RECEIPT_FILE_NAME);
    let output = run_live_smoke(&repo, &receipt_path)?;

    if !output.status.success() {
        return Err(test_error(
            "S3 live smoke command failed; inspect host-owned object-store policy and redacted receipt settings",
        ));
    }

    let receipt = std::fs::read_to_string(&receipt_path)?;
    seaglass_test_harness::live_s3::validate_s3_live_receipt(&receipt)?;

    let stdout = String::from_utf8(output.stdout)?;
    seaglass_test_harness::live_s3::validate_s3_live_receipt(&stdout)?;
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "the fixture builder returns structured serialization errors and its positive and negative callers assert receipt policy"
    )
)]
fn redacted_receipt(production_support_claim: bool) -> Result<String, std::io::Error> {
    let claim = serde_json::to_string(&production_support_claim)?;
    Ok(format!(
        r#"{{
  "connector": "s3-object-store",
  "support_status": "experimental",
  "live_smoke": "default-off-host-gated",
  "status": "passed",
  "hash_algorithm": "blake3-256",
  "hash_domain": "seaglass.connector-evidence.v1",
  "hash_canonicalization": "seaglass.raw-bytes.v2",
  "endpoint_hash": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
  "region_hash": "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
  "bucket_hash": "0011223344556677001122334455667700112233445566770011223344556677",
  "prefix_hash": "8899aabbccddeeff8899aabbccddeeff8899aabbccddeeff8899aabbccddeeff",
  "key_hash": "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210",
  "credential_ref_hash": "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef",
  "etag_hash": "abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890",
  "version_hash": "1111222233334444111122223333444411112222333344441111222233334444",
  "object_bytes_observed": {OBSERVED_BYTES},
  "production_support_claim": {claim}
}}"#
    ))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "the ignored live-test shell reads explicit operator opt-in before any object-store effect"
    )
)]
fn require_live_opt_in() -> TestResult<()> {
    if std::env::var(seaglass_test_harness::live_s3::S3_LIVE_OPT_IN_ENV).unwrap_or_default() == "1"
    {
        Ok(())
    } else {
        Err(test_error(format!(
            "set {}=1 plus host-owned S3 environment to run live integration",
            seaglass_test_harness::live_s3::S3_LIVE_OPT_IN_ENV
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
            seaglass_test_harness::live_s3::S3_LIVE_RECEIPT_ENV,
            receipt_path,
        )
        .output()
}

fn test_error(message: impl Into<String>) -> Box<dyn Error + Send + Sync> {
    Box::new(std::io::Error::other(message.into()))
}
