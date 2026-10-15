#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use std::error::Error;

const POSTGRES_LIVE_SMOKE_SCRIPT_PATH: &[&str] = &["scripts", "check-postgres-live-smoke.sh"];
const POSTGRES_RUST_ADAPTER_SCRIPT_PATH: &[&str] =
    &["scripts", "check-postgres-rust-adapter-smoke.sh"];
const POSTGRES_RECEIPT_FILE_NAME: &str = "postgres-live-receipt.json";
const POSTGRES_RUST_ADAPTER_RECEIPT_FILE_NAME: &str = "postgres-rust-adapter-live-receipt.json";
const OBSERVED_ROWS: u64 = 7;
const EMPTY_SINK_WRITE_STATUS: &str = "";
const HOST_OPT_IN_REQUIRED_STATUS: &str = "host-opt-in-required";

const TEST_RESULT_ERR: &str = "test error";

type TestResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

#[test]
fn postgres_live_receipt_accepts_redacted_psql_fixture() -> TestResult<()> {
    let summary = seaglass_test_harness::live_postgres::validate_postgres_live_receipt(
        &psql_receipt(false)?,
    )?;

    assert_eq!(summary.adapter, None);
    assert_eq!(summary.row_count_observed, Some(OBSERVED_ROWS));
    Ok(())
}

#[test]
fn postgres_live_receipt_accepts_redacted_rust_adapter_fixture() -> TestResult<()> {
    let summary = seaglass_test_harness::live_postgres::validate_postgres_live_receipt(
        &rust_adapter_receipt(false, HOST_OPT_IN_REQUIRED_STATUS)?,
    )?;

    assert_eq!(summary.adapter.as_deref(), Some("rust-network-adapter"));
    assert_eq!(
        summary.sink_write_status.as_deref(),
        Some(HOST_OPT_IN_REQUIRED_STATUS)
    );
    Ok(())
}

#[test]
fn postgres_live_receipt_rejects_support_claim() -> TestResult<()> {
    let error =
        seaglass_test_harness::live_postgres::validate_postgres_live_receipt(&psql_receipt(true)?)
            .expect_err("production support claim should be rejected");

    assert_eq!(
        error,
        seaglass_test_harness::live_postgres::PostgresLiveReceiptError::ProductionSupportClaim
    );
    Ok(())
}

#[test]
fn postgres_live_receipt_rejects_raw_authority() -> TestResult<()> {
    let receipt = psql_receipt(false)?.replace(
        "\"endpoint_hash\": \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"",
        "\"endpoint_hash\": \"postgres://db.example.invalid\"",
    );
    let error = seaglass_test_harness::live_postgres::validate_postgres_live_receipt(&receipt)
        .expect_err("raw DSN material should be rejected");

    assert_eq!(
        error,
        seaglass_test_harness::live_postgres::PostgresLiveReceiptError::RawMaterial("postgres://")
    );
    Ok(())
}

#[test]
fn postgres_live_receipt_rejects_unexpected_sink_status() -> TestResult<()> {
    let error = seaglass_test_harness::live_postgres::validate_postgres_live_receipt(
        &rust_adapter_receipt(false, "claimed-supported")?,
    )
    .expect_err("unexpected sink write status should be rejected");

    assert_eq!(
        error,
        seaglass_test_harness::live_postgres::PostgresLiveReceiptError::InvalidField(
            "sink_write_status"
        )
    );
    Ok(())
}

#[test]
#[ignore = "requires SEAGLASS_POSTGRES_LIVE_SMOKE=1 and host-owned Postgres policy"]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "the ignored live-test shell propagates structured command and receipt errors; assertions would replace required diagnostics with panics"
    )
)]
fn live_postgres_smoke_emits_redacted_receipt() -> TestResult<()> {
    require_live_opt_in(seaglass_test_harness::live_postgres::POSTGRES_LIVE_OPT_IN_ENV)?;

    let repo = repo_root()?;
    let temp = tempfile::tempdir()?;
    let receipt_path = temp.path().join(POSTGRES_RECEIPT_FILE_NAME);
    let output = run_live_smoke(
        &repo,
        POSTGRES_LIVE_SMOKE_SCRIPT_PATH,
        seaglass_test_harness::live_postgres::POSTGRES_LIVE_RECEIPT_ENV,
        &receipt_path,
    )?;

    if !output.status.success() {
        return Err(test_error(
            "Postgres live smoke command failed; inspect host-owned database policy and redacted receipt settings",
        ));
    }

    let receipt = std::fs::read_to_string(&receipt_path)?;
    seaglass_test_harness::live_postgres::validate_postgres_live_receipt(&receipt)?;

    let stdout = String::from_utf8(output.stdout)?;
    seaglass_test_harness::live_postgres::validate_postgres_live_receipt(&stdout)?;
    Ok(())
}

#[test]
#[ignore = "requires SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1 and host-owned Postgres policy"]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "the ignored live-test shell propagates structured adapter and receipt errors; assertions would replace required diagnostics with panics"
    )
)]
fn live_postgres_rust_adapter_smoke_emits_redacted_receipt() -> TestResult<()> {
    require_live_opt_in(
        seaglass_test_harness::live_postgres::POSTGRES_RUST_ADAPTER_LIVE_OPT_IN_ENV,
    )?;

    let repo = repo_root()?;
    let temp = tempfile::tempdir()?;
    let receipt_path = temp.path().join(POSTGRES_RUST_ADAPTER_RECEIPT_FILE_NAME);
    let output = run_live_smoke(
        &repo,
        POSTGRES_RUST_ADAPTER_SCRIPT_PATH,
        seaglass_test_harness::live_postgres::POSTGRES_RUST_ADAPTER_RECEIPT_ENV,
        &receipt_path,
    )?;

    if !output.status.success() {
        return Err(test_error(
            "Postgres rust-adapter live smoke command failed; inspect host-owned database policy and redacted receipt settings",
        ));
    }

    let receipt = std::fs::read_to_string(&receipt_path)?;
    seaglass_test_harness::live_postgres::validate_postgres_live_receipt(&receipt)?;

    let stdout = String::from_utf8(output.stdout)?;
    seaglass_test_harness::live_postgres::validate_postgres_live_receipt(&stdout)?;
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "the fixture builder returns structured serialization errors and its positive and negative callers assert receipt policy"
    )
)]
fn psql_receipt(production_support_claim: bool) -> Result<String, std::io::Error> {
    let claim = serde_json::to_string(&production_support_claim)?;
    Ok(format!(
        r#"{{
  "connector": "postgres-database",
  "support_status": "experimental",
  "live_smoke": "default-off-host-gated",
  "status": "passed",
  "hash_algorithm": "blake3-256",
  "hash_domain": "seaglass.connector-evidence.v1",
  "hash_canonicalization": "seaglass.raw-bytes.v2",
  "endpoint_hash": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
  "database_hash": "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
  "user_hash": "0011223344556677001122334455667700112233445566770011223344556677",
  "schema_hash": "8899aabbccddeeff8899aabbccddeeff8899aabbccddeeff8899aabbccddeeff",
  "table_hash": "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210",
  "credential_ref_hash": "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef",
  "row_count_observed": {OBSERVED_ROWS},
  "tls_mode": "require",
  "production_support_claim": {claim}
}}"#
    ))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "the fixture builder returns structured serialization errors and its positive and negative callers assert adapter receipt policy"
    )
)]
fn rust_adapter_receipt(
    production_support_claim: bool,
    sink_write_status: &str,
) -> Result<String, std::io::Error> {
    let claim = serde_json::to_string(&production_support_claim)?;
    let sink_status = serde_json::to_string(sink_write_status)?;
    Ok(format!(
        r#"{{
  "connector": "postgres-database",
  "adapter": "rust-network-adapter",
  "support_status": "experimental",
  "live_smoke": "default-off-host-gated",
  "status": "passed",
  "hash_algorithm": "blake3-256",
  "hash_domain": "seaglass.connector-evidence.v1",
  "hash_canonicalization": "seaglass.raw-bytes.v2",
  "endpoint_hash": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
  "database_hash": "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
  "user_hash": "0011223344556677001122334455667700112233445566770011223344556677",
  "schema_hash": "8899aabbccddeeff8899aabbccddeeff8899aabbccddeeff8899aabbccddeeff",
  "table_hash": "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210",
  "credential_ref_hash": "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef",
  "tls_mode": "require",
  "sink_write_status": {sink_status},
  "production_support_claim": {claim}
}}"#
    ))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "the ignored live-test shell reads explicit operator opt-in before any database effect"
    )
)]
fn require_live_opt_in(env_name: &str) -> TestResult<()> {
    if std::env::var(env_name).unwrap_or_default() == "1" {
        Ok(())
    } else {
        Err(test_error(format!(
            "set {env_name}=1 plus host-owned Postgres environment to run live integration"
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

fn live_smoke_script(repo: &std::path::Path, script_path: &[&str]) -> std::path::PathBuf {
    script_path
        .iter()
        .fold(repo.to_path_buf(), |path, segment| path.join(segment))
}

fn run_live_smoke(
    repo: &std::path::Path,
    script_path: &[&str],
    receipt_env: &str,
    receipt_path: &std::path::Path,
) -> Result<std::process::Output, std::io::Error> {
    std::process::Command::new(live_smoke_script(repo, script_path))
        .current_dir(repo)
        .env(receipt_env, receipt_path)
        .output()
}

fn test_error(message: impl Into<String>) -> Box<dyn Error + Send + Sync> {
    Box::new(std::io::Error::other(format!(
        "{TEST_RESULT_ERR}: {}",
        message.into()
    )))
}

#[test]
fn postgres_live_receipt_accepts_empty_rust_sink_status() -> TestResult<()> {
    let summary = seaglass_test_harness::live_postgres::validate_postgres_live_receipt(
        &rust_adapter_receipt(false, EMPTY_SINK_WRITE_STATUS)?,
    )?;

    assert_eq!(
        summary.sink_write_status.as_deref(),
        Some(EMPTY_SINK_WRITE_STATUS)
    );
    Ok(())
}
