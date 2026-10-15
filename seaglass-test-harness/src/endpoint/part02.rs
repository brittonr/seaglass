#[cfg(test)]
mod tests {
    use super::*;

    const OK_STATUS_CODE: u64 = 204;
    const OBSERVED_BYTES: u64 = 42;

    fn redacted_receipt() -> String {
        format!(
            r#"{{
  "connector": "http-webhook",
  "support_status": "experimental",
  "live_smoke": "default-off-host-gated",
  "status": "passed",
  "mode": "source",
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
  "status_code_observed": {OK_STATUS_CODE},
  "response_bytes_observed": {OBSERVED_BYTES},
  "production_support_claim": false
}}"#
        )
    }

    #[test]
    fn redacted_http_webhook_receipt_is_accepted() {
        let summary = validate_http_webhook_live_receipt(&redacted_receipt())
            .expect("redacted receipt should validate");

        assert_eq!(summary.mode, SOURCE_MODE);
        assert_eq!(summary.status_code_observed, OK_STATUS_CODE);
        assert_eq!(summary.response_bytes_observed, OBSERVED_BYTES);
    }

    #[test]
    fn production_support_claim_is_rejected() {
        let receipt = redacted_receipt().replace(
            "\"production_support_claim\": false",
            "\"production_support_claim\": true",
        );
        let error = validate_http_webhook_live_receipt(&receipt)
            .expect_err("production support claim should fail closed");

        assert_eq!(error, HttpWebhookLiveReceiptError::ProductionSupportClaim);
    }

    #[test]
    fn raw_authority_material_is_rejected() {
        let receipt = redacted_receipt().replace(
            "\"url_hash\": \"0011223344556677001122334455667700112233445566770011223344556677\"",
            "\"url_hash\": \"https://example.invalid/tenant\"",
        );
        let error = validate_http_webhook_live_receipt(&receipt)
            .expect_err("raw URL material should fail closed");

        assert_eq!(error, HttpWebhookLiveReceiptError::RawMaterial("https://"));
    }
}
