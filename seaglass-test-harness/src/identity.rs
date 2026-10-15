//! Pure validation for digest fields in current connector evidence receipts.

pub const HASH_ALGORITHM_FIELD: &str = "hash_algorithm";
pub const HASH_DOMAIN_FIELD: &str = "hash_domain";
pub const HASH_CANONICALIZATION_FIELD: &str = "hash_canonicalization";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectorEvidenceDigestContract {
    algorithm: String,
    domain: String,
    canonicalization: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectorEvidenceDigestError {
    MissingField(&'static str),
    InvalidField(&'static str),
    InvalidDigest {
        field: &'static str,
        source: seaglass_content_identity::FingerprintVerificationError,
    },
}

impl ConnectorEvidenceDigestContract {
    pub fn from_receipt(receipt: &serde_json::Value) -> Result<Self, ConnectorEvidenceDigestError> {
        Ok(Self {
            algorithm: required_string_field(receipt, HASH_ALGORITHM_FIELD)?.to_string(),
            domain: required_string_field(receipt, HASH_DOMAIN_FIELD)?.to_string(),
            canonicalization: required_string_field(receipt, HASH_CANONICALIZATION_FIELD)?
                .to_string(),
        })
    }

    pub fn validate_digest_field(
        &self,
        receipt: &serde_json::Value,
        field: &'static str,
    ) -> Result<(), ConnectorEvidenceDigestError> {
        let digest = required_string_field(receipt, field)?;
        let fingerprint = seaglass_content_identity::DomainSeparatedFingerprint {
            algorithm: self.algorithm.clone(),
            domain: self.domain.clone(),
            canonicalization: self.canonicalization.clone(),
            digest: digest.to_string(),
        };
        seaglass_content_identity::validate_fingerprint_contract(
            &fingerprint,
            seaglass_content_identity::FingerprintDomain::ConnectorEvidence,
            seaglass_content_identity::CANONICAL_BYTES_CANONICALIZATION,
        )
        .map_err(|source| ConnectorEvidenceDigestError::InvalidDigest { field, source })
    }
}

impl std::fmt::Display for ConnectorEvidenceDigestError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"
        )
    )]
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingField(field) => {
                write!(
                    formatter,
                    "missing connector evidence digest field: {field}"
                )
            }
            Self::InvalidField(field) => {
                write!(
                    formatter,
                    "invalid connector evidence digest field: {field}"
                )
            }
            Self::InvalidDigest { field, source } => {
                write!(
                    formatter,
                    "invalid connector evidence digest in {field}: {source}"
                )
            }
        }
    }
}

impl std::error::Error for ConnectorEvidenceDigestError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"
        )
    )]
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidDigest { source, .. } => Some(source),
            Self::MissingField(_) | Self::InvalidField(_) => None,
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"
    )
)]
fn required_string_field<'a>(
    value: &'a serde_json::Value,
    field: &'static str,
) -> Result<&'a str, ConnectorEvidenceDigestError> {
    match value.get(field) {
        None => Err(ConnectorEvidenceDigestError::MissingField(field)),
        Some(serde_json::Value::String(text)) if !text.is_empty() => Ok(text),
        Some(_) => Err(ConnectorEvidenceDigestError::InvalidField(field)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST_FIELD: &str = "endpoint_hash";
    const TRUNCATED_DIGEST_DIVISOR: usize = 2;

    fn receipt_with(
        fingerprint: &seaglass_content_identity::DomainSeparatedFingerprint,
    ) -> serde_json::Value {
        serde_json::json!({
            HASH_ALGORITHM_FIELD: fingerprint.algorithm,
            HASH_DOMAIN_FIELD: fingerprint.domain,
            HASH_CANONICALIZATION_FIELD: fingerprint.canonicalization,
            DIGEST_FIELD: fingerprint.digest,
        })
    }

    #[test]
    fn connector_digest_contract_accepts_shared_full_width_blake3() {
        let fingerprint = seaglass_content_identity::fingerprint_canonical_bytes(
            seaglass_content_identity::FingerprintDomain::ConnectorEvidence,
            b"connector evidence",
        );
        let receipt = receipt_with(&fingerprint);
        let contract = ConnectorEvidenceDigestContract::from_receipt(&receipt)
            .expect("complete digest metadata should be accepted");

        assert_eq!(
            fingerprint.algorithm,
            seaglass_content_identity::BLAKE3_256_ALGORITHM
        );
        assert_eq!(
            contract.validate_digest_field(&receipt, DIGEST_FIELD),
            Ok(())
        );
    }

    #[test]
    fn connector_digest_contract_rejects_wrong_algorithm_invalid_hex_and_truncation() {
        let fingerprint = seaglass_content_identity::fingerprint_canonical_bytes(
            seaglass_content_identity::FingerprintDomain::ConnectorEvidence,
            b"connector evidence",
        );

        let mut wrong_algorithm = receipt_with(&fingerprint);
        wrong_algorithm[HASH_ALGORITHM_FIELD] = serde_json::Value::String("sha256".to_string());
        let wrong_algorithm_contract =
            ConnectorEvidenceDigestContract::from_receipt(&wrong_algorithm)
                .expect("digest metadata fields are present");
        assert!(matches!(
            wrong_algorithm_contract.validate_digest_field(&wrong_algorithm, DIGEST_FIELD),
            Err(ConnectorEvidenceDigestError::InvalidDigest {
                source: seaglass_content_identity::FingerprintVerificationError::InvalidMetadata(_),
                ..
            })
        ));

        let mut invalid_hex_digest = fingerprint.digest.clone();
        assert!(invalid_hex_digest.pop().is_some());
        invalid_hex_digest.push('g');
        let mut invalid_hex = receipt_with(&fingerprint);
        invalid_hex[DIGEST_FIELD] = serde_json::Value::String(invalid_hex_digest);
        let invalid_hex_contract = ConnectorEvidenceDigestContract::from_receipt(&invalid_hex)
            .expect("digest metadata fields are present");
        assert!(matches!(
            invalid_hex_contract.validate_digest_field(&invalid_hex, DIGEST_FIELD),
            Err(ConnectorEvidenceDigestError::InvalidDigest {
                source: seaglass_content_identity::FingerprintVerificationError::InvalidMetadata(_),
                ..
            })
        ));

        let mut truncated = receipt_with(&fingerprint);
        truncated[DIGEST_FIELD] = serde_json::Value::String(
            fingerprint.digest[..fingerprint.digest.len() / TRUNCATED_DIGEST_DIVISOR].to_string(),
        );
        let truncated_contract = ConnectorEvidenceDigestContract::from_receipt(&truncated)
            .expect("digest metadata fields are present");
        assert!(matches!(
            truncated_contract.validate_digest_field(&truncated, DIGEST_FIELD),
            Err(ConnectorEvidenceDigestError::InvalidDigest {
                source: seaglass_content_identity::FingerprintVerificationError::InvalidMetadata(_),
                ..
            })
        ));
    }
}
