use super::*;

pub(super) fn postgres(fixture: &serde_json::Value) -> Result<PostgresOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!POSTGRES_REQUIRED_EVIDENCE_FAMILIES.is_empty());

    claim::postgres_identity(fixture)?;
    let lowered = claim::lowered_text(fixture)?;
    if let Some(outcome) = claim::postgres_rejection(fixture, &lowered) {
        return Ok(outcome);
    }
    if let Err(outcome) = contract::families(
        fixture,
        ArtifactFamilyPolicy {
            required_families: POSTGRES_REQUIRED_EVIDENCE_FAMILIES,
            not_before: POSTGRES_PROMOTION_NOT_BEFORE,
            accepted_class: ACCEPTED_CLASS,
            stale_outcome: PostgresOutcome::Rejected {
                class: "stale-target-scope",
            },
            missing_outcome: PostgresOutcome::Rejected {
                class: "missing-family",
            },
        },
    ) {
        return Ok(outcome);
    }
    if let Err(outcome) = contract::postgres_sla(fixture) {
        return Ok(outcome);
    }
    if let Err(outcome) = contract::postgres_hashes(fixture) {
        return Ok(outcome);
    }
    Ok(PostgresOutcome::Accepted)
}

pub(super) fn http(fixture: &serde_json::Value) -> Result<HttpOutcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!HTTP_WEBHOOK_REQUIRED_EVIDENCE_FAMILIES.is_empty());

    claim::http_identity(fixture)?;
    let lowered = claim::lowered_text(fixture)?;
    if let Some(outcome) = claim::http_rejection(fixture, &lowered) {
        return Ok(outcome);
    }
    if let Err(outcome) = contract::families(
        fixture,
        ArtifactFamilyPolicy {
            required_families: HTTP_WEBHOOK_REQUIRED_EVIDENCE_FAMILIES,
            not_before: HTTP_WEBHOOK_PROMOTION_NOT_BEFORE,
            accepted_class: ACCEPTED_CLASS,
            stale_outcome: HttpOutcome::Rejected {
                class: "stale-evidence",
            },
            missing_outcome: HttpOutcome::Rejected {
                class: "missing-family",
            },
        },
    ) {
        return Ok(outcome);
    }
    if let Err(outcome) = contract::http_responses(fixture) {
        return Ok(outcome);
    }
    Ok(HttpOutcome::Accepted)
}

pub(super) fn s3(fixture: &serde_json::Value) -> Result<S3Outcome> {
    debug_assert!(fixture.is_object());
    debug_assert!(!S3_REQUIRED_ARTIFACT_FAMILIES.is_empty());

    claim::s3_identity(fixture)?;
    let lowered = claim::lowered_text(fixture)?;
    if let Some(outcome) = claim::s3_rejection(fixture, &lowered) {
        return Ok(outcome);
    }
    if let Err(outcome) = contract::families(
        fixture,
        ArtifactFamilyPolicy {
            required_families: S3_REQUIRED_ARTIFACT_FAMILIES,
            not_before: S3_PROMOTION_NOT_BEFORE,
            accepted_class: ACCEPTED_CLASS,
            stale_outcome: S3Outcome::Rejected {
                class: "stale-evidence",
            },
            missing_outcome: S3Outcome::Rejected {
                class: "missing-family",
            },
        },
    ) {
        return Ok(outcome);
    }
    Ok(S3Outcome::Accepted)
}
