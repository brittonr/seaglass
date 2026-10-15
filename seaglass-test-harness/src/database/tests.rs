use super::*;

const OBSERVED_ROWS: u64 = 7;

fn psql_receipt(production_support_claim: bool) -> String {
    format!(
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
  "production_support_claim": {production_support_claim}
}}"#
    )
}

#[test]
fn redacted_psql_receipt_is_accepted() {
    let summary = validate_postgres_live_receipt(&psql_receipt(false))
        .expect("redacted receipt should validate");

    assert_eq!(summary.adapter, None);
    assert_eq!(summary.row_count_observed, Some(OBSERVED_ROWS));
}

#[test]
fn production_support_claim_is_rejected() {
    let error = validate_postgres_live_receipt(&psql_receipt(true))
        .expect_err("production support claim should fail closed");

    assert_eq!(error, PostgresLiveReceiptError::ProductionSupportClaim);
}

#[test]
fn raw_authority_material_is_rejected() {
    let receipt = psql_receipt(false).replace(
        "\"endpoint_hash\": \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"",
        "\"endpoint_hash\": \"postgres://db.example.invalid\"",
    );
    let error =
        validate_postgres_live_receipt(&receipt).expect_err("raw DSN material should fail closed");

    assert_eq!(error, PostgresLiveReceiptError::RawMaterial("postgres://"));
}
